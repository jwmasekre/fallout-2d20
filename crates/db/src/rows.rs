//! What the sheet shows of a character's things, worked out: weapons with
//! their mods, ammunition and perks, mods in words, and what it all weighs.
//! Shared by the app and the web version's pages (8.1.0).

use fallout_core::{
    apply_mod, apply_to_effects, apply_to_qualities, closed_slots, derive, effective_facts, junk_weight, show_with_value, weapon_perks, ApparelKind, ApparelPiece, CarriedMod, CharacterFacts,
    CharacterRecord, Inventory, Limb, Skill, SkillPlan, SlotOptions, WeaponInfo, WeaponItem, WeaponStats,
};

use std::collections::HashSet;

use crate::{ApparelModDetail, ItemDetails, ItemNames};

/// Two-letter skill names for the weapons table.
fn skill_short(skill: Skill) -> &'static str {
    match skill {
        Skill::Athletics => "At",
        Skill::BigGuns => "BG",
        Skill::EnergyWeapons => "EW",
        Skill::Explosives => "Ex",
        Skill::MeleeWeapons => "MW",
        Skill::SmallGuns => "SG",
        Skill::Throwing => "Th",
        Skill::Unarmed => "Un",
        other => other.name(),
    }
}

/// Widest line in the qualities column: "Close Quarters" plus a comma and
/// a space.
const QUALITY_LINE: usize = 16;

/// Widest line of the effects column.
const EFFECT_LINE: usize = 12;

