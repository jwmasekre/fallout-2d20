//! Automatron builder (Settler's Guide, 2.3.0): pick a torso, head, legs,
//! arms (with what each holds) and plating; see what building it needs
//! (complexity, perks, rarity, tests) and the robot's stat block, then open
//! it in the NPC builder to save it. No materials or crafting rolls.

use eframe::egui;
use tokio::runtime::Runtime;

use crate::npc_builder::attack_from_weapon;
use crate::npc_page::block_ui;
use crate::scale::px;
use crate::widgets::header;
use fallout_core::npc_rules as rules;
use fallout_db::{
    ability_text, damage_type_name, parse_perks, Db, NpcAttack, NpcDraft, NpcKind, RobotPart, RobotPlating,
    WeaponDetail, IMMUNE,
};

/// Skills a robot arm's weapon can use: Melee Weapons, Big Guns, Energy
/// Weapons, Small Guns (plus Unarmed, for claws and the like).
const ARM_WEAPON_SKILLS: [i64; 5] = [8, 3, 4, 12, 17];
const PLATING_TIERS: [&str; 3] = ["Robot", "Sturdy", "Heavy"];

#[derive(Debug, Clone, PartialEq)]
pub enum Hold {
    Hand,
    /// An arm attachment (robot_parts id).
    Attachment(i64),
    /// A weapon (weapons id).
    Weapon(i64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArmFit {
    pub arm: Option<i64>,
    pub hold: Hold,
    /// Shock or Stun mod (robot_parts id), for melee weapons.
    pub mod_id: Option<i64>,
}

impl Default for ArmFit {
    fn default() -> Self {
        ArmFit { arm: None, hold: Hold::Hand, mod_id: None }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Design {
    pub name: String,
    pub torso: Option<i64>,
    pub head: Option<i64>,
    pub legs: Option<i64>,
    pub arms: Vec<ArmFit>,
    /// Plating tier for torso, head, arms, legs ("Robot" / "Sturdy" / "Heavy").
    pub plating: [Option<String>; 4],
    pub self_destruct: bool,
}

pub enum AutomatronAction {
    None,
    Back,
    /// Open the finished robot in the NPC builder.
    Build(NpcDraft),
}

/// What building it needs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Requirements {
    pub tests: Vec<String>,
    pub perks: Vec<(String, i64)>,
    pub rarity: String,
    pub problems: Vec<String>,
}

pub struct Catalog {
    pub parts: Vec<RobotPart>,
    pub plating: Vec<RobotPlating>,
    pub weapons: Vec<WeaponDetail>,
}

impl Catalog {
    fn part(&self, id: Option<i64>) -> Option<&RobotPart> {
        id.and_then(|id| self.parts.iter().find(|p| p.id == id))
    }

    fn weapon(&self, id: i64) -> Option<&WeaponDetail> {
        self.weapons.iter().find(|w| w.id == id)
    }

    fn weapon_named(&self, name: &str) -> Option<&WeaponDetail> {
        self.weapons.iter().find(|w| w.name.eq_ignore_ascii_case(name))
    }

    fn slot(&self, slot: &str) -> impl Iterator<Item = &RobotPart> {
        let slot = slot.to_string();
        self.parts.iter().filter(move |p| p.slot == slot)
    }

    fn plate(&self, location: &str, tier: &Option<String>) -> Option<&RobotPlating> {
        let tier = tier.as_deref()?;
        self.plating.iter().find(|p| p.location == location && p.tier == tier)
    }
}

fn is_melee_skill(skill_id: i64) -> bool {
    skill_id == 8 || skill_id == 17
}

impl Design {
    pub fn arm_slots(&self, cat: &Catalog) -> usize {
        match cat.part(self.torso) {
            Some(t) if t.name.starts_with("Mister Handy") => 3,
            _ => 2,
        }
    }

    /// Everything chosen that's built (parts, attachments, mods).
    fn chosen<'a>(&self, cat: &'a Catalog) -> Vec<&'a RobotPart> {
        let mut out: Vec<&RobotPart> = [self.torso, self.head, self.legs].iter().filter_map(|id| cat.part(*id)).collect();
        for a in &self.arms {
            if let Some(p) = cat.part(a.arm) {
                out.push(p);
                if let Hold::Attachment(id) = a.hold {
                    out.extend(cat.part(Some(id)));
                }
                out.extend(cat.part(a.mod_id));
            }
        }
        out
    }

    pub fn requirements(&self, cat: &Catalog) -> Requirements {
        let mut req = Requirements::default();
        if self.torso.is_none() {
            req.problems.push("pick a torso".into());
        }
        if self.head.is_none() {
            req.problems.push("pick a head".into());
        }
        let torso = cat.part(self.torso);
        let head = cat.part(self.head);
        if let (Some(t), Some(h)) = (torso, head) {
            if t.name.starts_with("Mister Handy") && !h.name.starts_with("Mister Handy") {
                req.problems.push("a Mister Handy torso only takes Mister Handy eye stalks as heads".into());
            }
        }
        let body_parts: Vec<&RobotPart> = [self.torso, self.head, self.legs]
            .iter()
            .filter_map(|id| cat.part(*id))
            .chain(self.arms.iter().filter_map(|a| cat.part(a.arm)))
            .collect();
        if let Some(max) = body_parts.iter().map(|p| p.complexity).max() {
            req.tests.push(format!(
                "parts ({}): INT + Science, difficulty {max}, 1 hour per part (2 AP halves it)",
                body_parts.len()
            ));
        }
        for a in &self.arms {
            if cat.part(a.arm).is_none() {
                continue;
            }
            let extras = [if let Hold::Attachment(id) = a.hold { Some(id) } else { None }, a.mod_id];
            for p in extras.iter().filter_map(|id| cat.part(*id)) {
                let skill = p.note.clone().unwrap_or_else(|| "Repair".into());
                req.tests.push(format!("{}: INT + {skill}, difficulty {}", p.name, p.complexity));
            }
        }
        if self.plating.iter().any(|p| p.is_some()) {
            req.tests.push("plating: installed with Repair (robot armor, core rulebook p.146 / crafting p.221)".into());
        }
        let mut perks: Vec<(String, i64)> = Vec::new();
        for p in self.chosen(cat) {
            for (name, rank) in parse_perks(&p.perks) {
                match perks.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, r)) => *r = (*r).max(rank),
                    None => perks.push((name, rank)),
                }
            }
        }
        perks.sort();
        req.perks = perks;
        let chosen = self.chosen(cat);
        req.rarity = if chosen.iter().any(|p| p.rarity == "Rare") {
            "Rare".into()
        } else if chosen.is_empty() {
            "-".into()
        } else {
            "Uncommon".into()
        };
        if self.arms.iter().any(|a| a.arm.is_none() && (a.hold != Hold::Hand || a.mod_id.is_some())) {
            req.problems.push("a weapon or attachment needs an arm".into());
        }
        req
    }

    /// The robot as an NPC (Settler's Guide, completing the robot).
    pub fn draft(&self, cat: &Catalog) -> NpcDraft {
        let mut d = NpcDraft::new(NpcKind::Creature);
        d.name = if self.name.trim().is_empty() { "Automatron".into() } else { self.name.trim().to_string() };
        d.keywords = vec!["Robot".into()];
        let torso = cat.part(self.torso);
        let head = cat.part(self.head);
        let legs = cat.part(self.legs);
        d.body = torso.and_then(|t| t.body).unwrap_or(0);
        d.mind = head.and_then(|h| h.mind).unwrap_or(0);
        d.other = head.and_then(|h| h.other);
        let arms: Vec<(&ArmFit, &RobotPart)> =
            self.arms.iter().filter_map(|a| cat.part(a.arm).map(|p| (a, p))).collect();
        d.melee = Some(arms.iter().filter_map(|(_, p)| p.melee).max().unwrap_or(0));
        d.guns = arms.iter().filter_map(|(_, p)| p.guns).max();
        d.level = (((d.mind + d.body) - 8) * 2).max(1);
        d.npc_type = rules::NpcType::Normal.id();
        d.health = Some(d.body + d.level);
        d.initiative = Some(d.body + d.mind);
        d.defense = Some(1);
        d.xp = Some(rules::xp(d.level, rules::NpcType::Normal));
        d.rads_dr = Some(IMMUNE);
        d.pois_dr = Some(IMMUNE);

        // plating: torso's DR is the robot's; the rest go in the note
        let locations = [("Torso", 0usize), ("Head", 1), ("Left Arm", 2), ("Left Leg", 3)];
        let mut dr_parts = Vec::new();
        for (loc, k) in locations {
            if let Some(p) = cat.plate(loc, &self.plating[k]) {
                let label = match k {
                    2 => "arms",
                    3 => "legs",
                    _ => loc,
                };
                dr_parts.push(format!("{label} {}/{}", p.phys_dr, p.enrg_dr));
                if k == 0 {
                    d.phys_dr = Some(p.phys_dr);
                    d.enrg_dr = Some(p.enrg_dr);
                }
                let count = match k {
                    2 => arms.len(),
                    3 if legs.is_some() => 2,
                    3 => 0,
                    _ => 1,
                };
                let name = p.name.replace("Left ", "");
                if count > 0 {
                    d.items.push(if count > 1 { format!("{name} x{count}") } else { name });
                }
            }
        }
        if d.phys_dr.is_none() {
            d.phys_dr = Some(0);
            d.enrg_dr = Some(0);
        }
        if !dr_parts.is_empty() {
            d.dr_note = Some(format!("plating (Physical/Energy): {}", dr_parts.join(", ")));
        }

        // attacks: each arm's weapon uses that arm's Melee or Guns
        for (k, (fit, arm)) in arms.iter().enumerate() {
            let weapon = match fit.hold {
                Hold::Hand => None,
                Hold::Attachment(id) => cat.part(Some(id)).and_then(|p| cat.weapon_named(&p.name)),
                Hold::Weapon(id) => cat.weapon(id),
            };
            let Some(w) = weapon else { continue };
            let mut a = attack_from_weapon(&d, w);
            let melee = is_melee_skill(w.skill_id);
            a.attribute = Some("Body".into());
            a.skill = Some(if melee { "Melee" } else { "Guns" }.into());
            let rank = if melee { arm.melee } else { arm.guns }.unwrap_or(0);
            a.tn = Some(d.body + rank);
            if let Some(m) = cat.part(fit.mod_id) {
                if melee {
                    apply_arm_mod(&mut a, &m.name);
                }
            }
            a.note = Some(format!("arm {}: {}", k + 1, arm.name));
            d.attacks.push(a);
        }
        // head weapons
        if let Some(h) = head {
            let built_in = if h.name == "Assaultron Head Laser" {
                Some("Assaultron Head Laser")
            } else if h.name == "Robobrain Head" {
                Some("Mesmetron")
            } else {
                None
            };
            if let Some(w) = built_in.and_then(|n| cat.weapon_named(n)) {
                let mut a = attack_from_weapon(&d, w);
                a.attribute = Some("Body".into());
                a.skill = Some("Guns".into());
                a.tn = Some(d.body + d.guns.unwrap_or(0));
                a.note = Some(format!("built into the {}", h.name));
                d.attacks.push(a);
            }
        }
        if self.self_destruct {
            d.attacks.push(NpcAttack {
                name: "Self-Destruct".into(),
                attribute: Some("Body".into()),
                skill: Some("Melee".into()),
                tn: Some(d.body + d.melee.unwrap_or(0)),
                damage: 6,
                dtype: "Ph".into(),
                qualities: vec!["Blast".into()],
                note: Some("destroys the robot".into()),
                ..Default::default()
            });
        }

        // abilities
        let mut abilities = vec!["Robot"];
        match legs {
            None => abilities.push("Immobile"),
            Some(l) if l.name == "Mister Handy Thruster" => abilities.push("Jet Propulsion"),
            _ => {}
        }
        if head.is_some_and(|h| h.name == "Mister Handy Eye Stalk") {
            abilities.push("360 Vision");
        }
        if self.self_destruct {
            abilities.push("Self-Destruct");
        }
        for name in abilities {
            let a = ability_text(&d, name);
            d.abilities.push(a);
        }

        // what it's made of, and its carry weight
        let mut built = Vec::new();
        built.extend(torso.map(|p| p.name.clone()));
        built.extend(head.map(|p| p.name.clone()));
        built.extend(legs.map(|p| p.name.clone()));
        for (fit, arm) in &arms {
            let hold = match fit.hold {
                Hold::Hand => "hand".to_string(),
                Hold::Attachment(id) => cat.part(Some(id)).map(|p| p.name.clone()).unwrap_or_default(),
                Hold::Weapon(id) => cat.weapon(id).map(|w| w.name.clone()).unwrap_or_default(),
            };
            let m = cat.part(fit.mod_id).map(|p| format!(", {}", p.name)).unwrap_or_default();
            built.push(format!("{} ({hold}{m})", arm.name));
        }
        let carry = torso.and_then(|t| t.carry_weight).map(|c| format!(" Carry weight {c} lbs.")).unwrap_or_default();
        if !built.is_empty() {
            d.description = Some(format!("An automatron built from: {}.{carry}", built.join(", ")));
        }
        d
    }
}

