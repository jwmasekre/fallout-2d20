//! Using a consumable: healing, radiation, and the effects that stay on the
//! character until they are ended.
//!
//! Most consumable effects are rules text ("+2 Radiation damage
//! resistance", "RR1d20 STR&END"), so they are not applied to the numbers;
//! they are listed as active effects the player ends when they run out.
//! Healing and radiation, taken or cured, are applied. A plain "+N HP" effect counts as
//! healing.

/// A consumable as the database describes it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConsumableInfo {
    pub id: i64,
    pub name: String,
    /// Hit points healed.
    pub heals: i64,
    /// Radiation taken.
    pub rads: i64,
    pub effects: Vec<String>,
    /// Duration code: "I" instant, "B" brief, "L" lasting, "0" none given.
    pub duration: String,
    /// Addiction rating (used from 1.5.0).
    pub addiction: i64,
    /// A publication: the perk it teaches.
    pub teaches: Option<i64>,
}

/// What the duration code means, for showing.
pub fn duration_label(code: &str) -> &'static str {
    match code.trim() {
        "I" | "i" => "instant",
        "B" | "b" => "brief",
        "L" | "l" => "lasting",
        _ => "until ended",
    }
}

/// An effect that stays until ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEffect {
    pub consumable_id: i64,
    pub name: String,
    pub effects: Vec<String>,
    pub duration: String,
}

/// The result of using one consumable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UseOutcome {
    pub health: i64,
    pub rads: i64,
    /// Effects to list until ended.
    pub lasting: Option<NewEffect>,
    /// Instant effects that are rules text, to tell the player once.
    pub notes: Vec<String>,
}

/// "+2HP" or "+2 HP" -> 2. "+3MaxHP" is not healing.
fn plain_heal(effect: &str) -> Option<i64> {
    let t = effect.trim();
    let rest = t.strip_prefix('+')?;
    let number = rest.strip_suffix("HP").or_else(|| rest.strip_suffix("hp"))?.trim();
    number.parse().ok()
}

/// "-4RadDam", "Heals 2 Radiation damage", "Heal 10 Radiation Damage" ->
/// that many rads gone.
fn plain_cure(effect: &str) -> Option<i64> {
    let t = effect.trim().to_ascii_lowercase();
    if let Some(n) = t.strip_prefix('-').and_then(|r| r.strip_suffix("raddam")) {
        return n.trim().parse().ok();
    }
    let rest = t.strip_prefix("heals ").or_else(|| t.strip_prefix("heal "))?;
    let n = rest.strip_suffix(" radiation damage").or_else(|| rest.strip_suffix(" rad damage"))?;
    n.trim().parse().ok()
}

/// Radiation from irradiated food or drink (core rulebook p. 35): a combat
/// die for each level of it, 1 rad for each Effect, whatever they wear. Lead
/// Belly rolls again at rank 1, and at 2 there is none. (rads, what to say)
pub fn irradiated(rng: &mut crate::Rng, info: &ConsumableInfo, lead_belly: u32, immune: bool) -> (i64, String) {
    // some say so in words: "Roll 2 DC rather than 1..."
    let more = info.effects.iter().find_map(|e| e.strip_prefix("Roll ")?.split_whitespace().next()?.parse::<i64>().ok());
    let dice = if info.rads > 0 { more.unwrap_or(info.rads) } else { 0 };
    if dice == 0 {
        return (0, String::new());
    }
    if immune || lead_belly >= 2 {
        return (0, "irradiated, but it does nothing to them".into());
    }
    let mut roll = || crate::combat::roll_combat_dice_detail(rng, dice).1;
    let mut rads = roll();
    let mut again = "";
    if rads > 0 && lead_belly == 1 {
        rads = rads.min(roll());
        again = ", rolled again for Lead Belly";
    }
    let what = match rads {
        0 => "no rads".to_string(),
        1 => "1 rad".into(),
        n => format!("{n} rads"),
    };
    (rads, format!("irradiated, {dice} CD: {what}{again}"))
}