/// Packs names onto lines of at most `width` characters, comma separated,
/// so a long list wraps between names rather than inside one.
fn wrap_list(items: &[String], width: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for (i, item) in items.iter().enumerate() {
        let piece = if i + 1 < items.len() { format!("{item},") } else { item.clone() };
        if line.is_empty() {
            line = piece;
        } else if line.chars().count() + 1 + piece.chars().count() <= width {
            line.push(' ');
            line.push_str(&piece);
        } else {
            lines.push(std::mem::take(&mut line));
            line = piece;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.join("\n")
}

fn with_value(name: &str, value: Option<i64>) -> String {
    fallout_core::show_with_value(name, value)
}

/// Total carried weight: weapons and their mods, apparel, gear, consumables,
/// ammo and robot modules (each item's weight times its quantity).
pub fn carried_weight(inv: &Inventory, details: &ItemDetails) -> i64 {
    let mut total = 0;
    for weapon in &inv.weapons {
        total += details.weapons.get(&weapon.weapon_id).map(|w| w.weight).unwrap_or(0);
        for mod_id in &weapon.mod_ids {
            total += details.mods.get(mod_id).map(|m| m.weight).unwrap_or(0);
        }
    }
    for id in &inv.apparel {
        total += details.apparel_weight.get(id).copied().unwrap_or(0);
    }
    for id in &inv.robot_modules {
        total += details.module_weight.get(id).copied().unwrap_or(0);
    }
    for (id, qty) in &inv.consumables {
        total += details.consumable_weight.get(id).copied().unwrap_or(0) * *qty as i64;
    }
    for (id, qty) in &inv.gear {
        total += details.gear_weight.get(id).copied().unwrap_or(0) * *qty as i64;
    }
    for (id, qty) in &inv.ammo {
        total += details.ammo_weight.get(id).copied().unwrap_or(0) * *qty as i64;
    }
    total
}

/// One weapon as the sheet shows it, perk bonuses included.
pub struct WeaponRow {
    pub name: String,
    pub skill: String,
    pub skill_kind: Option<Skill>,
    pub tn: String,
    pub tagged: bool,
    pub damage: String,
    pub effects: String,
    pub damage_type: String,
    pub rate: String,
    pub range: String,
    pub qualities: String,
    pub ammo: String,
    pub weight: String,
    /// The attached mods and what each does, for a tooltip.
    pub mods: String,
    /// What it does to some targets only (pulse rounds and robots).
    pub against: Option<RowAgainst>,
    pub why: Why,
}

/// Where a weapon's numbers come from, column by column (8.26.0): what it has
/// by itself, then what each mod, perk and so on adds. Empty where nothing
/// changes it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Why {
    /// Always there: the attribute and the skill.
    pub tn: Vec<String>,
    /// One of those isn't what it usually is.
    pub tn_changed: bool,
    pub damage: Vec<String>,
    pub damage_type: Vec<String>,
    pub rate: Vec<String>,
    pub range: Vec<String>,
    pub effects: Vec<String>,
    pub qualities: Vec<String>,
    pub ammo: Vec<String>,
    pub weight: Vec<String>,
}

impl Why {
    /// Everything that's been changed, a line for each column.
    pub fn lines(&self) -> Vec<String> {
        let none = Vec::new();
        [
            ("target number", if self.tn_changed { &self.tn } else { &none }),
            ("damage", &self.damage),
            ("damage type", &self.damage_type),
            ("rate", &self.rate),
            ("range", &self.range),
            ("effects", &self.effects),
            ("qualities", &self.qualities),
            ("ammo", &self.ammo),
            ("weight", &self.weight),
        ]
        .into_iter()
        .filter(|(_, lines)| !lines.is_empty())
        .map(|(what, lines)| format!("{what}: {}", lines.join("; ")))
        .collect()
    }

    /// Notes what `from` made of the weapon.
    fn step(&mut self, was: &WeaponStats, is: &WeaponStats, from: &str) {
        if let (Some(a), Some(b)) = (was.damage, is.damage) {
            more(&mut self.damage, b - a, " CD", from);
        }
        if was.damage_type != is.damage_type {
            self.damage_type.push(format!("{}: {from}", is.damage_type));
        }
        more(&mut self.rate, is.rate - was.rate, "", from);
        if was.range != is.range {
            self.range.push(format!("{}: {from}", range_name(&is.range)));
        }
        named(&mut self.effects, &was.effects, &is.effects, from);
        named(&mut self.qualities, &was.qualities, &is.qualities, from);
        if was.ammo != is.ammo {
            self.ammo.extend(is.ammo.iter().map(|a| format!("{a}: {from}")));
        }
    }
}

fn more(lines: &mut Vec<String>, by: i64, unit: &str, from: &str) {
    if by != 0 {
        lines.push(format!("{by:+}{unit} {from}"));
    }
}

/// Effects or qualities that came, went or got another number.
fn named(lines: &mut Vec<String>, was: &[(String, Option<i64>)], is: &[(String, Option<i64>)], from: &str) {
    for (name, value) in is {
        match was.iter().find(|(n, _)| n == name) {
            None => lines.push(format!("{}: {from}", show_with_value(name, *value))),
            Some((_, old)) if old != value => lines.push(format!("{} -> {}: {from}", show_with_value(name, *old), show_with_value(name, *value))),
            Some(_) => {}
        }
    }
    for (name, value) in was.iter().filter(|(n, _)| !is.iter().any(|(x, _)| x == n)) {
        lines.push(format!("no {}: {from}", show_with_value(name, *value)));
    }
}

/// What it has by itself goes first, where something was changed.
fn by_itself(lines: &mut Vec<String>, own: &str) {
    if !lines.is_empty() {
        lines.insert(0, format!("{} by itself", if own.trim().is_empty() { "none" } else { own }));
    }
}

/// Damage and type when the target is one of `who`; `None` where nothing
/// changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowAgainst {
    pub who: String,
    pub damage: Option<String>,
    pub damage_type: Option<String>,
}

impl WeaponRow {
    /// "10 CD Ph/En against robots or power armor"
    pub fn against_text(&self) -> Option<String> {
        let a = self.against.as_ref()?;
        let damage = a.damage.as_deref().unwrap_or(&self.damage);
        let kind = a.damage_type.as_deref().unwrap_or(&self.damage_type);
        Some(format!("{} {} against {}", damage.trim(), kind.trim(), a.who))
    }

    pub fn damage_star(&self) -> bool {
        self.against.as_ref().is_some_and(|a| a.damage.is_some())
    }

