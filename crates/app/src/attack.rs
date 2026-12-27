//! Attacks in the encounter tracker: whoever's turn it is picks a weapon,
//! rolls to hit and rolls damage, and the ammunition goes down with it.
//!
//! The attack itself takes its shot when it's rolled (hit or miss), the
//! extra shots go with the damage. Damage with a target lands in the form
//! under DAMAGE, to be looked at and applied like any other.

use fallout_core::dice_pool::{combat_dice, d20s, Test};
use fallout_db::fight::Arm;

use super::*;
use crate::dice_window::{combat_dice_row, test_dice, verdict};

/// The attack being made.
#[derive(Debug, Clone)]
pub(super) struct Swing {
    /// The turn it belongs to: (round, combatant).
    turn: (i64, String),
    /// A companion can attack on its owner's turn.
    who: String,
    /// The weapon, by its place in the list and its name.
    pick: Option<(usize, String)>,
    target: Option<String>,
    count: u32,
    /// The GM's own change to the difficulty.
    more: i64,
    /// Another critical range than the weapon's.
    critical: Option<u32>,
    extra: i64,
    more_dice: i64,
    dice: Vec<u32>,
    faces: Vec<u32>,
    /// Rounds this attack has used.
    paid: i64,
    /// Kept from turn to turn.
    use_ammo: bool,
}

impl Default for Swing {
    fn default() -> Self {
        Swing {
            turn: (0, String::new()),
            who: String::new(),
            pick: None,
            target: None,
            count: 2,
            more: 0,
            critical: None,
            extra: 0,
            more_dice: 0,
            dice: Vec::new(),
            faces: Vec::new(),
            paid: 0,
            use_ammo: true,
        }
    }
}

impl Swing {
    /// The next attack, with the same weapon at the same target.
    fn again(&mut self) {
        *self = Swing {
            turn: self.turn.clone(),
            who: self.who.clone(),
            pick: self.pick.clone(),
            target: self.target.clone(),
            use_ammo: self.use_ammo,
            ..Default::default()
        };
    }

    fn rolled(&self) -> bool {
        !self.dice.is_empty() || !self.faces.is_empty()
    }
}

impl Tracker {
    /// Everything this one can attack with.
    fn arms(&self, c: &Combatant, ctx: &Ctx) -> Vec<Arm> {
        let member = Self::member(ctx, c);
        let mut out = match member {
            Some(m) => match (&m.facts, &m.plan) {
                (Some(facts), Some(plan)) => fight::character_arms(&m.record, facts, plan, ctx.details, ctx.names),
                _ => Vec::new(),
            },
            None => self.draft(c).map(fight::npc_arms).unwrap_or_default(),
        };
        out.extend(fight::mounted_arm(&self.combatants, &c.id, |skill| {
            let at = (skill.id() - 1) as usize;
            let rank = match member {
                Some(m) => m.plan.as_ref().filter(|p| p.is_tagged(skill)).map(|p| i64::from(p.effective(skill))),
                None => self.draft(c).filter(|n| !n.is_creature() && n.tags[at]).map(|n| n.skills[at]),
            };
            (self.target_number(c, ctx, skill.attribute(), skill), rank.unwrap_or(1))
        }));
        out
    }

    fn defense(&self, c: &Combatant, ctx: &Ctx) -> i64 {
        if let Some(d) = &c.driven {
            return d.defense();
        }
        if let Some(m) = Self::member(ctx, c) {
            return m.facts.as_ref().map_or(1, |f| i64::from(derive(&effective_facts(f)).defense));
        }
        self.draft(c).and_then(|d| d.defense).unwrap_or(1)
    }

    pub(super) fn attack_ui(&mut self, ui: &mut egui::Ui, c: &Combatant, ctx: &Ctx, ops: &mut Vec<Op>) {
        let mut s = std::mem::take(&mut self.swing);
        let turn = (self.enc.round, c.id.clone());
        if s.turn != turn {
            s = Swing { turn, who: c.id.clone(), use_ammo: s.use_ammo, ..Default::default() };
        }
        self.swing_ui(ui, c, ctx, ops, &mut s);
        self.swing = s;
    }