const NUKA_COLA: [&str; 2] = ["Nuka-Cola", "Nuka-Cherry"];
const BLOOD: [&str; 3] = ["Blood Pack", "Glowing Blood Pack", "Irradiated Blood"];
const PRESERVED: [&str; 16] = [
    "BlamCo Brand Mac and Cheese", "Canned Dog Food", "Cram", "Dandy Boy Apples", "Fancy Lads Snack Cakes", "Food Paste", "Gum Drops", "InstaMash",
    "Perfectly Preserved Pie", "Pork \u{2018}n\u{2019} Beans", "Potato Crisps", "Potted Meat", "Salisbury Steak", "Sugar Bombs", "Sweet Roll",
    "Yum-Yum Deviled Eggs",
];
const FRUIT_AND_VEGETABLES: [&str; 19] = [
    "Apple", "Banana Yucca Fruit", "Barrel Cactus Fruit", "Carrot", "Cherry Tomatoes", "Corn", "Crunchy Mutfruit", "Flesh Fruit", "Gourd",
    "Jalape\u{f1}o", "Melon", "Mutfruit", "Pear", "Potato", "Prickly Pear Fruit", "Silt Bean", "Tarberry", "Tato", "Xander Root",
];

/// The consumable as it works on somebody with these perks (8.26.0): what
/// heals more or irradiates less, and which perks did it. Fast Metabolism and
/// what comes after healing are `after_healing`'s.
pub fn for_perks(info: &ConsumableInfo, rank: impl Fn(i64) -> u32) -> (ConsumableInfo, Vec<&'static str>) {
    use crate::ids::perk;
    let mut out = info.clone();
    let mut by = Vec::new();
    let is = |list: &[&str]| list.iter().any(|n| n.eq_ignore_ascii_case(info.name.trim()));
    if rank(perk::OLD_WORLD_GOURMET) > 0 && is(&PRESERVED) {
        out.heals += 2;
        out.rads = (out.rads - 1).max(0);
        by.push("Old World Gourmet");
    }
    let cola = NUKA_COLA.iter().any(|n| info.name.starts_with(n));
    for (id, name, fits) in [
        (perk::COLA_NUT, "Cola Nut", cola),
        (perk::BLOODSUCKER, "Bloodsucker", is(&BLOOD)),
        (perk::TRIM_THE_FAT, "Trim the Fat!", is(&FRUIT_AND_VEGETABLES)),
    ] {
        if fits && rank(id) > 0 && out.heals > 0 {
            out.heals *= 2;
            by.push(name);
        }
    }
    if rank(perk::BLOODSUCKER) > 0 && is(&BLOOD) {
        out.rads = out.rads.min(1);
    }
    if rank(perk::PHARMACIST) > 0 && info.name.starts_with("RadAway") {
        out.effects.push(format!("-{}RadDam", 1 + rank(perk::PHARMACIST)));
        by.push("Pharmacist");
    }
    if rank(perk::PARTY_BOY_GIRL) > 0 && is_alcoholic(&info.effects) {
        out.heals += 2;
        by.push("Party Boy/Girl");
    }
    let heals = out.heals > 0 || out.effects.iter().any(|e| plain_heal(e).is_some_and(|n| n > 0));
    if rank(perk::FAST_METABOLISM) > 0 && heals {
        out.heals += i64::from(rank(perk::FAST_METABOLISM));
        by.push("Fast Metabolism");
    }
    (out, by)
}

/// What perks do once something was used: `before` is their HP until then,
/// `gained` the rads it gave them. Ghoulish heals some for the rads, and What
/// Rads? takes one away when anything healed.
pub fn after_healing(out: &mut UseOutcome, before: i64, full: i64, gained: i64, rank: impl Fn(i64) -> u32) -> Vec<&'static str> {
    use crate::ids::perk;
    let mut by = Vec::new();
    let ghoulish = i64::from(rank(perk::GHOULISH).min(3));
    let back = if ghoulish > 0 { gained / (5 - ghoulish) } else { 0 };
    let most = (full - out.rads).max(0);
    if back > 0 && out.health < most {
        out.health = (out.health + back).min(most);
        by.push("Ghoulish");
    }
    if rank(perk::WHAT_RADS) > 0 && out.health > before && out.rads > 0 {
        out.rads -= 1;
        by.push("What Rads?");
    }
    by
}

/// `full`: their maximum HP before radiation. `gained`: the rads it gives
/// them (`irradiated`). Rads are cured before anything heals, and new ones
/// come last.
pub fn use_consumable(info: &ConsumableInfo, health: i64, full: i64, rads: i64, gained: i64) -> UseOutcome {
    let cured: i64 = info.effects.iter().filter_map(|e| plain_cure(e)).sum();
    let left = (rads - cured).max(0);
    let max_health = (full - left).max(0);
    let mut heal = info.heals.max(0);
    let mut rest: Vec<String> = Vec::new();
    for effect in &info.effects {
        match plain_heal(effect) {
            Some(n) => heal += n.max(0),
            None if plain_cure(effect).is_some() => {}
            None => rest.push(effect.clone()),
        }
    }
    let new_rads = left + gained.max(0);
    let healed = (health + heal).min(max_health.max(health)).max(0);
    let new_health = crate::derived::health_with_rads(full, new_rads, healed);
    let instant = matches!(info.duration.trim(), "I" | "i");
    let (lasting, notes) = if rest.is_empty() {
        (None, Vec::new())
    } else if instant {
        (None, rest)
    } else {
        (
            Some(NewEffect {
                consumable_id: info.id,
                name: info.name.clone(),
                effects: rest,
                duration: info.duration.trim().to_string(),
            }),
            Vec::new(),
        )
    };
    UseOutcome { health: new_health, rads: new_rads, lasting, notes }
}