    pub fn type_star(&self) -> bool {
        self.against.as_ref().is_some_and(|a| a.damage_type.is_some())
    }

    /// Damage and type with an asterisk where some targets get another.
    pub fn damage_marked(&self) -> String {
        format!("{}{}", self.damage, if self.damage_star() { "*" } else { "" })
    }

    pub fn type_marked(&self) -> String {
        format!("{}{}", self.damage_type, if self.type_star() { "*" } else { "" })
    }
}

pub fn weapon_rows(
    weapons: &[WeaponItem],
    facts: &CharacterFacts,
    plan: &SkillPlan,
    details: &ItemDetails,
    names: &ItemNames,
) -> Vec<WeaponRow> {
    // what the character is right now (Adrenaline Rush), then per-weapon perk bonuses
    let eff = effective_facts(facts);
    let usual = facts;
    let facts = &eff;
    let stats = derive(facts);
    let mut rows = Vec::new();
    for weapon in weapons {
        let Some(detail) = details.weapons.get(&weapon.weapon_id) else {
            rows.push(WeaponRow {
                name: format!("weapon {}", weapon.weapon_id),
                skill: "-".into(),
                skill_kind: None,
                tn: "-".into(),
                tagged: false,
                damage: String::new(),
                effects: String::new(),
                damage_type: String::new(),
                rate: String::new(),
                range: String::new(),
                qualities: String::new(),
                ammo: "-".into(),
                weight: String::new(),
                mods: String::new(),
                against: None,
                why: Why::default(),
            });
            continue;
        };
        // the weapon's own numbers, then each attached mod in turn
        let mut modded = WeaponStats {
            damage: detail.damage.trim().parse::<i64>().ok(),
            damage_type: detail.damage_type.clone(),
            rate: detail.rate,
            range: detail.range.clone(),
            effects: detail.effects.clone(),
            qualities: detail.qualities.clone(),
            ammo: None,
            notes: Vec::new(),
            skill: None,
        };
        let own = modded.clone();
        let mut why = Why::default();
        // applies some effects and notes what they came to
        let change = |stats: &mut WeaponStats, why: &mut Why, effects: &[String], from: &str| {
            let was = stats.clone();
            apply_mod(stats, effects, &details.effect_names);
            why.step(&was, stats, from);
            if was.skill != stats.skill {
                why.tn_changed = true;
            }
        };
        let mut weight = detail.weight;
        let mut prefixes: Vec<String> = Vec::new();
        let mut mod_lines: Vec<String> = Vec::new();
        for mod_id in &weapon.mod_ids {
            if let Some(m) = details.mods.get(mod_id) {
                change(&mut modded, &mut why, &m.effects, &m.name);
                more(&mut why.weight, m.weight, "", &m.name);
                weight += m.weight;
                if !m.prefix.trim().is_empty() {
                    prefixes.push(m.prefix.trim().to_string());
                }
                mod_lines.push(format!("{}: {}", m.name, m.effects.join(", ")));
            }
        }
        // a mod can change the skill (Party Favor makes a Juggling Pin an explosive)
        let skill = modded
            .skill
            .as_deref()
            .and_then(Skill::from_name)
            .or_else(|| Skill::from_id(detail.skill_id));
        let ammo = details.weapon_ammo(weapon);
        let loaded = ammo.as_ref().map(|a| (a.loaded, details.ammo_effects(a.usual, a.loaded))).filter(|(_, e)| !e.is_empty());
        if let Some((id, effects)) = loaded {
            let kind = details.ammo.get(&id).map(|k| k.name.as_str()).unwrap_or("ammo");
            change(&mut modded, &mut why, &effects, kind);
            mod_lines.push(format!("{kind}: {}", effects.join(", ")));
        }
        let legendary = weapon.legendary_id.and_then(|l| details.weapon_legendary.iter().find(|x| x.id == l));
        if let Some(l) = legendary {
            // the parts that always apply (Mighty +2CD, Rapid +3 rate, ...)
            change(&mut modded, &mut why, &fallout_core::legendary_mod_effects(&l.effect), &format!("{} (legendary)", l.name));
            prefixes.insert(0, l.name.clone());
            mod_lines.push(format!("legendary: {}: {}", l.name, l.effect));
        }
        let name = if prefixes.is_empty() {
            detail.name.clone()
        } else {
            format!("{} {}", prefixes.join(" "), detail.name)
        };

        let (skill_name, tn, tagged) = match skill {
            Some(skill) => {
                let a = skill.attribute();
                let (now, before) = (facts.special[a], usual.special[a]);
                let usually = if now == before { String::new() } else { format!(" (usually {before})") };
                why.tn = vec![format!("{now} {}{usually}", a.name()), format!("{:+} {}", plan.effective(skill), skill.name())];
                why.tn_changed |= now != before;
                (skill_short(skill).to_string(), (now + plan.effective(skill)).to_string(), plan.is_tagged(skill))
            }
            None => ("-".to_string(), "-".to_string(), false),
        };
        // perks look at the modded weapon (a mod can make it two-handed or
        // raise its rate past Commando's threshold)
        let has_quality = |q: &str| modded.qualities.iter().any(|(n, _)| n.eq_ignore_ascii_case(q));
        let perks = weapon_perks(
            facts,
            &WeaponInfo {
                name: detail.name.clone(),
                skill_id: skill.map(|s| s.id()).unwrap_or(detail.skill_id),
                rate: modded.rate,
                two_handed: has_quality("Two-Handed"),
                blast: has_quality("Blast"),
                accurate: has_quality("Accurate"),
            },
        );
        let extra_cd: i64 = perks.iter().map(|p| p.bonus.extra_cd as i64).sum();
        let extra_rate: i64 = perks.iter().map(|p| p.bonus.rate as i64).sum();
        // melee and unarmed bonus dice are folded into the number
        let melee = stats.melee_damage;
        let melee_bonus = match skill {
            Some(Skill::MeleeWeapons) => melee.base as i64,
            Some(Skill::Unarmed) => (melee.base + melee.unarmed_extra) as i64,
            _ => 0,
        };
        if melee_bonus > 0 {
            let strong = facts.special[fallout_core::Attribute::Strength];
            let fist = if skill == Some(Skill::Unarmed) { melee.unarmed_extra as i64 } else { 0 };
            more(&mut why.damage, melee_bonus - fist, " CD", &format!("melee modifier (STR {strong}{})", if melee.from_trait > 0 { " and a trait" } else { "" }));
            more(&mut why.damage, fist, " CD", "Iron Fist");
        }
        let mut shown_effects = modded.effects.clone();
        let mut shown_qualities = modded.qualities.clone();
        for p in &perks {
            let from = if p.rank > 1 { format!("{} (rank {})", p.name, p.rank) } else { p.name.to_string() };
            if modded.damage.is_some() {
                more(&mut why.damage, p.bonus.extra_cd as i64, " CD", &from);
            }
            more(&mut why.rate, p.bonus.rate as i64, "", &from);
            let (effects, qualities) = (shown_effects.clone(), shown_qualities.clone());
            apply_to_effects(&mut shown_effects, &p.bonus);
            apply_to_qualities(&mut shown_qualities, &p.bonus);
            named(&mut why.effects, &effects, &shown_effects, &from);
            named(&mut why.qualities, &qualities, &shown_qualities, &from);
        }
        let damage = match modded.damage {
            Some(n) => format!("{} CD", n + extra_cd + melee_bonus),
            None if melee_bonus > 0 => format!("{} CD +{melee_bonus}", detail.damage),
            None => format!("{} CD", detail.damage),
        };
        let against = fallout_core::against(&modded.notes).map(|a| RowAgainst {
            who: a.who,
            damage: (a.more != 0).then(|| match modded.damage {
                Some(n) => format!("{} CD", (n + a.more).max(1) + extra_cd + melee_bonus),
                None => format!("{damage} {:+}", a.more),
            }),
            damage_type: a.damage_type.filter(|t| *t != modded.damage_type),
        });
        let effects: Vec<String> = shown_effects.iter().map(|(n, val)| with_value(n, *val)).collect();
        let qualities: Vec<String> = shown_qualities.iter().map(|(n, val)| with_value(n, *val)).collect();
        // rules-text mod effects stay out of the column (it is kept narrow);
        // they are in the mods tooltip on the weapon name
        let ammo_now = &ammo;
        let ammo = match (ammo_now, &modded.ammo) {
            (Some(a), _) => names.ammo.get(&a.loaded).cloned().unwrap_or_else(|| format!("ammo {}", a.loaded)),
            // a caliber that isn't in the database
            (None, Some(name)) => name.clone(),
            (None, None) => "-".to_string(),
        };
        if let Some(a) = ammo_now.as_ref().filter(|a| a.loaded != a.usual) {
            why.ammo.push(format!("usually {}", names.ammo.get(&a.usual).map(String::as_str).unwrap_or("something else")));
        }
        let listed = |list: &[(String, Option<i64>)]| list.iter().map(|(n, v)| with_value(n, *v)).collect::<Vec<_>>().join(", ");
        by_itself(&mut why.damage, &if own.damage.is_some() { format!("{} CD", detail.damage.trim()) } else { detail.damage.clone() });
        by_itself(&mut why.damage_type, &own.damage_type);
        by_itself(&mut why.rate, &own.rate.to_string());
        by_itself(&mut why.range, range_name(&own.range));
        by_itself(&mut why.effects, &listed(&own.effects));
        by_itself(&mut why.qualities, &listed(&own.qualities));
        by_itself(&mut why.weight, &detail.weight.to_string());
        rows.push(WeaponRow {
            name,
            skill: skill_name,
            skill_kind: skill,
            tn,
            tagged,
            damage,
            effects: wrap_list(&effects, EFFECT_LINE),
            damage_type: modded.damage_type.clone(),
            rate: (modded.rate + extra_rate).to_string(),
            range: if modded.range.is_empty() { "-".to_string() } else { modded.range.clone() },
            qualities: wrap_list(&qualities, QUALITY_LINE),
            ammo,
            weight: weight.to_string(),
            mods: {
                // the weapon's own special rules, then what each mod does
                let mut lines: Vec<String> = detail.special.iter().map(|s| format!("special: {s}")).collect();
                lines.extend(mod_lines);
                lines.join("\n")
            },
            against,
            why,
        });
    }
    rows
}

