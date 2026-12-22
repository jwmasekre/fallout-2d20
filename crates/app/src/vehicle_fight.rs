//! Vehicles in the encounter tracker (5.1.0): who's aboard, driving, the
//! guns, and what hits do to the vehicle and to whoever is inside.
//!
//! A vehicle acts on its pilot's turn, so it follows the pilot in the turn
//! order. Whoever is aboard is where the vehicle is. Damage to people is
//! never applied by itself: it's rolled and listed under DAMAGE, to be
//! looked at, given a hit location and applied like any other.

use fallout_core::combat::roll_combat_dice_detail;
use fallout_core::vehicle::{bump, crash_dice, skid_dice, Aboard, Drive, OutOfControl, Part, CARGO_BUMP};
use fallout_core::Skill;

use super::*;
use crate::hints::{describe, hint};
use crate::vehicles_page::{block_ui as vehicle_block, cover_text, weapon_ui, Doing};

/// Damage rolled for someone, waiting to be applied.
#[derive(Debug, Clone)]
pub(super) struct Pending {
    pub who: String,
    pub amount: i64,
    /// Into `DAMAGE_TYPES`.
    pub dtype: usize,
    pub piercing: i64,
    pub note: String,
}

pub(super) enum VehicleOp {
    Board(Aboard),
    Leave(String),
    Drive(Drive, i64, bool),
    TakeBack,
    Free,
    Lose(OutOfControl, i64),
    Fuel(i64),
    /// Rammed this combatant, or a building.
    Ram(Option<String>),
}

const PHYSICAL: usize = 0;
const ENERGY: usize = 1;