/// An addiction roll: one combat die per dose taken this session; the
/// character is addicted when the Effects rolled reach the consumable's
/// addiction rating.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddictionRoll {
    /// Face index of each die (0..6; see `combat_face_label`).
    pub faces: Vec<usize>,
    pub effects: u32,
    pub rating: i64,
    pub addicted: bool,
}

pub fn roll_addiction(rng: &mut crate::Rng, dice: u32, rating: i64) -> AddictionRoll {
    let faces: Vec<usize> = (0..dice).map(|_| rng.below(6) as usize).collect();
    addiction_result(faces, rating)
}

/// What changes an addiction roll for this character and this consumable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct AddictionRules {
    /// No roll: why the character can't become addicted.
    pub immune: Option<&'static str>,
    /// Dice taken off the roll (Chem Resistant 1: one fewer).
    pub fewer_dice: u32,
    /// The roll may be re-rolled (Blood Cleanser).
    pub reroll: bool,
}

impl AddictionRules {
    /// Dice to roll for this many doses (or drinks) this session.
    pub fn dice(&self, doses: u32) -> u32 {
        doses.saturating_sub(self.fewer_dice)
    }
}

/// Alcohol: Party Boy/Girl can't become addicted (Chem Resistant is for
/// chems). Chems: Chem Resistant rank 1 rolls one die fewer, rank 2 can't
/// become addicted. Blood Cleanser (power armor) allows a re-roll.
pub fn addiction_rules(alcohol: bool, chem_resistant: u32, party_boy_girl: bool, blood_cleanser: bool) -> AddictionRules {
    let mut out = AddictionRules { reroll: blood_cleanser, ..AddictionRules::default() };
    if alcohol {
        if party_boy_girl {
            out.immune = Some("Party Boy/Girl: can't become addicted to alcohol");
        }
    } else if chem_resistant >= 2 {
        out.immune = Some("Chem Resistant: can't become addicted to chems");
    } else if chem_resistant == 1 {
        out.fewer_dice = 1;
    }
    out
}

/// What a consumable does to addictions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddictionCure {
    None,
    /// Every addiction that can be cured (Addictol, Radscorpion Egg Omelette).
    All,
    /// One addiction, the player's choice (Chem Suppressant Syringe).
    One,
}

pub fn addiction_cure(effects: &[String]) -> AddictionCure {
    let mut out = AddictionCure::None;
    for e in effects {
        let e = e.to_lowercase();
        if !e.contains("addiction") {
            continue;
        }
        if e.contains("all addictions") {
            return AddictionCure::All;
        }
        if e.contains("one addiction") {
            out = AddictionCure::One;
        }
    }
    out
}

/// The drink is alcoholic (its effects list "Alcoholic").
pub fn is_alcoholic(effects: &[String]) -> bool {
    effects.iter().any(|e| e.trim().eq_ignore_ascii_case("alcoholic"))
}

/// What a set of faces means for an addiction rating.
pub fn addiction_result(faces: Vec<usize>, rating: i64) -> AddictionRoll {
    let effects = faces.iter().filter(|f| combat_face_is_effect(**f)).count() as u32;
    AddictionRoll { addicted: rating > 0 && effects as i64 >= rating, faces, effects, rating }
}

/// Combat die faces: 1, 2, blank, blank, 1 with an Effect, 1 with an Effect.
pub fn combat_face_is_effect(face: usize) -> bool {
    face >= 4
}