pub fn record_inventory(r: &CharacterRecord) -> fallout_core::Inventory {
    fallout_core::Inventory {
        caps: r.caps.max(0) as u32,
        misc: r.misc.clone(),
        junk: r.junk[0].max(0) as u32,
        weapons: r.weapons.clone(),
        apparel: r.apparel.iter().map(|a| a.apparel_id).collect(),
        robot_modules: r.modules.iter().map(|m| m.module_id).collect(),
        consumables: r.consumables.iter().copied().collect(),
        gear: r.gear.iter().copied().collect(),
        ammo: r.ammo.iter().copied().collect(),
    }
}

/// The characters table's injury slots, by location.
pub const INJURY_SLOT_NAMES: [&str; fallout_core::INJURY_SLOTS] = [
    "Head", "Left Arm", "Right Arm", "Torso", "Left Leg", "Right Leg", "Optics", "Body", "Arm 1", "Arm 2", "Arm 3",
    "Thruster", "Left Track", "Right Track", "Wheel",
];

/// "Leather, Sturdy Left Arm" -> "Leather, Sturdy": the type of armor.
fn armor_type(name: &str) -> &str {
    const PLACES: [&str; 16] = [
        "Optics (Head)", "Left Arm", "Right Arm", "Left Leg", "Right Leg", "Arm 1", "Arm 2", "Arm 3", "Head", "Torso", "Body", "Optics", "Thruster",
        "Wheel", "Storage", "All",
    ];
    let mut name = name.trim();
    while let Some(rest) = PLACES.iter().find_map(|p| name.strip_suffix(p)).filter(|r| r.ends_with(' ')) {
        name = rest.trim_end();
    }
    name
}