/// Shock Mod: +2CD, Energy. Stun Mod: +3CD, Stun, Energy.
fn apply_arm_mod(a: &mut NpcAttack, name: &str) {
    match name {
        "Shock Mod" => {
            a.damage += 2;
            a.dtype = "En".into();
        }
        "Stun Mod" => {
            a.damage += 3;
            a.dtype = "En".into();
            if !a.effects.iter().any(|e| e.eq_ignore_ascii_case("Stun")) {
                a.effects.push("Stun".into());
            }
        }
        _ => {}
    }
    a.name = format!("{} ({})", a.name, name.trim_end_matches(" Mod"));
}

pub struct AutomatronPage {
    cat: Catalog,
    design: Design,
    weapon_search: String,
}

impl AutomatronPage {
    pub fn new(runtime: &Runtime, db: &Db) -> AutomatronPage {
        let mut weapons: Vec<WeaponDetail> = runtime
            .block_on(db.load_item_details())
            .map(|d| d.weapons.into_values().collect())
            .unwrap_or_default();
        weapons.retain(|w| ARM_WEAPON_SKILLS.contains(&w.skill_id));
        weapons.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        let cat = Catalog {
            parts: runtime.block_on(db.robot_parts()).unwrap_or_default(),
            plating: runtime.block_on(db.robot_plating()).unwrap_or_default(),
            weapons,
        };
        let design = Design { arms: vec![ArmFit::default(), ArmFit::default()], ..Default::default() };
        AutomatronPage { cat, design, weapon_search: String::new() }
    }