fn plus(list: &[(i64, &'static str)]) -> (i64, String) {
    let text = list.iter().map(|(n, why)| format!("+{n} {why}")).collect::<Vec<_>>().join(", ");
    (list.iter().map(|(n, _)| n).sum(), text)
}

impl Tracker {
    /// The vehicle someone is in.
    pub(super) fn vehicle_of(&self, id: &str) -> Option<&Combatant> {
        self.combatants.iter().find(|c| c.driven.as_ref().is_some_and(|d| d.aboard(id).is_some()))
    }

    /// The party's side; a vehicle is on it with one of them aboard.
    pub(super) fn party_side(&self, c: &Combatant) -> bool {
        match &c.driven {
            Some(d) => d.owned.is_some() || d.crew.iter().any(|a| self.combatant(&a.id).is_some_and(|c| c.is_party())),
            None => c.is_party(),
        }
    }

    /// The range between two combatants, going by the vehicles they're in.
    pub(super) fn range(&self, a: &Combatant, b: &Combatant) -> Option<RangeBand> {
        let a = self.vehicle_of(&a.id).unwrap_or(a);
        let b = self.vehicle_of(&b.id).unwrap_or(b);
        self.ranges.between(self.enc.range_mode, a, b)
    }

    /// The target number for a test, for anyone.
    fn target_number(&self, c: &Combatant, ctx: &Ctx, attribute: Attribute, skill: Skill) -> Option<i64> {
        if let Some(m) = Self::member(ctx, c) {
            let eff = effective_facts(m.facts.as_ref()?);
            return Some(i64::from(eff.special[attribute] + m.plan.as_ref()?.effective(skill)));
        }
        let d = self.draft(c)?;
        if d.is_creature() {
            let shoots = matches!(skill, Skill::SmallGuns | Skill::BigGuns | Skill::EnergyWeapons | Skill::Explosives);
            return Some(d.body + if shoots { d.guns } else { d.other }.unwrap_or(0));
        }
        let at = Attribute::ALL.iter().position(|a| *a == attribute)?;
        Some(d.special[at] + d.skills[(skill.id() - 1) as usize])
    }

    fn test_text(&self, c: &Combatant, ctx: &Ctx, attribute: Attribute, skill: Skill, difficulty: i64) -> String {
        let tn = self.target_number(c, ctx, attribute, skill).map(|n| format!(", TN {n}")).unwrap_or_default();
        format!("{} + {}{tn}, difficulty {difficulty}", attribute.abbreviation(), skill.name())
    }

    // ---- adding one

    pub(super) fn add_vehicle_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("a vehicle").strong());
            // the party's own first, but not one that's here already
            let here = |id: &str| self.combatants.iter().any(|c| c.driven.as_ref().is_some_and(|d| d.owned.as_deref() == Some(id)));
            let own = self.owned.iter().enumerate().filter(|(_, v)| !here(&v.id)).map(|(i, v)| (format!("{} (the party's)", v.name), (true, i)));
            let books = self.garage.iter().enumerate().map(|(i, v)| (format!("{} ({})", v.vehicle.name, v.sourcebook), (false, i)));
            let list: Vec<(String, (bool, usize))> = own.chain(books).collect();
            if let Some((own, i)) = crate::table_editor::search_menu(ui, "add a vehicle", &mut self.garage_find, &list) {
                let c = if own {
                    Combatant::for_party_vehicle(&self.enc.id, &self.owned[i])
                } else {
                    let v = self.garage[i].vehicle.clone();
                    let same = self.combatants.iter().filter(|c| c.driven.as_ref().is_some_and(|d| d.owned.is_none() && d.vehicle.name == v.name)).count();
                    let name = if same > 0 { format!("{} {}", v.name, same + 1) } else { v.name.clone() };
                    Combatant::for_vehicle(&self.enc.id, v, &name)
                };
                match runtime.block_on(db.save_combatant(&c)) {
                    Ok(()) => {
                        self.reload(runtime, db);
                        self.say(true, format!("added {}: put its crew aboard in the turn order", c.name));
                    }
                    Err(e) => self.say(false, e.to_string()),
                }
            }
            ui.weak("the party's own come as they are and keep what happens to them; the rest have a full tank");
        });
    }

    // ---- in the turn order

    pub(super) fn vehicle_card(&mut self, ui: &mut egui::Ui, c: &Combatant, ops: &mut Vec<Op>) {
        let Some(d) = &c.driven else { return };
        let op = |op: VehicleOp| Op::Vehicle(c.id.clone(), op);
        ui.horizontal_wrapped(|ui| {
            let mut name = egui::RichText::new(c.name.as_str()).strong();
            if c.current_health <= 0 {
                name = name.strikethrough();
            }
            let open = self.expanded.contains(&c.id);
            if ui.selectable_label(open, name).on_hover_text("show / hide its stat block").clicked() {
                if open {
                    self.expanded.remove(&c.id);
                } else {
                    self.expanded.insert(c.id.clone());
                }
            }
            match d.pilot().and_then(|p| self.combatant(p)) {
                Some(p) => ui.weak(format!("on {}'s turn", p.name)),
                None => ui.colored_label(WARN, "nobody driving"),
            };
            if c.dead {
                ui.colored_label(WARN, "destroyed");
            } else if d.melting {
                ui.colored_label(WARN, "melting down").on_hover_text("1CD at the start of each round: on an Effect it explodes");
            } else if c.current_health <= 0 {
                ui.colored_label(WARN, "out of action");
            }
            if d.stuck {
                ui.colored_label(WARN, "stuck");
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("HP");
            if ui.small_button("-").clicked() {
                ops.push(Op::Hp(c.id.clone(), -1));
            }
            ui.label(egui::RichText::new(format!("{}/{}", c.current_health, c.max_health)).strong());
            if ui.small_button("+").clicked() {
                ops.push(Op::Hp(c.id.clone(), 1));
            }
            ui.label("fuel");
            if ui.small_button("-").clicked() {
                ops.push(op(VehicleOp::Fuel(-1)));
            }
            ui.label(format!("{}/{}", d.fuel, d.vehicle.max_fuel));
            if ui.small_button("+").clicked() {
                ops.push(op(VehicleOp::Fuel(1)));
            }
            hint(ui.label(format!("defense {}", d.defense())), &["v_attack"]);
            self.zone_ui(ui, c, ops);
        });
        // who's aboard
        ui.horizontal_wrapped(|ui| {
            let full = d.crew.iter().filter(|a| !a.cargo).count() as i64;
            let text = format!("aboard ({full} of {})", d.vehicle.passengers);
            describe(if full > d.vehicle.passengers { ui.colored_label(WARN, text) } else { ui.label(text) }, &["v_crew", "v_cargo_space"]);
            for a in &d.crew {
                let Some(p) = self.combatant(&a.id) else { continue };
                if ui.small_button(format!("{}{} x", p.name, self.role(c, a))).on_hover_text("get out").clicked() {
                    ops.push(op(VehicleOp::Leave(a.id.clone())));
                }
            }
            let out: Vec<(String, String)> = self
                .combatants
                .iter()
                .filter(|o| !o.is_vehicle() && d.aboard(&o.id).is_none())
                .map(|o| (match self.vehicle_of(&o.id) { Some(v) => format!("{} (in {})", o.name, v.name), None => o.name.clone() }, o.id.clone()))
                .collect();
            if !out.is_empty() {
                if let Some(id) = crate::table_editor::search_menu(ui, "get in", &mut self.board_find, &out) {
                    // the first one in drives
                    ops.push(op(VehicleOp::Board(Aboard { id, pilot: d.pilot().is_none(), ..Aboard::default() })));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("injuries");
            for i in &c.injuries {
                if ui.small_button(format!("{i} x")).on_hover_text(format!("{}\n(click once repaired)", Part::of(i).effect())).clicked() {
                    ops.push(Op::RemoveInjury(c.id.clone(), i.clone()));
                }
            }
            let free: Vec<&str> = d.vehicle.places.iter().map(|p| p.name.as_str()).filter(|p| !c.injuries.iter().any(|i| i == p)).collect();
            if !free.is_empty() {
                ui.menu_button("add", |ui| {
                    for p in free {
                        if ui.button(p).on_hover_text(Part::of(p).effect()).clicked() {
                            ops.push(Op::AddInjury(c.id.clone(), p.to_string()));
                            ui.close_menu();
                        }
                    }
                });
            }
        });
        if self.expanded.contains(&c.id) {
            ui.separator();
            // two open at once keep their own column widths
            ui.push_id(&c.id, |ui| {
                vehicle_block(ui, &d.vehicle, "in this fight", None, Some(Doing { health: c.current_health, injuries: &c.injuries, driven: d }));
            });
            ui.horizontal_wrapped(|ui| {
                if ui.small_button(if c.dead { "not destroyed" } else { "destroyed" }).clicked() {
                    ops.push(Op::Dead(c.id.clone(), !c.dead));
                }
                if ui.small_button("remove from the fight").clicked() {
                    ops.push(Op::Remove(c.id.clone()));
                }
            });
        }
    }

    /// " (pilot, Minigun)"
    fn role(&self, c: &Combatant, a: &Aboard) -> String {
        let mut roles: Vec<String> = Vec::new();
        if a.pilot {
            roles.push("pilot".into());
        }
        if let Some(w) = a.gun.and_then(|g| c.driven.as_ref()?.vehicle.weapons.get(g)) {
            roles.push(w.name.clone());
        }
        if a.cargo {
            roles.push("in the cargo space".into());
        }
        if roles.is_empty() {
            String::new()
        } else {
            format!(" ({})", roles.join(", "))
        }
    }

    /// On a character's card: where they are.
    pub(super) fn aboard_text(&self, id: &str) -> Option<String> {
        let v = self.vehicle_of(id)?;
        Some(format!("in {}{}", v.name, self.role(v, v.driven.as_ref()?.aboard(id)?)))
    }

    /// The guns someone is on, for the range table.
    pub(super) fn mounted_range(&self, id: &str) -> Option<(String, RangeBand)> {
        let d = self.vehicle_of(id)?.driven.as_ref()?;
        let w = d.vehicle.weapons.get(d.aboard(id)?.gun?)?;
        Some((w.name.clone(), RangeBand::parse(&w.range)?))
    }

    // ---- on someone's turn

    pub(super) fn aboard_ui(&mut self, ui: &mut egui::Ui, who: &Combatant, ctx: &Ctx, ops: &mut Vec<Op>) {
        let Some(v) = self.vehicle_of(&who.id).cloned() else { return };
        let Some(d) = &v.driven else { return };
        let Some(me) = d.aboard(&who.id).cloned() else { return };
        let op = |op: VehicleOp| Op::Vehicle(v.id.clone(), op);
        ui.add_space(px(ui, 4.0));
        ui.label(header(ui, &format!("IN {}", v.name.to_uppercase())));
        // what they're doing aboard
        ui.horizontal_wrapped(|ui| {
            let mut now = me.clone();
            describe(ui.checkbox(&mut now.pilot, "pilot"), &["v_crew"]);
            for (i, w) in d.vehicle.weapons.iter().enumerate() {
                let mut on = now.gun == Some(i);
                if ui.checkbox(&mut on, w.name.as_str()).on_hover_text("gunner: a minor action to take the role").changed() {
                    now.gun = on.then_some(i);
                }
            }
            describe(ui.checkbox(&mut now.cargo, "in the cargo space"), &["v_cargo_space"]);
            if now.cargo && !me.cargo {
                (now.pilot, now.gun) = (false, None);
            } else if now.pilot || now.gun.is_some() {
                now.cargo = false;
            }
            if now != me {
                ops.push(op(VehicleOp::Board(now)));
            }
            if ui.small_button("get out").clicked() {
                ops.push(op(VehicleOp::Leave(who.id.clone())));
            }
        });
        let speed = d.speed(v.current_health, &v.injuries);
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("HP {}/{}", v.current_health, v.max_health));
            ui.separator();
            ui.label(if speed == d.vehicle.speed { format!("speed {speed}") } else { format!("speed {speed} (of {})", d.vehicle.speed) });
            ui.separator();
            describe(ui.label(format!("fuel {}/{}", d.fuel, d.vehicle.max_fuel)), &["v_fuel"]);
            ui.separator();
            describe(ui.label(format!("defense {}", d.defense())), &["v_attack"]);
            if d.vehicle.scale > 0 {
                ui.separator();
                ui.label(format!("scale {}", d.vehicle.scale));
            }
        });
        if d.vehicle.has("Exposed") {
            describe(ui.weak(format!("exposed: can be attacked (cover {}) and can use their own weapons", cover_text(&d.vehicle))), &["vq_exposed", "v_passenger"]);
        } else if d.vehicle.has("Enclosed") {
            describe(ui.weak("enclosed: can't be attacked from outside, or use their own weapons on anyone out there"), &["vq_enclosed"]);
        } else {
            ui.weak(format!("neither exposed nor enclosed: the GM says who can be hit (cover {})", cover_text(&d.vehicle)));
        }
        if d.rough {
            ui.colored_label(WARN, "driven hard: tests by anyone aboard are +1 difficulty until the pilot's next turn");
        }
        if v.current_health <= 0 {
            ui.colored_label(WARN, "it's out of action");
            return;
        }
        if me.pilot {
            self.pilot_ui(ui, who, &v, speed, ctx, ops);
        }
        if let Some(w) = me.gun.and_then(|g| d.vehicle.weapons.get(g)) {
            ui.separator();
            let out = d.weapon_out(me.gun.unwrap_or(0), &v.injuries);
            weapon_ui(ui, w, out);
            if !out {
                let (more, why) = plus(&d.gunner_penalties(&who.id));
                let skill = Skill::from_name(&w.skill).unwrap_or(Skill::BigGuns);
                let tn = self.target_number(who, ctx, skill.attribute(), skill).map(|n| format!(", TN {n}")).unwrap_or_default();
                let why = if more > 0 { format!(", difficulty {why}") } else { String::new() };
                describe(ui.label(format!("fire: {} + {}{tn}{why}", skill.attribute().abbreviation(), skill.name())), &["v_mounted"]);
            }
        }
        ui.separator();
    }

    fn pilot_ui(&mut self, ui: &mut egui::Ui, who: &Combatant, v: &Combatant, speed: i64, ctx: &Ctx, ops: &mut Vec<Op>) {
        let Some(d) = &v.driven else { return };
        let op = |op: VehicleOp| Op::Vehicle(v.id.clone(), op);
        let (more, why) = plus(&d.pilot_penalties(&v.injuries));
        ui.label(egui::RichText::new("driving").strong());
        if d.stuck {
            ui.horizontal_wrapped(|ui| {
                let text = self.test_text(who, ctx, Attribute::Agility, Skill::Pilot, 2);
                describe(ui.label(format!("stuck: {text} to get loose")), &["v_stuck"]);
                if ui.small_button("it's free").clicked() {
                    ops.push(op(VehicleOp::Free));
                }
            });
        } else if d.fuel <= 0 {
            ui.colored_label(WARN, "out of fuel");
        } else if speed <= 0 {
            ui.colored_label(WARN, "too badly damaged to move");
        } else if d.acted {
            ui.horizontal_wrapped(|ui| {
                ui.weak("it has moved this turn (one movement action a turn)");
                if ui.small_button("take it back").clicked() {
                    ops.push(op(VehicleOp::TakeBack));
                }
            });
        } else {
            for how in Drive::ALL {
                let zones = how.zones(speed, 0);
                let far = match how {
                    Drive::Maneuver => "within Close range".to_string(),
                    _ => format!("{zones} zone{}", if zones == 1 { "" } else { "s" }),
                };
                // the buttons first, so they line up and a narrow page never hides them
                ui.horizontal_wrapped(|ui| match how.difficulty(d.vehicle.scale) {
                    None => {
                        if ui.small_button("go").clicked() {
                            ops.push(op(VehicleOp::Drive(how, 0, true)));
                        }
                        describe(ui.label(format!("{}: {far}", how.name())), &[how.rule()]);
                    }
                    Some(base) => {
                        if ui.small_button("passed").clicked() {
                            ops.push(op(VehicleOp::Drive(how, self.drive_ap, true)));
                        }
                        if ui.small_button("failed").clicked() {
                            ops.push(op(VehicleOp::Drive(how, 0, false)));
                        }
                        describe(ui.label(format!("{}: {far}", how.name())), &[how.rule()]);
                        if how == Drive::Focused {
                            ui.label("+1 per AP");
                            ui.add(egui::DragValue::new(&mut self.drive_ap).range(0..=6));
                        }
                        ui.weak(self.test_text(who, ctx, Attribute::Agility, Skill::Pilot, base + more));
                    }
                });
            }
            if more > 0 {
                ui.weak(format!("counted in: {why}"));
            }
        }
        ui.horizontal_wrapped(|ui| {
            describe(ui.label("terrain"), &["v_terrain"]);
            ui.add(egui::DragValue::new(&mut self.terrain).range(0..=10));
            if d.vehicle.scale > 0 {
                ui.checkbox(&mut self.terrain_big, format!("size matters (+{})", d.vehicle.scale));
            }
            // its own penalty for being driven hard this turn is in there too
            let total = self.terrain + more + if self.terrain_big { d.vehicle.scale } else { 0 };
            ui.label(self.test_text(who, ctx, Attribute::Agility, Skill::Pilot, total)).on_hover_text("1 easier with careful piloting; 0 needs no test");
        });
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("out of control", |ui| {
                ui.set_max_width(px(ui, 420.0));
                ui.horizontal(|ui| {
                    ui.label("zones it moved");
                    ui.add(egui::DragValue::new(&mut self.lost_zones).range(0..=20));
                });
                for o in OutOfControl::ALL {
                    if o == OutOfControl::Plummet && !d.vehicle.has("Flying") {
                        continue;
                    }
                    if ui.button(o.name()).on_hover_text(o.effect()).clicked() {
                        ops.push(op(VehicleOp::Lose(o, self.lost_zones)));
                        ui.close_menu();
                    }
                }
            })
            .response
            .on_hover_text("after a failed terrain test: the GM picks what happens (2 AP to ram through instead)");
            let others: Vec<(String, Option<String>)> = self
                .combatants
                .iter()
                .filter(|o| o.id != v.id && self.vehicle_of(&o.id).is_none_or(|x| x.id != v.id))
                .map(|o| (o.name.clone(), Some(o.id.clone())))
                .chain([("a building".to_string(), None)])
                .collect();
            if d.acted {
                if let Some(hit) = crate::table_editor::search_menu(ui, "ram", &mut self.board_find, &others) {
                    ops.push(op(VehicleOp::Ram(hit)));
                }
                let text = self.test_text(who, ctx, Attribute::Endurance, Skill::Pilot, 1 + more);
                describe(ui.label(format!("{text}: {} CD", d.vehicle.impact)), &["v_ram"]);
            }
        });
    }

    // ---- damage

    /// What's been rolled for people and vehicles, and not applied yet.
    pub(super) fn pending_ui(&mut self, ui: &mut egui::Ui, ctx: &Ctx) {
        self.pending.retain(|p| self.combatants.iter().any(|c| c.id == p.who));
        if self.pending.is_empty() {
            return;
        }
        let mut pick = None;
        let mut drop = None;
        ui.label(egui::RichText::new("rolled, not applied yet").strong());
        for (i, p) in self.pending.iter().enumerate() {
            let Some(c) = self.combatant(&p.who) else { continue };
            ui.horizontal_wrapped(|ui| {
                let pierce = if p.piercing > 0 { format!(", piercing {}", p.piercing) } else { String::new() };
                if ui.small_button("use").on_hover_text("put it in the form below with a random hit location").clicked() {
                    pick = Some(i);
                }
                if ui.small_button("x").on_hover_text("doesn't apply").clicked() {
                    drop = Some(i);
                }
                ui.label(format!("{}: {} {}{pierce} ({})", c.name, p.amount, DAMAGE_TYPES[p.dtype].1, p.note));
            });
        }
        if let Some(i) = pick {
            let p = self.pending.remove(i);
            let roll = self.rng.below(20) + 1;
            let place = self.combatant(&p.who).map(|c| self.place_at(c, ctx, roll));
            self.dmg = DamageForm { target: Some(p.who), amount: p.amount, dtype: p.dtype, piercing: p.piercing, last: place.as_ref().map(|l| format!("rolled {roll}: {l}")), location: place };
        }
        if let Some(i) = drop {
            self.pending.remove(i);
        }
    }

    /// Hit locations for anyone, and what the table is called.
    pub(super) fn places(&self, c: &Combatant, ctx: &Ctx) -> (String, Vec<String>) {
        match &c.driven {
            Some(d) => ("vehicle".into(), d.vehicle.places.iter().map(|p| p.name.clone()).collect()),
            None => {
                let t = self.hit_table(c, ctx);
                (t.name().into(), t.locations().into_iter().map(String::from).collect())
            }
        }
    }

    pub(super) fn place_at(&self, c: &Combatant, ctx: &Ctx, d20: u32) -> String {
        match &c.driven {
            Some(d) => d.vehicle.place_at(d20).map(|p| p.name.clone()).unwrap_or_default(),
            None => self.hit_table(c, ctx).location(d20).to_string(),
        }
    }

    /// What to know before hitting this one.
    pub(super) fn target_note(&self, c: &Combatant) -> Option<String> {
        if let Some(d) = &c.driven {
            let mut out = vec![format!("defense {}, injured by {}+", d.defense(), d.vehicle.critical_at())];
            if c.injuries.iter().any(|i| Part::of(i) == Part::Chassis) {
                out.push("+2CD to the attack: its chassis is injured".into());
            }
            return Some(out.join("; "));
        }
        let d = self.vehicle_of(&c.id)?.driven.as_ref()?;
        Some(if d.vehicle.has("Enclosed") {
            "inside an enclosed vehicle: can't be attacked from outside".into()
        } else {
            format!("aboard: 2 AP after hitting the vehicle; cover {}", cover_text(&d.vehicle))
        })
    }

    pub(super) fn damage_vehicle(&mut self, runtime: &Runtime, db: &Db, ctx: &Ctx, c: &Combatant) -> Result<(), DbError> {
        let Some(d) = &c.driven else { return Ok(()) };
        let (code, type_name) = DAMAGE_TYPES[self.dmg.dtype];
        let place = self.dmg.location.clone().unwrap_or_default();
        let hit = d.hit(c.current_health, &c.injuries, &place, self.dmg.amount, code, self.dmg.piercing);
        let (dr, immune) = d.resistance(&place, code);
        let mut text = format!("{}: {} {type_name} to the {place}", c.name, hit.damage);
        if hit.damage < self.dmg.amount {
            text.push_str(&format!(" (of {}, {})", self.dmg.amount, if immune { "immune".to_string() } else { format!("DR {dr}") }));
        }
        let mut now = c.clone();
        now.current_health = hit.health;
        now.dead |= hit.destroyed;
        if hit.injured {
            now.injuries.push(place.clone());
            text.push_str(&format!(". {place} injured: {}", Part::of(&place).effect()));
        }
        if hit.stopped {
            text.push_str(". Down to 0 HP: it stops working");
            if d.moving {
                text.push_str(", and goes out of control: it was moving");
            }
        }
        if hit.destroyed && !c.dead {
            text.push_str(". Destroyed: too many injuries to repair");
        }
        let engine = now.injuries.iter().any(|i| Part::of(i) == Part::Engine);
        let mut boom = false;
        if hit.health == 0 && engine && (hit.stopped || hit.injured) {
            if d.vehicle.has("Nuclear Powered") {
                if let Some(d) = now.driven.as_mut() {
                    d.melting = true;
                }
                text.push_str(". The reactor starts to melt down");
            } else {
                boom = roll_combat_dice_detail(&mut self.rng, 1).1 > 0;
                text.push_str(if boom { ". IT EXPLODES" } else { ". The engine doesn't explode (1CD, no Effect)" });
            }
        }
        // whoever is aboard is thrown about
        if hit.injured {
            let crew = d.crew.clone();
            let mut hurt = 0;
            for a in &crew {
                if let Some((amount, stunned)) = bump(&mut self.rng, a.cargo) {
                    hurt += 1;
                    self.owe(&a.id, amount, PHYSICAL, 0, if stunned { "thrown about, Stun" } else { "thrown about" });
                }
            }
            if !crew.is_empty() {
                text.push_str(&format!(". Bumps and bruises: {hurt} of {} aboard hurt", crew.len()));
            }
        }
        self.dmg.last = Some(text);
        self.keep(runtime, db, now)?;
        if boom {
            self.explode(runtime, db, ctx, &c.id)?;
        }
        Ok(())
    }

    fn owe(&mut self, who: &str, amount: i64, dtype: usize, piercing: i64, note: &str) {
        if amount > 0 {
            self.pending.push(Pending { who: who.to_string(), amount, dtype, piercing, note: note.to_string() });
        }
    }

    fn keep(&mut self, runtime: &Runtime, db: &Db, c: Combatant) -> Result<(), DbError> {
        runtime.block_on(db.save_combatant(&c))?;
        self.replace(c);
        Ok(())
    }

    /// It goes up: everyone aboard and in Close range is hit.
    fn explode(&mut self, runtime: &Runtime, db: &Db, _ctx: &Ctx, id: &str) -> Result<(), DbError> {
        let Some(mut c) = self.combatant(id).cloned() else { return Ok(()) };
        let Some(d) = c.driven.as_mut() else { return Ok(()) };
        d.melting = false;
        let (dice, words) = d.explosion();
        let nuclear = !words.is_empty();
        let crew: Vec<String> = d.crew.iter().map(|a| a.id.clone()).collect();
        c.dead = true;
        c.current_health = 0;
        let (mut amount, effects) = roll_combat_dice_detail(&mut self.rng, dice);
        let mut note = format!("{} exploded", c.name);
        if nuclear {
            // Vicious: +1 for each Effect
            amount += effects;
            note.push_str(&format!(", {effects} Effects: Breaking, and {effects} Radiation too"));
        }
        let near: Vec<String> = self
            .combatants
            .iter()
            .filter(|o| o.id != c.id && (crew.contains(&o.id) || self.range(&c, o) == Some(RangeBand::Close)))
            .map(|o| o.id.clone())
            .collect();
        for o in &near {
            self.owe(o, amount, ENERGY, 0, &note);
        }
        let known = self.enc.range_mode == RangeMode::Pairs || c.zone.is_some();
        let who = if known { String::new() } else { ". It has no zone, so only those aboard are listed: add anyone Close".into() };
        self.say(false, format!("{} explodes: {amount} damage within Close range ({dice}CD){who}", c.name));
        self.keep(runtime, db, c)
    }

    // ---- changes

    /// Moves a vehicle with everyone aboard, or someone on foot.
    pub(super) fn move_to(&mut self, runtime: &Runtime, db: &Db, id: &str, zone: Option<String>) -> Result<(), DbError> {
        let vehicle = self.vehicle_of(id).map(|v| v.id.clone()).unwrap_or_else(|| id.to_string());
        let crew: Vec<String> = self.combatant(&vehicle).and_then(|c| c.driven.as_ref()).map(|d| d.crew.iter().map(|a| a.id.clone()).collect()).unwrap_or_default();
        self.update(runtime, db, &vehicle, |c| c.zone = zone.clone())?;
        for a in crew {
            self.update(runtime, db, &a, |c| c.zone = zone.clone())?;
        }
        Ok(())
    }

    /// Someone left the fight: out of every vehicle.
    pub(super) fn clear_seats(&mut self, runtime: &Runtime, db: &Db, id: &str) -> Result<(), DbError> {
        match self.vehicle_of(id).map(|v| v.id.clone()) {
            Some(v) => self.vehicle_op(runtime, db, &v, VehicleOp::Leave(id.to_string())),
            None => Ok(()),
        }
    }

    /// A vehicle takes its turn with whoever leads its pilot.
    fn follow_pilot(&mut self, c: &mut Combatant) {
        let pilot = c.driven.as_ref().and_then(|d| d.pilot()).and_then(|p| self.combatant(p));
        match pilot {
            Some(p) => {
                c.follows = Some(p.follows.clone().filter(|f| self.combatant(f).is_some()).unwrap_or_else(|| p.id.clone()));
                (c.initiative, c.roll) = (p.initiative, p.roll);
            }
            None => (c.follows, c.initiative, c.roll) = (None, 0, None),
        }
    }

    pub(super) fn vehicle_op(&mut self, runtime: &Runtime, db: &Db, id: &str, op: VehicleOp) -> Result<(), DbError> {
        let Some(mut c) = self.combatant(id).cloned() else { return Ok(()) };
        let (health, injuries, name) = (c.current_health, c.injuries.clone(), c.name.clone());
        let Some(d) = c.driven.as_mut() else { return Ok(()) };
        let mut said = None;
        let mut join = None;
        match op {
            VehicleOp::Board(who) => {
                join = Some(who.id.clone());
                d.board(who);
            }
            VehicleOp::Leave(who) => d.leave(&who),
            VehicleOp::Drive(how, ap, passed) => {
                let zones = d.drive(how, health, &injuries, ap, passed);
                self.drive_ap = 0;
                self.lost_zones = zones;
                let mut text = match how {
                    Drive::Maneuver => format!("{name} moves within Close range"),
                    _ if zones == 0 => format!("{name} doesn't move"),
                    _ => format!("{name} moves up to {zones} zone{}", if zones == 1 { "" } else { "s" }),
                };
                if how == Drive::Defensive {
                    text.push_str(if passed { ", at +1 Defense" } else { "" });
                }
                if d.rough {
                    text.push_str("; tests aboard are +1 difficulty until the pilot's next turn");
                }
                if self.enc.range_mode == RangeMode::Zones {
                    text.push_str(": set its zone in the turn order");
                }
                said = Some(text);
            }
            VehicleOp::TakeBack => (d.acted, d.moving, d.defensive, d.rough) = (false, false, false, false),
            VehicleOp::Free => d.stuck = false,
            VehicleOp::Fuel(n) => d.fuel = (d.fuel + n).clamp(0, d.vehicle.max_fuel),
            VehicleOp::Lose(how, zones) => {
                let crew = d.crew.clone();
                d.moving = false;
                match how {
                    OutOfControl::JarringStop => {
                        for a in &crew {
                            let (n, e) = roll_combat_dice_detail(&mut self.rng, 3 + if a.cargo { CARGO_BUMP } else { 0 });
                            self.owe(&a.id, n, PHYSICAL, 0, if e > 0 { "jarring stop, Stun" } else { "jarring stop" });
                        }
                    }
                    OutOfControl::Skid => {
                        let (n, e) = roll_combat_dice_detail(&mut self.rng, skid_dice(zones));
                        self.owe(id, n, PHYSICAL, e, "skid: only if it hit something solid");
                    }
                    OutOfControl::Spin => d.spun = true,
                    OutOfControl::Stuck => d.stuck = true,
                    OutOfControl::Plummet => {
                        let (n, e) = roll_combat_dice_detail(&mut self.rng, crash_dice(zones));
                        for who in std::iter::once(id).chain(crew.iter().map(|a| a.id.as_str())) {
                            let extra = if crew.iter().any(|a| a.id == who && a.cargo) { roll_combat_dice_detail(&mut self.rng, CARGO_BUMP).0 } else { 0 };
                            self.owe(who, n + extra, PHYSICAL, 2 * e, "crash: only if it reached the ground");
                        }
                    }
                }
                said = Some(format!("{name}, {}: {}", how.name(), how.effect()));
            }
            VehicleOp::Ram(hit) => {
                let impact = d.vehicle.impact;
                let (n, _) = roll_combat_dice_detail(&mut self.rng, impact);
                let solid = match &hit {
                    Some(o) => {
                        self.owe(o, n, PHYSICAL, 0, &format!("rammed by {name}"));
                        self.combatant(o).is_some_and(|c| c.is_vehicle())
                    }
                    None => true,
                };
                if solid {
                    let (back, _) = roll_combat_dice_detail(&mut self.rng, (impact + 1) / 2);
                    self.owe(id, back, PHYSICAL, 0, "from ramming");
                }
                said = Some(format!("{name} rams for {n} ({impact}CD): apply it under DAMAGE"));
            }
        }
        // one vehicle at a time
        if let Some(who) = &join {
            let other = self.vehicle_of(who).map(|v| v.id.clone()).filter(|v| v != id);
            if let Some(v) = other {
                self.vehicle_op(runtime, db, &v, VehicleOp::Leave(who.clone()))?;
            }
        }
        self.follow_pilot(&mut c);
        let place = c.zone.clone();
        self.keep(runtime, db, c)?;
        if let Some(who) = join {
            match place {
                Some(z) => self.update(runtime, db, &who, |p| p.zone = Some(z))?,
                // it's wherever they are
                None => {
                    let zone = self.combatant(&who).and_then(|p| p.zone.clone());
                    if zone.is_some() {
                        self.move_to(runtime, db, id, zone)?;
                    }
                }
            }
        }
        if let Some(text) = said {
            self.say(true, text);
        }
        Ok(())
    }

    /// After the turn passes on: vehicles whose pilot is up start their turn,
    /// and with a new round, a reactor melting down may go.
    pub(super) fn vehicles_next(&mut self, runtime: &Runtime, db: &Db, ctx: &Ctx, round: i64) -> Result<(), DbError> {
        let list: Vec<Combatant> = self.combatants.iter().filter(|c| c.is_vehicle() && !c.dead).cloned().collect();
        let mut said = Vec::new();
        for mut c in list {
            let mine = c.follows.is_some() && c.follows == self.enc.current;
            let injuries = c.injuries.clone();
            let Some(d) = c.driven.as_mut() else { continue };
            if self.enc.round > round && d.melting {
                if roll_combat_dice_detail(&mut self.rng, 1).1 > 0 {
                    let id = c.id.clone();
                    self.explode(runtime, db, ctx, &id)?;
                    continue;
                }
                said.push(format!("{} is still melting down (1CD, no Effect)", c.name));
            }
            if mine {
                if d.new_turn(&injuries) {
                    said.push(format!("{} leaks fuel: {} left", c.name, d.fuel));
                }
                self.keep(runtime, db, c)?;
            }
        }
        if !said.is_empty() {
            self.say(false, said.join("; "));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fallout_core::vehicle::Vehicle;

    /// A fight on a copy of the database in FALLOUT_DB.
    #[test]
    #[ignore]
    fn a_chase() {
        let from = std::env::var("FALLOUT_DB").expect("set FALLOUT_DB");
        let path = std::env::temp_dir().join(format!("fallout_chase_{}.db", std::process::id()));
        std::fs::copy(from, &path).unwrap();
        let rt = Runtime::new().unwrap();
        rt.block_on(fallout_db::migrate(&path)).unwrap();
        let db = rt.block_on(Db::open(&path)).unwrap();
        let party = rt.block_on(db.list_characters()).unwrap().into_iter().find(|c| !c.party_id.is_empty()).unwrap().party_id;
        let enc = rt.block_on(db.create_encounter(&party, "chase")).unwrap();
        let mut t = Tracker::open(&rt, &db, enc);
        let (details, names) = (ItemDetails::default(), ItemNames::default());
        let (mut members, traits) = (Vec::new(), HashMap::new());
        let ctx = &mut Ctx { members: &mut members, details: &details, names: &names, perks: &[], traits: &traits, party_ap: 0 };

        for (name, initiative) in [("Ann", 12), ("Bob", 9), ("Cy", 7)] {
            let mut d = NpcDraft::new(NpcKind::Character);
            (d.name, d.initiative, d.health) = (name.into(), Some(initiative), Some(10));
            t.add_npcs(&rt, &db, d, name, 1);
        }
        for quality in ["Exposed", "Nuclear Powered"] {
            let mut v = Vehicle { name: quality.into(), ..Vehicle::blank() };
            v.qualities = vec!["Exposed".into(), quality.into()];
            v.weapons = vec![Default::default()];
            rt.block_on(db.save_combatant(&Combatant::for_vehicle(&t.enc.id, v, quality))).unwrap();
        }
        t.reload(&rt, &db);
        let id = |t: &Tracker, n: &str| t.combatants.iter().find(|c| c.name == n).unwrap().id.clone();
        let (ann, bob, cy, car, nuke) = (id(&t, "Ann"), id(&t, "Bob"), id(&t, "Cy"), id(&t, "Exposed"), id(&t, "Nuclear Powered"));
        let a = rt.block_on(db.add_zone(&t.enc.id, "a")).unwrap().id;
        let b = rt.block_on(db.add_zone(&t.enc.id, "b")).unwrap().id;
        t.reload(&rt, &db);
        let seat = |id: &str, pilot, gun| VehicleOp::Board(Aboard { id: id.into(), pilot, gun, cargo: false });
        let get = |t: &Tracker, id: &str| t.combatant(id).unwrap().clone();

        // Bob brings his zone with him, and Ann goes to it
        t.apply(vec![Op::Zone(bob.clone(), Some(a.clone())), Op::Zone(cy.clone(), Some(a.clone()))], &rt, &db, ctx);
        t.apply(vec![Op::Vehicle(car.clone(), seat(&bob, true, None)), Op::Vehicle(car.clone(), seat(&ann, false, Some(0)))], &rt, &db, ctx);
        assert_eq!((get(&t, &car).zone, get(&t, &ann).zone), (Some(a.clone()), Some(a.clone())));
        // it acts with its pilot, and an empty one never does
        assert_eq!(turn_order(&t.combatants), [&ann, &bob, &car, &cy, &nuke].map(|s| s.clone()));
        t.apply(vec![Op::Start], &rt, &db, ctx);
        let mut turns = Vec::new();
        for _ in 0..4 {
            turns.push(t.enc.current.clone().unwrap());
            t.apply(vec![Op::Next], &rt, &db, ctx);
        }
        assert_eq!(turns, [&ann, &bob, &cy, &ann].map(|s| s.clone()));
        assert_eq!(t.enc.current, Some(bob.clone()));

        // driving takes everyone along; range goes by the vehicle
        t.apply(vec![Op::Vehicle(car.clone(), VehicleOp::Drive(Drive::Hasty, 0, true)), Op::Zone(car.clone(), Some(b.clone()))], &rt, &db, ctx);
        assert_eq!([&car, &bob, &ann].map(|x| get(&t, x).zone), [Some(b.clone()), Some(b.clone()), Some(b.clone())]);
        assert_eq!(t.range(&get(&t, &ann), &get(&t, &cy)), Some(RangeBand::Medium));
        assert_eq!(t.range(&get(&t, &ann), &get(&t, &bob)), Some(RangeBand::Close));

        // a hit engine leaks on the pilot's next turn, and what lasted till then ends
        t.apply(vec![Op::AddInjury(car.clone(), "Engine".into())], &rt, &db, ctx);
        assert_eq!(get(&t, &car).driven.unwrap().defense(), 1);
        t.apply(vec![Op::Next, Op::Next, Op::Next], &rt, &db, ctx);
        let d = get(&t, &car).driven.unwrap();
        assert_eq!((t.enc.current.clone(), d.fuel, d.defense(), d.rough, d.acted), (Some(bob.clone()), 7, 0, false, false));

        // ramming the other: what each takes is listed, not applied
        t.apply(vec![Op::Vehicle(car.clone(), VehicleOp::Ram(Some(nuke.clone())))], &rt, &db, ctx);
        assert!(t.pending.iter().all(|p| p.who == nuke || p.who == car));
        assert_eq!(get(&t, &nuke).current_health, 28);
        t.pending.clear();

        // Cy takes the nuclear one next to them, and it's wrecked
        t.apply(vec![Op::Zone(cy.clone(), Some(b.clone())), Op::Vehicle(nuke.clone(), seat(&cy, true, None))], &rt, &db, ctx);
        assert_eq!(get(&t, &nuke).zone, Some(b.clone()));
        t.dmg = DamageForm { target: Some(nuke.clone()), amount: 40, location: Some("Engine".into()), ..DamageForm::default() };
        t.apply(vec![Op::Damage], &rt, &db, ctx);
        let n = get(&t, &nuke);
        assert_eq!((n.current_health, n.injuries.clone(), n.dead, n.driven.unwrap().melting), (0, vec!["Engine".to_string()], false, true));
        t.pending.clear();
        for _ in 0..300 {
            if get(&t, &nuke).dead {
                break;
            }
            t.apply(vec![Op::Next], &rt, &db, ctx);
        }
        // everyone Close: the other car, its crew, and its own driver
        assert!(get(&t, &nuke).dead);
        let mut hit: Vec<&String> = t.pending.iter().map(|p| &p.who).collect();
        hit.sort();
        let mut all = vec![&ann, &bob, &cy, &car];
        all.sort();
        assert_eq!(hit, all);

        // changing seats, and leaving the fight
        t.apply(vec![Op::Vehicle(car.clone(), seat(&cy, false, None))], &rt, &db, ctx);
        assert!(get(&t, &nuke).driven.unwrap().crew.is_empty() && get(&t, &nuke).follows.is_none());
        t.apply(vec![Op::Remove(bob.clone())], &rt, &db, ctx);
        let c = get(&t, &car);
        assert_eq!((c.driven.as_ref().unwrap().pilot(), c.follows.clone(), c.driven.as_ref().unwrap().crew.len()), (None, None, 2));
        // and it's all still there when it's opened again
        let again = Tracker::open(&rt, &db, t.enc.clone());
        assert_eq!(again.combatant(&car).unwrap(), &c);
        rt.block_on(db.pool().close());
        let _ = std::fs::remove_file(&path);
    }
}