impl ItemDetails {
    /// One type of armor on every location that type has a piece for, among
    /// those this character has (Funky Duds, Sizzling Style).
    fn full_set(&self, worn: &[ApparelPiece], kind: fallout_core::OriginKind) -> bool {
        let limbs = Limb::active_for(kind);
        let armor = |p: &&ApparelPiece| !p.dog && matches!(p.kind, ApparelKind::Armor | ApparelKind::PowerArmor | ApparelKind::RobotArmor);
        let covered = |of: &str, by: &mut dyn Iterator<Item = &ApparelPiece>| -> HashSet<Limb> {
            by.filter(armor).filter(|p| armor_type(&p.name) == of).flat_map(|p| p.covers.iter().copied()).filter(|l| limbs.contains(l)).collect()
        };
        worn.iter().filter(armor).any(|p| {
            let of = armor_type(&p.name);
            let made = covered(of, &mut self.apparel.values());
            // (a helmet that's its own type is no set)
            (made.contains(&Limb::Torso) || made.contains(&Limb::Body)) && covered(of, &mut worn.iter()).is_superset(&made)
        })
    }

    /// The facts with what the character wears and carries in them.
    pub fn geared(&self, mut facts: CharacterFacts, r: &CharacterRecord) -> CharacterFacts {
        facts.power_armor = self.frame_worn(&r.apparel).is_some();
        facts.full_set = self.full_set(&self.worn_set(&r.apparel), facts.kind());
        facts.encumbered = total_weight(r, &facts, self) > i64::from(derive(&effective_facts(&facts)).max_carry_weight);
        facts
    }
}