    fn part_combo(ui: &mut egui::Ui, cat: &Catalog, id: &str, slot: &str, value: &mut Option<i64>, none: Option<&str>) {
        let label = cat.part(*value).map(|p| p.name.clone()).unwrap_or_else(|| none.unwrap_or("pick").to_string());
        egui::ComboBox::from_id_salt(id).selected_text(label).width(px(ui, 230.0)).show_ui(ui, |ui| {
            if let Some(n) = none {
                ui.selectable_value(value, None, n);
            }
            for p in cat.slot(slot) {
                let mut stats = Vec::new();
                for (label, v) in [("Body", p.body), ("Mind", p.mind), ("Other", p.other), ("Melee", p.melee), ("Guns", p.guns)] {
                    if let Some(v) = v {
                        stats.push(format!("{label} {v}"));
                    }
                }
                let text = if stats.is_empty() { p.name.clone() } else { format!("{} ({})", p.name, stats.join(", ")) };
                ui.selectable_value(value, Some(p.id), text).on_hover_text(format!(
                    "complexity {}, {}, {}{}",
                    p.complexity,
                    p.perks,
                    p.rarity,
                    p.note.as_ref().map(|n| format!("; {n}")).unwrap_or_default()
                ));
            }
        });
    }

    pub fn show(&mut self, ui: &mut egui::Ui) -> AutomatronAction {
        let mut action = AutomatronAction::None;
        ui.horizontal(|ui| {
            ui.heading("automatron builder");
            ui.label(egui::RichText::new("(Settler's Guide; needs a robot workbench)").weak());
        });
        let slots = self.design.arm_slots(&self.cat);
        self.design.arms.resize(slots, ArmFit::default());
        let draft = self.design.draft(&self.cat);
        let req = self.design.requirements(&self.cat);
        let height = (ui.available_height() - px(ui, 44.0)).max(px(ui, 200.0));
        let left_w = (ui.available_width() * 0.55).max(px(ui, 420.0));
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(left_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(egui::vec2(left_w, height));
                ui.set_max_width(left_w);
                egui::ScrollArea::vertical().id_salt("auto_left").auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width((left_w - px(ui, 14.0)).max(px(ui, 100.0)));
                    self.parts_ui(ui);
                    ui.add_space(px(ui, 6.0));
                    requirements_ui(ui, &req);
                });
            });
            ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width().max(px(ui, 200.0)), height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    let w = ui.available_width();
                    egui::ScrollArea::vertical().id_salt("auto_right").auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_max_width((w - px(ui, 14.0)).max(px(ui, 100.0)));
                        block_ui(ui, &draft.to_block("Automatron"));
                    });
                },
            );
        });
        ui.horizontal(|ui| {
            let ok = req.problems.is_empty();
            let r = ui.add_enabled(ok, egui::Button::new("open in the NPC builder"));
            let r = if ok { r.on_hover_text("check it over and save it as a custom NPC") } else { r.on_disabled_hover_text(req.problems.join("\n")) };
            if r.clicked() {
                action = AutomatronAction::Build(draft.clone());
            }
            if ui.add(crate::widgets::inverted(ui, "back")).clicked() {
                action = AutomatronAction::Back;
            }
        });
        action
    }

    fn parts_ui(&mut self, ui: &mut egui::Ui) {
        let cat = &self.cat;
        let d = &mut self.design;
        egui::Grid::new("auto_parts").num_columns(2).spacing([px(ui, 10.0), px(ui, 4.0)]).show(ui, |ui| {
            ui.label("name");
            ui.add(egui::TextEdit::singleline(&mut d.name).hint_text("Automatron").desired_width(px(ui, 230.0)));
            ui.end_row();
            ui.label("torso");
            Self::part_combo(ui, cat, "auto_torso", "torso", &mut d.torso, None);
            ui.end_row();
            ui.label("head");
            Self::part_combo(ui, cat, "auto_head", "head", &mut d.head, None);
            ui.end_row();
            ui.label("legs");
            Self::part_combo(ui, cat, "auto_legs", "legs", &mut d.legs, Some("none (Immobile)"));
            ui.end_row();
        });
        ui.add_space(px(ui, 4.0));
        ui.label(header(ui, "ARMS"));
        ui.horizontal(|ui| {
            ui.label("weapon search");
            ui.add(egui::TextEdit::singleline(&mut self.weapon_search).desired_width(px(ui, 160.0)));
        });
        let needle = self.weapon_search.trim().to_lowercase();
        for (k, fit) in d.arms.iter_mut().enumerate() {
            egui::Grid::new(("auto_arm", k)).num_columns(2).spacing([px(ui, 10.0), px(ui, 4.0)]).show(ui, |ui| {
                ui.label(format!("arm {}", k + 1));
                Self::part_combo(ui, cat, &format!("auto_arm_{k}"), "arm", &mut fit.arm, Some("none"));
                ui.end_row();
                if fit.arm.is_none() {
                    return;
                }
                ui.label("holds");
                let label = match fit.hold {
                    Hold::Hand => "hand".to_string(),
                    Hold::Attachment(id) => cat.part(Some(id)).map(|p| p.name.clone()).unwrap_or_default(),
                    Hold::Weapon(id) => cat.weapon(id).map(|w| w.name.clone()).unwrap_or_default(),
                };
                egui::ComboBox::from_id_salt(("auto_hold", k))
                    .selected_text(label)
                    .width(px(ui, 230.0))
                    .height(crate::scale::dropdown(ui.ctx(), 16))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut fit.hold, Hold::Hand, "hand");
                        ui.label(header(ui, "attachments"));
                        for p in cat.slot("attachment") {
                            let w = cat.weapon_named(&p.name);
                            let text = match w {
                                Some(w) => format!("{} ({}CD {})", p.name, w.damage, damage_type_name(&w.damage_type)),
                                None => p.name.clone(),
                            };
                            ui.selectable_value(&mut fit.hold, Hold::Attachment(p.id), text)
                                .on_hover_text(format!("complexity {}, {}, {}", p.complexity, p.perks, p.rarity));
                        }
                        ui.label(header(ui, "weapons"));
                        for w in cat.weapons.iter().filter(|w| needle.is_empty() || w.name.to_lowercase().contains(&needle)).take(150) {
                            let text = format!("{} ({}CD {})", w.name, w.damage, damage_type_name(&w.damage_type));
                            ui.selectable_value(&mut fit.hold, Hold::Weapon(w.id), text);
                        }
                    });
                ui.end_row();
                let melee = match fit.hold {
                    Hold::Hand => false,
                    Hold::Attachment(id) => cat
                        .part(Some(id))
                        .and_then(|p| cat.weapon_named(&p.name))
                        .is_some_and(|w| is_melee_skill(w.skill_id)),
                    Hold::Weapon(id) => cat.weapon(id).is_some_and(|w| is_melee_skill(w.skill_id)),
                };
                if melee {
                    ui.label("mod");
                    let label = cat.part(fit.mod_id).map(|p| p.name.clone()).unwrap_or_else(|| "none".into());
                    egui::ComboBox::from_id_salt(("auto_mod", k)).selected_text(label).show_ui(ui, |ui| {
                        ui.selectable_value(&mut fit.mod_id, None, "none");
                        for p in cat.slot("mod") {
                            let what = if p.name == "Shock Mod" { "+2CD, Energy" } else { "+3CD, Stun, Energy" };
                            ui.selectable_value(&mut fit.mod_id, Some(p.id), format!("{} ({what})", p.name));
                        }
                    });
                    ui.end_row();
                } else {
                    fit.mod_id = None;
                }
            });
        }
        ui.add_space(px(ui, 4.0));
        ui.label(header(ui, "PLATING"));
        egui::Grid::new("auto_plating").num_columns(2).spacing([px(ui, 10.0), px(ui, 4.0)]).show(ui, |ui| {
            for (k, label) in ["torso", "head", "arms", "legs"].iter().enumerate() {
                ui.label(*label);
                let loc = ["Torso", "Head", "Left Arm", "Left Leg"][k];
                let current = d.plating[k].clone().unwrap_or_else(|| "none".into());
                egui::ComboBox::from_id_salt(("auto_plate", k)).selected_text(current).show_ui(ui, |ui| {
                    ui.selectable_value(&mut d.plating[k], None, "none");
                    for t in PLATING_TIERS {
                        let dr = cat.plate(loc, &Some(t.to_string())).map(|p| format!(" ({}/{})", p.phys_dr, p.enrg_dr));
                        ui.selectable_value(&mut d.plating[k], Some(t.to_string()), format!("{t}{}", dr.unwrap_or_default()));
                    }
                });
                ui.end_row();
            }
        });
        ui.checkbox(&mut d.self_destruct, "self-destruct (some torsos, the GM's call)");
    }
}