pub fn combat_face_label(face: usize) -> &'static str {
    match face {
        0 => "1",
        1 => "2",
        2 | 3 => "0",
        _ => "1E",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perks_make_the_most_of_food_and_drink() {
        use crate::ids::perk;
        let named = |name: &str, heals, rads, effects: &[&str]| ConsumableInfo { name: name.into(), ..item(heals, rads, effects, "0") };
        let with = |info: &ConsumableInfo, perks: &[(i64, u32)]| {
            let (i, by) = for_perks(info, |id| perks.iter().find(|(p, _)| *p == id).map_or(0, |(_, r)| *r));
            (i.heals, i.rads, by.len())
        };
        let (cola, cram, blood) = (named("Nuka-Cola Quantum", 10, 1, &["+5 AP"]), named("Cram", 5, 1, &[]), named("Irradiated Blood", 3, 2, &[]));
        assert_eq!(with(&cola, &[(perk::COLA_NUT, 1), (perk::FAST_METABOLISM, 2)]), (22, 1, 2));
        assert_eq!(with(&named("Nuka-Wing Meat", 11, 2, &[]), &[(perk::COLA_NUT, 1)]), (11, 2, 0));
        assert_eq!(with(&cram, &[(perk::OLD_WORLD_GOURMET, 1)]), (7, 0, 1));
        assert_eq!(with(&blood, &[(perk::BLOODSUCKER, 1)]), (6, 1, 1));
        assert_eq!(with(&named("Beer", 0, 0, &["Alcoholic"]), &[(perk::PARTY_BOY_GIRL, 1), (perk::FAST_METABOLISM, 1)]), (3, 0, 2));
        assert_eq!(with(&named("Tato", 3, 1, &[]), &[(perk::TRIM_THE_FAT, 1)]), (6, 1, 1));
        // nothing healed, nothing added
        assert_eq!(with(&named("Rad-X", 0, 0, &["+6RadDR"]), &[(perk::FAST_METABOLISM, 3)]), (0, 0, 0));
        let (away, _) = for_perks(&named("RadAway", 0, 0, &["-4RadDam"]), |id| u32::from(id == perk::PHARMACIST) * 2);
        assert_eq!(use_consumable(&away, 5, 20, 10, 0).rads, 3);

        let mut out = UseOutcome { health: 8, rads: 4, lasting: None, notes: Vec::new() };
        let ranks = |id| if id == perk::GHOULISH { 3 } else { u32::from(id == perk::WHAT_RADS) };
        assert_eq!(after_healing(&mut out, 5, 20, 2, ranks), ["Ghoulish", "What Rads?"]);
        assert_eq!((out.health, out.rads), (9, 3));
        assert!(after_healing(&mut out, 9, 20, 0, |_| 1).is_empty());
    }

    fn item(heals: i64, rads: i64, effects: &[&str], duration: &str) -> ConsumableInfo {
        ConsumableInfo {
            id: 1,
            name: "Thing".into(),
            heals,
            rads,
            effects: effects.iter().map(|s| s.to_string()).collect(),
            duration: duration.into(),
            addiction: 0,
            teaches: None,
        }
    }

    #[test]
    fn food_heals_and_irradiates() {
        let out = use_consumable(&item(4, 1, &[], "0"), 5, 12, 2, 1);
        assert_eq!((out.health, out.rads), (9, 3));
        assert!(out.lasting.is_none() && out.notes.is_empty());
        // never past the maximum, never lowers health already above it
        assert_eq!(use_consumable(&item(10, 0, &[], "0"), 8, 12, 0, 0).health, 12);
        assert_eq!(use_consumable(&item(1, 0, &[], "0"), 14, 12, 0, 0).health, 14);
    }

    #[test]
    fn plain_hp_effects_count_as_healing() {
        let out = use_consumable(&item(0, 0, &["+2HP"], "I"), 3, 10, 0, 0);
        assert_eq!(out.health, 5);
        assert!(out.notes.is_empty());
        assert_eq!(plain_heal("+3MaxHP"), None);
        assert_eq!(plain_heal("+4 HP"), Some(4));
    }

    #[test]
    fn text_effects_last_or_are_told_once() {
        let out = use_consumable(&item(0, 0, &["RR1d20 STR&END", "+3MaxHP"], "L"), 5, 10, 0, 0);
        let effect = out.lasting.unwrap();
        assert_eq!(effect.effects, vec!["RR1d20 STR&END".to_string(), "+3MaxHP".to_string()]);
        assert_eq!(effect.duration, "L");
        let instant = use_consumable(&item(0, 0, &["Cure Illness"], "I"), 5, 10, 0, 0);
        assert!(instant.lasting.is_none());
        assert_eq!(instant.notes, vec!["Cure Illness".to_string()]);
        // food with an effect and no duration lasts until ended
        assert!(use_consumable(&item(6, 0, &["+2 Radiation damage resistance"], "0"), 5, 10, 0, 0).lasting.is_some());
    }

    #[test]
    fn durations_read_well() {
        assert_eq!(duration_label("L"), "lasting");
        assert_eq!(duration_label("B"), "brief");
        assert_eq!(duration_label("I"), "instant");
        assert_eq!(duration_label("0"), "until ended");
    }

    #[test]
    fn addiction_needs_enough_effects() {
        let r = addiction_result(vec![4, 0, 5], 2);
        assert_eq!(r.effects, 2);
        assert!(r.addicted);
        assert!(!addiction_result(vec![4, 1, 2], 2).addicted);
        assert!(!addiction_result(vec![5, 5], 0).addicted);
        let mut rng = crate::Rng::new(7);
        let r = roll_addiction(&mut rng, 3, 3);
        assert_eq!(r.faces.len(), 3);
        assert_eq!(r.addicted, r.effects >= 3);
        assert_eq!(combat_face_label(5), "1E");
    }

    #[test]
    fn perks_and_power_armor_change_addiction_rolls() {
        let chem = addiction_rules(false, 1, true, false);
        assert_eq!((chem.immune, chem.fewer_dice), (None, 1));
        assert_eq!(chem.dice(3), 2);
        assert_eq!(chem.dice(1), 0);
        assert!(addiction_rules(false, 2, false, false).immune.is_some());
        // Chem Resistant does nothing for alcohol; Party Boy/Girl does
        assert_eq!(addiction_rules(true, 2, false, false), AddictionRules::default());
        assert!(addiction_rules(true, 0, true, false).immune.is_some());
        assert!(addiction_rules(true, 0, false, true).reroll);
        let none = roll_addiction(&mut crate::Rng::new(1), 0, 2);
        assert!(none.faces.is_empty() && !none.addicted);
    }

    #[test]
    fn cures_and_alcohol_from_effect_text() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(addiction_cure(&s(&["Cure all addictions"])), AddictionCure::All);
        assert_eq!(addiction_cure(&s(&["Remove All Addictions"])), AddictionCure::All);
        assert_eq!(addiction_cure(&s(&["Treats all Addictions"])), AddictionCure::All);
        assert_eq!(addiction_cure(&s(&["+2 Fatigue", "Remove one addiction"])), AddictionCure::One);
        assert_eq!(addiction_cure(&s(&["+1AP"])), AddictionCure::None);
        assert!(is_alcoholic(&s(&["Alcoholic", "+1AP"])));
        assert!(!is_alcoholic(&s(&["Heal +2 HP with Alcohol"])));
    }

    #[test]
    fn rads_are_cured_first_and_hold_health_down() {
        // RadAway: 4 fewer, and the HP stays as it was
        let out = use_consumable(&item(0, 0, &["-4RadDam"], "I"), 6, 12, 6, 0);
        assert_eq!((out.health, out.rads, out.notes.len(), out.lasting.is_none()), (6, 2, 0, true));
        // healing stops at what the rads left leave
        let out = use_consumable(&item(8, 0, &["Heals 2 Radiation damage"], "0"), 5, 12, 4, 0);
        assert_eq!((out.health, out.rads, out.lasting), (10, 2, None));
        assert_eq!(use_consumable(&item(1, 0, &["Heal 2 Rad Damage"], "0"), 5, 12, 1, 0).rads, 0);
        // full health, then a rad: one less
        assert_eq!(use_consumable(&item(2, 1, &[], "0"), 12, 12, 0, 1).health, 11);
        // resistance isn't a cure
        assert_eq!(plain_cure("+2 Radiation damage resistance"), None);
    }

    #[test]
    fn irradiated_food_is_rolled_for() {
        let mut rng = crate::Rng::new(3);
        let meat = item(2, 1, &[], "0");
        let hits = (0..600).filter(|_| irradiated(&mut rng, &meat, 0, false).0 == 1).count();
        assert!((140..260).contains(&hits), "a third of the time, not {hits} of 600");
        let again = (0..600).filter(|_| irradiated(&mut rng, &meat, 1, false).0 == 1).count();
        assert!(again < hits);
        assert_eq!(irradiated(&mut rng, &meat, 2, false).0 + irradiated(&mut rng, &meat, 0, true).0, 0);
        assert_eq!(irradiated(&mut rng, &item(2, 0, &[], "0"), 0, false), (0, String::new()));
        let potted = item(6, 1, &["Roll 2 DC rather than 1 for determining Radiation damage when consumed"], "0");
        assert!(irradiated(&mut rng, &potted, 0, false).1.starts_with("irradiated, 2 CD"));
    }
}