/// Everything carried, junk and loose mods included.
pub fn total_weight(record: &CharacterRecord, facts: &CharacterFacts, details: &ItemDetails) -> i64 {
    // Sturdy Frame: the armor they have on, but not power armor
    let on: i64 = record
        .apparel
        .iter()
        .filter(|a| a.equipped && a.on_frame.is_none())
        .filter(|a| details.apparel.get(&a.apparel_id).is_some_and(|p| matches!(p.kind, ApparelKind::Armor | ApparelKind::RobotArmor)))
        .filter(|a| !details.frames.contains(&a.apparel_id))
        .map(|a| {
            let mods: i64 = a.mod_ids.iter().filter_map(|m| details.apparel_mods.get(m)).map(|m| m.weight).sum();
            details.apparel_weight.get(&a.apparel_id).copied().unwrap_or(0) + mods
        })
        .sum();
    carried_weight(&record_inventory(record), details) - on
        + fallout_core::worn_armor_weight(facts, on)
        + junk_weight(facts) as i64
        + loose_weight(record, details)
}

// ---------------------------------------------------------------- mods

pub fn weapon_slot_name(details: &ItemDetails, slot: Option<i64>) -> String {
    match slot {
        Some(id) => details.weapon_slot_names.get(&id).cloned().unwrap_or_else(|| format!("slot {id}")),
        None => "other".to_string(),
    }
}

pub fn apparel_slot_name(details: &ItemDetails, slot: Option<i64>) -> String {
    match slot {
        Some(id) => details.apparel_slot_names.get(&id).cloned().unwrap_or_else(|| format!("slot {id}")),
        None => "other".to_string(),
    }
}

pub fn weapon_mod_name(details: &ItemDetails, mod_id: i64) -> String {
    details.mods.get(&mod_id).map(|m| m.name.clone()).unwrap_or_else(|| format!("mod {mod_id}"))
}

pub fn apparel_mod_name(details: &ItemDetails, mod_id: i64) -> String {
    details.apparel_mods.get(&mod_id).map(|m| m.name.clone()).unwrap_or_else(|| format!("mod {mod_id}"))
}

/// What an apparel mod does, as one line: resistances first, then effects.
pub fn apparel_mod_summary(m: &ApparelModDetail) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (value, what) in [(m.phys_dr, "physical DR"), (m.enrg_dr, "energy DR"), (m.rads_dr, "radiation DR"), (m.health, "health")] {
        if value != 0 {
            parts.push(format!("{value:+} {what}"));
        }
    }
    parts.extend(m.effects.iter().cloned());
    parts.join(", ")
}

