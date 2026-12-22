//! Weapon mods: reading the effect strings stored with each mod
//! ("+1CD Dam", "Gain Piercing 1", "Ammo = .38", ...) and applying them to
//! a weapon's numbers before perks are counted.
//!
//! Mods are applied in the order they are attached. Strings that are rules
//! text rather than a change to the numbers ("May re-roll hit location die")
//! are kept as notes so nothing a mod does is hidden.

/// One parsed mod effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModEffect {
    /// "3CD Dam": damage becomes 3.
    SetDamage(i64),
    /// "+1CD Dam" / "-1CD Dam".
    AddDamage(i64),
    /// "+1 Rate" / "-1 Rate".
    AddRate(i64),
    /// "2 Rate": rate becomes 2.
    SetRate(i64),
    /// "+1 Range" / "-1 Range": steps along close, medium, long, extreme.
    AddRange(i64),
    /// "Dam Type = Energy", "Energy Damage", "Both Physical and Energy".
    SetDamageType(String),
    /// "Ammo = .38".
    SetAmmo(String),
    /// "Gain Vicious", "Gain Piercing 1", "Gain Recoil (2)".
    Gain(String, Option<i64>),
    /// "Lose Inaccurate", "Lose Piercing 1".
    Lose(String, Option<i64>),
    /// "Weapon type becomes Explosives": the weapon uses another skill.
    SetSkill(String),
    /// "Allows Muzzle mods": the weapon gets that slot while this is on.
    AllowsSlot(String),
    /// "Add Bayonet weapon": attaching it also gives that weapon.
    AddsWeapon(String),
    /// Anything else, shown as written ("Allows Muzzle mods",
    /// "Add Bayonet weapon", "+1 Ammo/Atk", rules text).
    Note(String),
}

/// The short damage type code the weapons table uses (Ph, En, ...).
fn damage_type_code(text: &str) -> String {
    let t = text.trim().to_lowercase();
    match t.as_str() {
        "physical" | "ph" => "Ph".to_string(),
        "energy" | "en" => "En".to_string(),
        "radiation" | "rad" => "Rad".to_string(),
        "poison" | "poi" => "Poi".to_string(),
        "both physical and energy" | "ph/en" => "Ph/En".to_string(),
        _ => text.trim().to_string(),
    }
}

/// "Piercing 1" -> ("Piercing", Some(1)); "Recoil (2)" -> ("Recoil",
/// Some(2)); "Persistent(Energy)" -> ("Persistent (Energy)", None).
pub fn parse_name_and_value(text: &str) -> (String, Option<i64>) {
    let t = text.trim();
    // trailing "(n)" or "(text)"
    if let Some(open) = t.rfind('(') {
        if t.ends_with(')') {
            let inner = t[open + 1..t.len() - 1].trim();
            let name = t[..open].trim();
            if let Ok(n) = inner.parse::<i64>() {
                return (name.to_string(), Some(n));
            }
            return (format!("{name} ({inner})"), None);
        }
    }
    // trailing " n"
    if let Some((name, last)) = t.rsplit_once(' ') {
        if let Ok(n) = last.parse::<i64>() {
            return (name.trim().to_string(), Some(n));
        }
    }
    (t.to_string(), None)
}

/// A signed number at the start of `text`, ignoring a trailing "CD".
fn leading_number(text: &str) -> Option<i64> {
    let t = text.trim();
    let t = t.strip_suffix("CD").or_else(|| t.strip_suffix("cd")).unwrap_or(t).trim();
    let t = t.strip_prefix('+').unwrap_or(t);
    t.parse().ok()
}