    fn swing_ui(&mut self, ui: &mut egui::Ui, c: &Combatant, ctx: &Ctx, ops: &mut Vec<Op>, s: &mut Swing) {
        // whoever acts on this turn: them and their followers
        let mut able = vec![c.clone()];
        able.extend(self.combatants.iter().filter(|f| f.follows.as_deref() == Some(c.id.as_str()) && !f.is_vehicle() && !f.grouped && !f.dead).cloned());
        let who = able.iter().find(|x| x.id == s.who).unwrap_or(&able[0]).clone();
        let arms = self.arms(&who, ctx);
        if arms.is_empty() && able.len() == 1 {
            return;
        }
        ui.add_space(px(ui, 4.0));
        ui.label(header(ui, "ATTACK"));
        if able.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                for x in &able {
                    if ui.selectable_label(x.id == who.id, x.name.as_str()).clicked() && x.id != who.id {
                        *s = Swing { turn: s.turn.clone(), who: x.id.clone(), use_ammo: s.use_ammo, target: s.target.clone(), ..Default::default() };
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (i, arm) in arms.iter().enumerate() {
                let name = &arm.attack.name;
                let on = s.pick.as_ref().is_some_and(|(at, n)| *at == i && n == name);
                if ui.selectable_label(on, format!("[{name}]")).clicked() && !on {
                    s.pick = Some((i, name.clone()));
                    s.again();
                }
            }
        });
        // a weapon that was lost, or modded into something else
        let arm = s.pick.as_ref().and_then(|(i, name)| arms.get(*i).filter(|a| a.attack.name == *name));
        let Some(arm) = arm.filter(|_| s.who == who.id) else {
            ui.weak("pick a weapon to roll with it");
            return;
        };
        let w = &arm.attack;
        ui.weak(arm.text());
        if let Some(note) = &arm.note {
            ui.weak(note);
        }

        // ---- who at, and how hard that is
        let target = s.target.as_deref().and_then(|id| self.combatant(id)).cloned();
        let at_range = target.as_ref().and_then(|t| self.range(&who, t));
        let (difficulty, why) = arm.difficulty(target.as_ref().map(|t| self.defense(t, ctx)), at_range);
        let difficulty = (difficulty + s.more).max(0);
        ui.horizontal_wrapped(|ui| {
            ui.label("at");
            let label = target.as_ref().map_or("nobody picked".to_string(), |t| t.name.clone());
            egui::ComboBox::from_id_salt("enc_attack_target").selected_text(label).show_ui(ui, |ui| {
                ui.selectable_value(&mut s.target, None, "nobody picked");
                for t in self.combatants.iter().filter(|t| t.id != who.id && !t.dead) {
                    ui.selectable_value(&mut s.target, Some(t.id.clone()), t.name.as_str());
                }
            });
            ui.label(egui::RichText::new(format!("difficulty {difficulty}")).strong()).on_hover_text(why.join(", "));
            ui.weak(format!("({})", why.join(", ")));
            ui.label("change");
            ui.add(egui::DragValue::new(&mut s.more).range(-5..=5))
                .on_hover_text("aiming, cover, light, an enemy in reach (+2 unless it's a melee attack)...");
        });
        let mut critical = s.critical.unwrap_or(w.critical);
        ui.horizontal_wrapped(|ui| {
            match w.target {
                Some(n) => ui.label(format!("TN {n}")),
                None => ui.colored_label(WARN, "no target number: the GM decides"),
            };
            ui.label("critical up to");
            if ui.add(egui::DragValue::new(&mut critical).range(1..=20)).on_hover_text("a tag skill's rank, otherwise 1").changed() {
                s.critical = Some(critical);
            }
            for n in 1..=5 {
                let r = ui.selectable_label(s.count == n, format!("{n}d20"));
                let r = if n > 2 { r.on_hover_text(format!("{} AP", [1, 3, 6][n as usize - 3])) } else { r };
                if r.clicked() {
                    s.count = n;
                }
            }
        });

        // ---- shots
        let free = arm.ammo.as_ref().filter(|_| s.use_ammo).map(|(_, _, left)| left + s.paid);
        let most = w.most_extra(free);
        if s.faces.is_empty() {
            s.extra = s.extra.min(most);
        }
        let rolling = s.faces.is_empty();
        ui.horizontal_wrapped(|ui| {
            if w.rate > 0 && w.range.is_some() {
                ui.label("extra shots").on_hover_text("more damage, up to the fire rate; they go with the damage roll");
                ui.add_enabled(rolling, egui::DragValue::new(&mut s.extra).range(0..=most));
                ui.weak(format!("of {most}: +{} CD", s.extra * w.step_dice()));
            }
            ui.label("more dice");
            ui.add_enabled(rolling, egui::DragValue::new(&mut s.more_dice).range(-10..=20).suffix(" CD")).on_hover_text("from AP, perks, sneak attacks...");
            if let Some((_, name, left)) = &arm.ammo {
                ui.checkbox(&mut s.use_ammo, "use up ammo").on_hover_text("off: the count stays as it is");
                let text = if *name == w.name { format!("{left} left") } else { format!("{name}: {left} left") };
                if *left < w.shots() { ui.colored_label(WARN, text) } else { ui.label(text) };
            }
        });

        // ---- the rolls
        let enough = s.paid > 0 || free.is_none_or(|n| n >= w.shots());
        let mut pay = |s: &mut Swing, steps: i64| {
            if let Some((id, _, _)) = arm.ammo.as_ref().filter(|_| s.use_ammo) {
                let more = (1 + steps) * w.shots() - s.paid;
                if more > 0 {
                    ops.push(Op::Ammo(who.id.clone(), *id, -more));
                    s.paid += more;
                }
            }
        };
        let test = Test { target: w.target.unwrap_or(0), critical, complication: w.complication(), difficulty: difficulty as u32 };
        let mut landed = false;
        ui.horizontal_wrapped(|ui| {
            let ready = !s.rolled() && enough && w.target.is_some();
            if ui.add_enabled(ready, egui::Button::new("roll to hit")).clicked() {
                s.dice = d20s(&mut self.rng, s.count);
                pay(s, 0);
            }
            let dice = (i64::from(w.dice) + s.extra * w.step_dice() + s.more_dice).max(0) as u32;
            if ui.add_enabled(rolling && enough && dice > 0, egui::Button::new(format!("roll damage: {dice} CD"))).clicked() {
                s.faces = combat_dice(&mut self.rng, dice);
                pay(s, s.extra);
                landed = true;
            }
            if s.rolled() && ui.button("new attack").clicked() {
                s.again();
                landed = false;
            }
            if !enough {
                ui.colored_label(WARN, "not enough ammo");
            }
        });
        if !s.dice.is_empty() {
            if let Some(i) = test_dice(ui, &test, &s.dice) {
                s.dice[i] = d20s(&mut self.rng, 1)[0];
            }
            ui.strong(verdict(&test, &s.dice));
        }
        if s.faces.is_empty() {
            return;
        }
        let mut again = false;
        if let Some(i) = combat_dice_row(ui, &s.faces) {
            s.faces[i] = combat_dice(&mut self.rng, 1)[0];
            again = true;
        }
        let hurt = w.hurt(&s.faces);
        ui.strong(arm.hurt_text(&hurt));
        if s.paid > 0 {
            ui.weak(format!("{} round{} used", s.paid, if s.paid == 1 { "" } else { "s" }));
        }
        let Some(t) = target else {
            ui.weak("nobody picked: put it in the damage form by hand");
            return;
        };
        if landed {
            let roll = self.rng.below(20) + 1;
            let place = self.place_at(&t, ctx, roll);
            self.dmg = DamageForm {
                target: Some(t.id.clone()),
                amount: hurt.damage,
                dtype: arm.first_type(),
                piercing: hurt.piercing,
                last: Some(format!("{}, {}: hit location {roll}: {place}. Not applied yet", who.name, w.name)),
                location: Some(place),
            };
        } else if again && self.dmg.target.as_deref() == Some(t.id.as_str()) {
            (self.dmg.amount, self.dmg.piercing) = (hurt.damage, hurt.piercing);
        }
        ui.weak(format!("it's in the damage form above, for {}: check the location, then apply", t.name));
    }
}