/// "Receiver: Hardened (for 10mm Pistol)"
fn carried_label(slot: String, name: String, for_name: Option<String>) -> String {
    match for_name {
        Some(item) => format!("{slot}: {name} (for {item})"),
        None => format!("{slot}: {name}"),
    }
}

pub fn carried_weapon_label(details: &ItemDetails, names: &ItemNames, m: &CarriedMod) -> String {
    let slot = weapon_slot_name(details, details.mods.get(&m.mod_id).and_then(|d| d.slot));
    let for_name = m.for_id.map(|id| names.weapons.get(&id).cloned().unwrap_or_else(|| format!("weapon {id}")));
    carried_label(slot, weapon_mod_name(details, m.mod_id), for_name)
}

pub fn carried_apparel_label(details: &ItemDetails, names: &ItemNames, m: &CarriedMod) -> String {
    let slot = apparel_slot_name(details, details.apparel_mods.get(&m.mod_id).and_then(|d| d.slot));
    let for_name = m.for_id.map(|id| names.apparel.get(&id).cloned().unwrap_or_else(|| format!("apparel {id}")));
    carried_label(slot, apparel_mod_name(details, m.mod_id), for_name)
}

/// Carried mods for the sheet's inventory: (name, weight, quantity).
pub fn carried_rows(r: &CharacterRecord, details: &ItemDetails, names: &ItemNames) -> Vec<(String, String, String)> {
    let mut rows = Vec::new();
    for m in r.weapon_mods.iter().filter(|m| m.quantity > 0) {
        let weight = details.mods.get(&m.mod_id).map(|d| d.weight).unwrap_or(0);
        rows.push((carried_weapon_label(details, names, m), weight.to_string(), m.quantity.to_string()));
    }
    for m in r.apparel_mods.iter().filter(|m| m.quantity > 0) {
        let weight = details.apparel_mods.get(&m.mod_id).map(|d| d.weight).unwrap_or(0);
        rows.push((carried_apparel_label(details, names, m), weight.to_string(), m.quantity.to_string()));
    }
    rows
}

/// What carried mods and mods on apparel weigh (mods on weapons are counted
/// with the weapon).
pub fn loose_weight(r: &CharacterRecord, details: &ItemDetails) -> i64 {
    let on_apparel: i64 = r
        .apparel
        .iter()
        .flat_map(|a| a.mod_ids.iter())
        .map(|m| details.apparel_mods.get(m).map(|d| d.weight).unwrap_or(0))
        .sum();
    on_apparel + carried_only_weight(r, details)
}

fn carried_only_weight(r: &CharacterRecord, details: &ItemDetails) -> i64 {
    let weapon: i64 = r
        .weapon_mods
        .iter()
        .map(|m| details.mods.get(&m.mod_id).map(|d| d.weight).unwrap_or(0) * m.quantity as i64)
        .sum();
    let apparel: i64 = r
        .apparel_mods
        .iter()
        .map(|m| details.apparel_mods.get(&m.mod_id).map(|d| d.weight).unwrap_or(0) * m.quantity as i64)
        .sum();
    weapon + apparel
}