fn requirements_ui(ui: &mut egui::Ui, req: &Requirements) {
    ui.label(header(ui, "TO BUILD IT"));
    for p in &req.problems {
        ui.colored_label(egui::Color32::from_rgb(255, 150, 90), p.as_str());
    }
    let perks = if req.perks.is_empty() {
        "-".to_string()
    } else {
        req.perks.iter().map(|(n, r)| format!("{n} {r}")).collect::<Vec<_>>().join(", ")
    };
    ui.add(egui::Label::new(format!("perks: {perks}")).wrap());
    ui.label(format!("rarity: {}", req.rarity));
    for t in &req.tests {
        ui.add(egui::Label::new(format!("- {t}")).wrap());
    }
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "level = (Body + Mind - 8) x 2; HP = Body + level; Initiative = Body + Mind; Defense 1. \
                 Robots keep their default personality unless reprogrammed (Robotics Expert 3, INT + Science at the \
                 head's complexity, -1 with Hacker).",
            )
            .weak(),
        )
        .wrap(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: i64, slot: &str, name: &str) -> RobotPart {
        RobotPart {
            id,
            slot: slot.into(),
            name: name.into(),
            complexity: 4,
            perks: "Robotics Expert 1".into(),
            rarity: "Uncommon".into(),
            body: None,
            carry_weight: None,
            mind: None,
            other: None,
            melee: None,
            guns: None,
            note: None,
        }
    }

    fn catalog() -> Catalog {
        let mut torso = part(1, "torso", "Protectron Torso");
        torso.body = Some(5);
        torso.carry_weight = Some(225);
        let mut head = part(2, "head", "Assaultron Head");
        head.mind = Some(6);
        head.other = Some(4);
        head.complexity = 6;
        head.perks = "Robotics Expert 2, Science! 1".into();
        let mut arm = part(3, "arm", "Assaultron Arm");
        arm.melee = Some(5);
        arm.guns = Some(5);
        let mut arm2 = part(4, "arm", "Protectron Arm");
        arm2.melee = Some(2);
        arm2.guns = Some(2);
        let mut saw = part(5, "attachment", "Buzz Saw");
        saw.perks = "Blacksmith 1".into();
        saw.note = Some("Repair".into());
        let mut stun = part(6, "mod", "Stun Mod");
        stun.note = Some("Science".into());
        let weapon = |id, name: &str, skill_id, damage: &str| WeaponDetail {
            id,
            name: name.into(),
            skill_id,
            damage: damage.into(),
            damage_type: "Ph".into(),
            rate: 2,
            range: "M".into(),
            weight: 1,
            ammo_id: None,
            effects: Vec::new(),
            qualities: Vec::new(),
            special: Vec::new(),
        };
        Catalog {
            parts: vec![torso, head, arm, arm2, saw, stun],
            plating: vec![RobotPlating {
                id: 168,
                name: "Robot, Sturdy Torso".into(),
                location: "Torso".into(),
                tier: "Sturdy".into(),
                phys_dr: 3,
                enrg_dr: 3,
            }],
            weapons: vec![weapon(101, "Buzz Saw", 8, "3"), weapon(9, "Laser Rifle", 4, "5")],
        }
    }

    #[test]
    fn a_robot_from_parts() {
        let cat = catalog();
        let design = Design {
            name: "Clank".into(),
            torso: Some(1),
            head: Some(2),
            legs: None,
            arms: vec![
                ArmFit { arm: Some(3), hold: Hold::Attachment(5), mod_id: Some(6) },
                ArmFit { arm: Some(4), hold: Hold::Weapon(9), mod_id: None },
            ],
            plating: [Some("Sturdy".into()), None, None, None],
            self_destruct: false,
        };
        let d = design.draft(&cat);
        assert_eq!((d.body, d.mind, d.other), (5, 6, Some(4)));
        assert_eq!(d.level, 6); // (11 - 8) x 2
        assert_eq!(d.health, Some(11));
        assert_eq!(d.initiative, Some(11));
        assert_eq!((d.melee, d.guns), (Some(5), Some(5)));
        assert_eq!(d.phys_dr, Some(3));
        assert_eq!(d.rads_dr, Some(IMMUNE));
        // the saw on the Assaultron arm: Body + 5, stun mod
        assert_eq!(d.attacks[0].tn, Some(10));
        assert_eq!(d.attacks[0].damage, 6);
        assert_eq!(d.attacks[0].dtype, "En");
        // the laser on the Protectron arm: Body + 2
        assert_eq!(d.attacks[1].tn, Some(7));
        assert!(d.has_ability("Robot"));
        assert!(d.has_ability("Immobile"));
        let req = design.requirements(&cat);
        assert!(req.problems.is_empty());
        assert!(req.perks.contains(&("Robotics Expert".into(), 2)));
        assert!(req.perks.contains(&("Blacksmith".into(), 1)));
        assert!(req.tests[0].contains("difficulty 6"));
        let empty = Design::default();
        assert_eq!(empty.requirements(&cat).problems.len(), 2);
    }
}