pub fn parse_mod_effect(text: &str) -> ModEffect {
    let s = text.trim();
    let lower = s.to_lowercase();
    // damage type
    if let Some(rest) = s.strip_prefix("Dam Type").map(str::trim_start).and_then(|r| r.strip_prefix('=')) {
        return ModEffect::SetDamageType(damage_type_code(rest));
    }
    if lower == "energy damage" {
        return ModEffect::SetDamageType("En".to_string());
    }
    if lower == "both physical and energy" {
        return ModEffect::SetDamageType("Ph/En".to_string());
    }
    // the skill the weapon uses
    if let Some(rest) = s.strip_prefix("Weapon type becomes ") {
        return ModEffect::SetSkill(rest.trim().to_string());
    }
    // a slot this mod opens up, a weapon it brings with it
    if let Some(rest) = s.strip_prefix("Allows ").and_then(|r| r.strip_suffix(" mods")) {
        return ModEffect::AllowsSlot(rest.trim().to_string());
    }
    if let Some(rest) = s.strip_prefix("Add ").and_then(|r| r.strip_suffix(" weapon")) {
        return ModEffect::AddsWeapon(rest.trim().to_string());
    }
    // ammo
    if let Some(rest) = s.strip_prefix("Ammo").map(str::trim_start).and_then(|r| r.strip_prefix('=')) {
        return ModEffect::SetAmmo(rest.trim().to_string());
    }
    // qualities and effects gained or lost
    if let Some(rest) = s.strip_prefix("Gain ") {
        let (name, value) = parse_name_and_value(rest);
        return ModEffect::Gain(name, value);
    }
    if let Some(rest) = s.strip_prefix("Lose ") {
        let (name, value) = parse_name_and_value(rest);
        return ModEffect::Lose(name, value);
    }
    // "+1 Range" / "-1 Range"
    if let Some(rest) = s.strip_suffix(" Range") {
        if rest.starts_with('+') || rest.starts_with('-') {
            if let Some(n) = leading_number(rest) {
                return ModEffect::AddRange(n);
            }
        }
    }
    // "+1 Rate" / "-1 Rate" / "2 Rate"
    if let Some(rest) = s.strip_suffix(" Rate") {
        if let Some(n) = leading_number(rest) {
            return if rest.starts_with('+') || rest.starts_with('-') {
                ModEffect::AddRate(n)
            } else {
                ModEffect::SetRate(n)
            };
        }
    }
    // "+1CD Dam" / "-1CD Dam" / "3CD Dam" (but not "+1CD Dam on Sneak Attacks")
    if let Some(rest) = s.strip_suffix(" Dam") {
        if let Some(n) = leading_number(rest) {
            return if rest.starts_with('+') || rest.starts_with('-') {
                ModEffect::AddDamage(n)
            } else {
                ModEffect::SetDamage(n)
            };
        }
    }
    ModEffect::Note(s.to_string())
}

/// What an attack does to some targets only ("Against robots or power armor:
/// +4CD Dam"). Kept as notes by `apply_mod`; `against` adds them up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Against {
    pub who: String,
    /// Combat dice on top of the usual damage.
    pub more: i64,
    /// The damage type, when it's another one.
    pub damage_type: Option<String>,
}

/// The first such group of targets in a weapon's notes.
pub fn against(notes: &[String]) -> Option<Against> {
    let mut out: Option<Against> = None;
    for note in notes {
        let Some((who, effect)) = note.strip_prefix("Against ").and_then(|n| n.split_once(':')) else { continue };
        let effect = parse_mod_effect(effect);
        if !matches!(effect, ModEffect::AddDamage(_) | ModEffect::SetDamageType(_)) {
            continue;
        }
        let a = out.get_or_insert_with(|| Against { who: who.trim().to_string(), ..Against::default() });
        if a.who != who.trim() {
            continue;
        }
        match effect {
            ModEffect::AddDamage(n) => a.more += n,
            ModEffect::SetDamageType(t) => a.damage_type = Some(t),
            _ => {}
        }
    }
    out
}

/// The names of damage effects and qualities in the database, used to tell
/// which list a gained or lost name belongs to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EffectNames {
    pub effects: Vec<String>,
    pub qualities: Vec<String>,
}

/// "Piercing X" -> "piercing"; "Recoil (X)" -> "recoil";
/// "Persistent (Energy)" -> "persistent".
fn base_name(name: &str) -> String {
    let mut n = name.trim();
    if let Some(open) = n.find('(') {
        n = n[..open].trim();
    }
    let n = n.strip_suffix(" X").unwrap_or(n);
    n.trim().to_lowercase()
}