/// Hover text for an owned piece of apparel: each mod and what it does.
pub fn apparel_mods_tooltip(details: &ItemDetails, mod_ids: &[i64]) -> String {
    mod_ids
        .iter()
        .map(|m| {
            let slot = apparel_slot_name(details, details.apparel_mods.get(m).and_then(|d| d.slot));
            let what = details.apparel_mods.get(m).map(apparel_mod_summary).unwrap_or_default();
            if what.is_empty() {
                format!("{slot}: {}", apparel_mod_name(details, *m))
            } else {
                format!("{slot}: {} ({what})", apparel_mod_name(details, *m))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// What a weapon mod does, as one line.
pub fn weapon_mod_summary(details: &ItemDetails, mod_id: i64) -> String {
    details.mods.get(&mod_id).map(|m| m.effects.join(", ")).unwrap_or_default()
}

/// A weapon's slots that are closed with the mods it has on now (a Muzzle
/// slot without a barrel that allows it).
pub fn closed_weapon_slots(details: &ItemDetails, weapon_id: i64, attached: &[i64]) -> Vec<i64> {
    let slots: &[SlotOptions] = details.weapon_mod_slots.get(&weapon_id).map(Vec::as_slice).unwrap_or(&[]);
    closed_slots(
        slots,
        attached,
        |m| details.mods.get(&m).map(|d| d.effects.as_slice()).unwrap_or(&[]),
        |s| details.weapon_slot_names.get(&s).cloned(),
    )
}

/// The mods (by name) that open `slot` on this weapon.
pub fn openers(details: &ItemDetails, slots: &[SlotOptions], slot: i64) -> Vec<String> {
    let name = weapon_slot_name(details, Some(slot)).to_lowercase();
    slots
        .iter()
        .flat_map(|s| s.mods.iter())
        .filter_map(|m| details.mods.get(m))
        .filter(|d| {
            d.effects.iter().any(|e| {
                matches!(fallout_core::parse_mod_effect(e), fallout_core::ModEffect::AllowsSlot(n) if n.to_lowercase() == name)
            })
        })
        .map(|d| d.name.clone())
        .collect()
}

/// The calibers a kind of ammunition is listed under.
pub fn ammo_groups(details: &ItemDetails, id: i64) -> Vec<String> {
    let name = |id: i64| details.ammo.get(&id).map(|a| a.name.clone());
    let mut out: Vec<String> = details.ammo_variants.iter().filter(|(base, variants)| **base == id || variants.contains(&id)).filter_map(|(base, _)| name(*base)).collect();
    if out.is_empty() && details.ammo.get(&id).is_some_and(|a| a.thrown) {
        out.push("thrown and placed".into());
    }
    out.sort();
    out.dedup();
    out
}

/// Apparel groups in the order they are listed.
pub const APPAREL_GROUPS: [&str; 8] = [
    "armor",
    "power armor",
    "robot armor",
    "headgear",
    "outfit",
    "clothing",
    "dog armor",
    "other",
];

/// Which group a piece of apparel is listed under.
pub fn apparel_group(details: &ItemDetails, id: i64) -> usize {
    use fallout_core::ApparelKind;
    match details.apparel.get(&id) {
        None => 7,
        Some(piece) if piece.dog => 6,
        Some(piece) => match piece.kind {
            ApparelKind::Armor => 0,
            ApparelKind::PowerArmor => 1,
            ApparelKind::RobotArmor => 2,
            ApparelKind::Headgear => 3,
            ApparelKind::Outfit => 4,
            ApparelKind::Clothing => 5,
        },
    }
}

/// A weapon's range in full.
pub fn range_name(code: &str) -> &str {
    match code {
        "C" => "Close",
        "M" => "Medium",
        "L" => "Long",
        "R" => "Reach",
        "X" => "Extreme",
        "" => "-",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn qualities_wrap_between_names() {
        assert_eq!(wrap_list(&list(&["Close Quarters", "Reliable"]), 16), "Close Quarters,\nReliable");
        assert_eq!(wrap_list(&list(&["Accurate", "Recon"]), 16), "Accurate, Recon");
        assert_eq!(wrap_list(&list(&[]), 16), "");
        assert_eq!(wrap_list(&list(&["Two-Handed"]), 16), "Two-Handed");
    }

    #[test]
    fn weapon_skills_are_two_letters() {
        assert_eq!(skill_short(Skill::SmallGuns), "SG");
        assert_eq!(skill_short(Skill::Athletics), "At");
        assert_eq!(skill_short(Skill::Unarmed), "Un");
    }

    #[test]
    fn carried_labels_name_what_they_are_for() {
        assert_eq!(carried_label("Barrel".into(), "Long".into(), Some("Laser Gun".into())), "Barrel: Long (for Laser Gun)");
        assert_eq!(carried_label("Barrel".into(), "Long".into(), None), "Barrel: Long");
    }
}