impl EffectNames {
    /// The database's own spelling for a name in `list`, if it is there.
    fn canonical<'a>(list: &'a [String], name: &str) -> Option<&'a String> {
        let base = base_name(name);
        list.iter().find(|n| base_name(n) == base)
    }

    /// `true` when the name is a damage effect, `false` for a quality (and
    /// for names in neither list, which are shown with the qualities).
    fn is_effect(&self, name: &str) -> bool {
        Self::canonical(&self.effects, name).is_some()
    }
}

/// A weapon's numbers as the table shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponStats {
    /// Combat dice; `None` when the database value is not a number.
    pub damage: Option<i64>,
    pub damage_type: String,
    pub rate: i64,
    /// Range code: C, M, L, X (or R for reach, which mods do not move).
    pub range: String,
    pub effects: Vec<(String, Option<i64>)>,
    pub qualities: Vec<(String, Option<i64>)>,
    /// Replacement ammo named by a mod, if any.
    pub ammo: Option<String>,
    /// Mod effects that are rules text rather than numbers.
    pub notes: Vec<String>,
    /// The skill a mod switched the weapon to, by name.
    pub skill: Option<String>,
}

const RANGES: [&str; 4] = ["C", "M", "L", "X"];

fn gain(list: &mut Vec<(String, Option<i64>)>, canonical: Option<&String>, name: &str, value: Option<i64>) {
    let base = base_name(name);
    match list.iter_mut().find(|(n, _)| base_name(n) == base) {
        Some((_, existing)) => {
            if let Some(v) = value {
                *existing = Some(existing.unwrap_or(0) + v);
            }
        }
        None => {
            // keep a value-less qualifier such as "Persistent (Energy)" as written
            let shown = match canonical {
                Some(c) if value.is_some() || !name.contains('(') => c.clone(),
                _ => name.to_string(),
            };
            list.push((shown, value));
        }
    }
}

fn lose(list: &mut Vec<(String, Option<i64>)>, name: &str, value: Option<i64>) {
    let base = base_name(name);
    if let Some(pos) = list.iter().position(|(n, _)| base_name(n) == base) {
        match (list[pos].1, value) {
            (Some(have), Some(v)) if v < have => list[pos].1 = Some(have - v),
            _ => {
                list.remove(pos);
            }
        }
    }
}

/// Applies one mod's effect strings to the weapon.
pub fn apply_mod(stats: &mut WeaponStats, effect_strings: &[String], names: &EffectNames) {
    for text in effect_strings {
        match parse_mod_effect(text) {
            ModEffect::SetDamage(n) => stats.damage = Some(n.max(1)),
            ModEffect::AddDamage(n) => {
                if let Some(d) = stats.damage.as_mut() {
                    *d = (*d + n).max(1);
                }
            }
            ModEffect::SetRate(n) => stats.rate = n.max(0),
            ModEffect::AddRate(n) => stats.rate = (stats.rate + n).max(0),
            ModEffect::AddRange(n) => {
                if let Some(at) = RANGES.iter().position(|r| *r == stats.range) {
                    let to = (at as i64 + n).clamp(0, RANGES.len() as i64 - 1) as usize;
                    stats.range = RANGES[to].to_string();
                }
            }
            ModEffect::SetDamageType(t) => stats.damage_type = t,
            ModEffect::SetAmmo(a) => stats.ammo = Some(a),
            ModEffect::Gain(name, value) => {
                if names.is_effect(&name) {
                    let c = EffectNames::canonical(&names.effects, &name);
                    gain(&mut stats.effects, c, &name, value);
                } else {
                    // a weapon can't be both (Core p. 90): the newer one stays
                    match base_name(&name).as_str() {
                        "reliable" => lose(&mut stats.qualities, "Unreliable", None),
                        "unreliable" => lose(&mut stats.qualities, "Reliable", None),
                        _ => {}
                    }
                    let c = EffectNames::canonical(&names.qualities, &name);
                    gain(&mut stats.qualities, c, &name, value);
                }
            }
            ModEffect::Lose(name, value) => {
                if names.is_effect(&name) {
                    lose(&mut stats.effects, &name, value);
                } else {
                    lose(&mut stats.qualities, &name, value);
                }
            }
            ModEffect::Note(n) => stats.notes.push(n),
            ModEffect::SetSkill(skill) => stats.skill = Some(skill),
            // slots and extra weapons are handled where mods are attached;
            // they are still listed with the mod's other effects
            ModEffect::AllowsSlot(_) | ModEffect::AddsWeapon(_) => {}
        }
    }
}

/// "Piercing X" with 2 -> "Piercing 2"; "Recoil (X)" with 3 -> "Recoil (3)";
/// "Vicious" -> "Vicious"; "Burst" with 2 -> "Burst 2".
pub fn show_with_value(name: &str, value: Option<i64>) -> String {
    match value {
        None => name.strip_suffix(" X").or_else(|| name.strip_suffix(" (X)")).unwrap_or(name).to_string(),
        Some(v) => {
            if let Some(stem) = name.strip_suffix(" (X)") {
                format!("{stem} ({v})")
            } else if let Some(stem) = name.strip_suffix(" X") {
                format!("{stem} {v}")
            } else {
                format!("{name} {v}")
            }
        }
    }
}

/// The parts of a weapon legendary effect that always apply, as mod effect
/// strings for `apply_mod` ("+2CD" -> "+2CD Dam", "Add Stun" -> "Gain
/// Stun", "+3 rate" -> "+3 Rate", "both physical and energy damage").
/// Conditional parts ("after Aim", "against ghouls", "if ...", "or ...")
/// are left out; they stay as the effect's text.
pub fn legendary_mod_effects(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text.to_string();
    if rest.to_lowercase().contains("both physical and energy") {
        out.push("both physical and energy".to_string());
        let lower = rest.to_lowercase();
        if let Some(at) = lower.find("and both physical and energy") {
            rest.truncate(at);
        }
    }
    const CONDITIONAL: [&str; 12] = [
        " if ", " or ", "against", "after", "when", " per ", "for every", "spend", " at ", "vs", "while", "once",
    ];
    for part in rest.split(',') {
        let part = part.trim();
        let lower = format!(" {} ", part.to_lowercase());
        if part.is_empty() || CONDITIONAL.iter().any(|w| lower.contains(w)) {
            continue;
        }
        if let Some(n) = part.strip_suffix("CD").and_then(|n| n.trim().parse::<i64>().ok()) {
            out.push(format!("{n:+}CD Dam"));
        } else if let Some(n) = part.to_lowercase().strip_suffix(" rate").and_then(|n| n.trim().parse::<i64>().ok()) {
            out.push(format!("{n:+} Rate"));
        } else if let Some(q) = part.strip_prefix("Add ") {
            out.push(format!("Gain {}", q.trim()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> EffectNames {
        EffectNames {
            effects: ["Burst", "Persistent", "Piercing X", "Spread", "Stun", "Vicious", "Radioactive"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            qualities: ["Accurate", "Close Quarters", "Inaccurate", "Two-Handed", "Unreliable", "Recoil (X)", "Ammo-Hungry (X)"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }

    fn pistol() -> WeaponStats {
        WeaponStats {
            damage: Some(4),
            damage_type: "Ph".to_string(),
            rate: 2,
            range: "C".to_string(),
            effects: vec![("Piercing X".to_string(), Some(1))],
            qualities: vec![("Close Quarters".to_string(), None), ("Recoil (X)".to_string(), Some(2))],
            ammo: None,
            notes: Vec::new(),
            skill: None,
        }
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn effect_strings_are_read() {
        assert_eq!(parse_mod_effect("+1CD Dam"), ModEffect::AddDamage(1));
        assert_eq!(parse_mod_effect("-1CD Dam"), ModEffect::AddDamage(-1));
        assert_eq!(parse_mod_effect("4CD Dam"), ModEffect::SetDamage(4));
        assert_eq!(parse_mod_effect("+2 Rate"), ModEffect::AddRate(2));
        assert_eq!(parse_mod_effect("-1 Rate"), ModEffect::AddRate(-1));
        assert_eq!(parse_mod_effect("+1 Range"), ModEffect::AddRange(1));
        assert_eq!(parse_mod_effect("-1 Range"), ModEffect::AddRange(-1));
        assert_eq!(parse_mod_effect("Dam Type = Energy"), ModEffect::SetDamageType("En".into()));
        assert_eq!(parse_mod_effect("Both Physical and Energy"), ModEffect::SetDamageType("Ph/En".into()));
        assert_eq!(parse_mod_effect("Ammo = .38"), ModEffect::SetAmmo(".38".into()));
        assert_eq!(parse_mod_effect("Ammo =Fusion Cell"), ModEffect::SetAmmo("Fusion Cell".into()));
        assert_eq!(parse_mod_effect("Ammo=5mm Grenades"), ModEffect::SetAmmo("5mm Grenades".into()));
        assert_eq!(parse_mod_effect("Gain Piercing 1"), ModEffect::Gain("Piercing".into(), Some(1)));
        assert_eq!(parse_mod_effect("Lose Recoil (2)"), ModEffect::Lose("Recoil".into(), Some(2)));
        assert_eq!(parse_mod_effect("Gain Persistent(Energy)"), ModEffect::Gain("Persistent (Energy)".into(), None));
        assert_eq!(parse_mod_effect("Gain Vicious"), ModEffect::Gain("Vicious".into(), None));
        assert_eq!(
            parse_mod_effect("+1CD Dam on Sneak Attacks"),
            ModEffect::Note("+1CD Dam on Sneak Attacks".into())
        );
        assert_eq!(parse_mod_effect("Add Bayonet weapon"), ModEffect::AddsWeapon("Bayonet".into()));
        assert_eq!(parse_mod_effect("+1 Ammo/Atk"), ModEffect::Note("+1 Ammo/Atk".into()));
    }

    #[test]
    fn numbers_change_and_stay_sane() {
        let mut w = pistol();
        apply_mod(&mut w, &strings(&["+3CD Dam", "+1 Rate", "+1 Range"]), &names());
        assert_eq!((w.damage, w.rate, w.range.as_str()), (Some(7), 3, "M"));
        apply_mod(&mut w, &strings(&["-9CD Dam", "-5 Rate", "+5 Range"]), &names());
        assert_eq!((w.damage, w.rate, w.range.as_str()), (Some(1), 0, "X"));
        apply_mod(&mut w, &strings(&["5CD Dam", "-9 Range"]), &names());
        assert_eq!((w.damage, w.range.as_str()), (Some(5), "C"));
        // reach is not on the ladder
        let mut melee = pistol();
        melee.range = "R".into();
        apply_mod(&mut melee, &strings(&["+1 Range"]), &names());
        assert_eq!(melee.range, "R");
    }

    #[test]
    fn gains_and_losses_go_to_the_right_list() {
        let mut w = pistol();
        apply_mod(
            &mut w,
            &strings(&["Gain Piercing 1", "Gain Vicious", "Lose Close Quarters", "Gain Inaccurate", "Lose Recoil (1)"]),
            &names(),
        );
        assert_eq!(w.effects, vec![("Piercing X".to_string(), Some(2)), ("Vicious".to_string(), None)]);
        assert_eq!(w.qualities, vec![("Recoil (X)".to_string(), Some(1)), ("Inaccurate".to_string(), None)]);
        apply_mod(&mut w, &strings(&["Lose Piercing 5", "Lose Recoil (1)"]), &names());
        assert_eq!(w.effects, vec![("Vicious".to_string(), None)]);
        assert_eq!(w.qualities, vec![("Inaccurate".to_string(), None)]);
        // a new valued name uses the database spelling
        apply_mod(&mut w, &strings(&["Gain Ammo-Hungry (2)", "Gain Persistent(Energy)"]), &names());
        assert!(w.qualities.contains(&("Ammo-Hungry (X)".to_string(), Some(2))));
        assert!(w.effects.contains(&("Persistent (Energy)".to_string(), None)));
    }

    #[test]
    fn some_targets_take_more() {
        let mut w = pistol();
        let slug = ["+1CD Dam", "Against robots or power armor: +4CD Dam", "Against robots or power armor: Both Physical and Energy"];
        apply_mod(&mut w, &strings(&slug), &names());
        assert_eq!((w.damage, w.damage_type.as_str()), (Some(5), "Ph"));
        let a = against(&w.notes).unwrap();
        assert_eq!((a.who.as_str(), a.more, a.damage_type.as_deref()), ("robots or power armor", 4, Some("Ph/En")));
        assert_eq!(against(&strings(&["Against the odds: a story", "May re-roll"])), None);
    }

    #[test]
    fn reliable_or_unreliable_not_both() {
        let mut w = pistol();
        w.qualities = vec![("Reliable".to_string(), None)];
        apply_mod(&mut w, &strings(&["Gain Unreliable 2"]), &names());
        assert_eq!(w.qualities, vec![("Unreliable".to_string(), Some(2))]);
        assert_eq!(show_with_value("Unreliable", Some(2)), "Unreliable 2");
        apply_mod(&mut w, &strings(&["Gain Reliable"]), &names());
        assert_eq!(w.qualities, vec![("Reliable".to_string(), None)]);
    }

    #[test]
    fn type_ammo_and_notes() {
        let mut w = pistol();
        apply_mod(&mut w, &strings(&["Dam Type = Energy", "Ammo = .38", "May re-roll hit location die"]), &names());
        assert_eq!(w.damage_type, "En");
        assert_eq!(w.ammo.as_deref(), Some(".38"));
        assert_eq!(w.notes, vec!["May re-roll hit location die".to_string()]);
    }

    #[test]
    fn values_fill_the_placeholder() {
        assert_eq!(show_with_value("Piercing X", Some(2)), "Piercing 2");
        assert_eq!(show_with_value("Recoil (X)", Some(3)), "Recoil (3)");
        assert_eq!(show_with_value("Vicious", None), "Vicious");
        assert_eq!(show_with_value("Burst", Some(2)), "Burst 2");
        assert_eq!(show_with_value("Piercing X", None), "Piercing");
    }

    #[test]
    fn slots_weapons_and_skills_from_mods() {
        assert_eq!(parse_mod_effect("Allows Muzzle mods"), ModEffect::AllowsSlot("Muzzle".into()));
        assert_eq!(parse_mod_effect("Add Large Bayonet weapon"), ModEffect::AddsWeapon("Large Bayonet".into()));
        assert_eq!(parse_mod_effect("Weapon type becomes Explosives"), ModEffect::SetSkill("Explosives".into()));
        let mut w = pistol();
        apply_mod(&mut w, &strings(&["+3CD Dam", "Weapon type becomes Explosives"]), &names());
        assert_eq!(w.skill.as_deref(), Some("Explosives"));
        assert_eq!(w.damage, Some(7));
        assert!(w.notes.is_empty());
    }

    #[test]
    fn legendary_effects_that_always_apply() {
        assert_eq!(legendary_mod_effects("+2CD"), vec!["+2CD Dam"]);
        assert_eq!(legendary_mod_effects("+3 rate"), vec!["+3 Rate"]);
        assert_eq!(legendary_mod_effects("Add Piercing 2"), vec!["Gain Piercing 2"]);
        assert_eq!(legendary_mod_effects("+2CD, Add Vicious, Add Ammo-Hungry"), vec!["+2CD Dam", "Gain Vicious", "Gain Ammo-Hungry"]);
        assert_eq!(
            legendary_mod_effects("+2CD and both physical and energy damage"),
            vec!["both physical and energy", "+2CD Dam"]
        );
        // Violent: the Recoil part is a choice, the injury part conditional
        assert_eq!(legendary_mod_effects("+2CD, Injury at 4 Dam, Add Recoil(7) or +1 to Recoil"), vec!["+2CD Dam"]);
        assert!(legendary_mod_effects("+1CD after Aim").is_empty());
        assert!(legendary_mod_effects("Vicious against ghouls, or +2 Dam/effect if already Vicious").is_empty());
        assert!(legendary_mod_effects("+3CD against targets with full health").is_empty());
        let mut w = pistol();
        apply_mod(&mut w, &legendary_mod_effects("+2CD, Add Vicious"), &names());
        assert_eq!(w.damage, Some(6));
        assert!(w.effects.iter().any(|(e, _)| e == "Vicious"));
    }
}
