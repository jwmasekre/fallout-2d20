//! Perks whose effect shows on the sheet: the numbers they change after the
//! base rules in `derived`, and what they do to individual weapons.
//!
//! Effects that are plain additions to a stat (Toughness, Barbarian, Evasive,
//! Snakeater, Rad Resistance, Refractor, Life Giver, Strong Back, Iron Fist's
//! unarmed dice) live in `derived`. This module has the ones that depend on
//! how the character is doing right now (hp, junk), on what is worn, or on
//! the weapon in hand.
//!
//! Where the rules text is open to reading, the choice made is noted next to
//! the code and in docs/gui-notes.md.

use std::collections::{BTreeMap, BTreeSet};

use crate::attribute::Attribute;
use crate::derived::{max_health, DamageResistance};
use crate::equipment::{loadout_of, ApparelKind, ApparelPiece, Resistance};
use crate::facts::{CharacterFacts, Limb};
use crate::ids::perk;

/// Weight of one junk item before Pack Rat.
pub const JUNK_WEIGHT: i32 = 2;

// ---------------------------------------------------------- hp conditions

/// Adrenaline Rush: strength counts as 10 while hurt.
pub fn adrenaline_active(f: &CharacterFacts) -> bool {
    f.perk_rank(perk::ADRENALINE_RUSH) > 0
        && f.current_health.map(|h| h < max_health(f)).unwrap_or(false)
}

/// Nerd Rage!: under a quarter of maximum health.
pub fn nerd_rage_active(f: &CharacterFacts) -> bool {
    f.perk_rank(perk::NERD_RAGE) > 0
        && f.current_health.map(|h| h * 4 < max_health(f)).unwrap_or(false)
}

/// The character as skill checks and melee damage see it right now.
pub fn effective_facts(f: &CharacterFacts) -> CharacterFacts {
    let mut out = f.clone();
    if adrenaline_active(f) {
        out.special[Attribute::Strength] = 10;
    }
    out
}

// ------------------------------------------------------------------- junk

/// What the junk weighs: half (rounded up) with Pack Rat.
pub fn junk_weight(f: &CharacterFacts) -> i32 {
    let total = f.junk_pounds.unwrap_or(f.junk as i32 * JUNK_WEIGHT);
    if f.perk_rank(perk::PACK_RAT) > 0 {
        (total + 1) / 2
    } else {
        total
    }
}

// ------------------------------------------------------------------ armor

/// "A full set of armor": every limb the character has is covered by a worn
/// piece of armor, headgear, robot armor or power armor (clothing and
/// outfits do not count).
pub fn full_armor_set(worn: &[ApparelPiece], f: &CharacterFacts) -> bool {
    let limbs = Limb::active_for(f.kind());
    !limbs.is_empty()
        && limbs.iter().all(|limb| {
            worn.iter().any(|p| {
                matches!(
                    p.kind,
                    ApparelKind::Armor | ApparelKind::Headgear | ApparelKind::RobotArmor | ApparelKind::PowerArmor
                ) && p.covers.contains(limb)
            })
        })
}

/// Reflective eyewear, judged by name.
fn is_reflective_eyewear(piece: &ApparelPiece) -> bool {
    let name = piece.name.to_lowercase();
    ["sunglasses", "glasses", "goggles", "shades"].iter().any(|w| name.contains(w))
}

/// Metal armor, judged by name.
fn is_metal(piece: &ApparelPiece) -> bool {
    piece.name.to_lowercase().starts_with("metal")
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Defenses {
    /// Damage resistance on each limb: what is worn plus the perks.
    pub limbs: BTreeMap<Limb, Resistance>,
    /// Poison resistance (the same everywhere).
    pub poison: i32,
}

/// Resistances on every limb and against poison, with every perk counted:
/// the base ones from `derived` (applied to every limb), the ones that
/// depend on hp, junk or what is worn, and the apparel itself.
pub fn defenses(f: &CharacterFacts, worn: &[ApparelPiece]) -> Defenses {
    let eff = effective_facts(f);
    let base: DamageResistance = crate::derived::base_damage_resistance(&eff);
    let kind = f.kind();
    let mut limbs = loadout_of(worn, kind).limbs;

    // perks that add the same amount everywhere
    let mut all = Resistance {
        physical: base.physical,
        energy: base.energy,
        radiation: base.radiation,
    };
    let mut poison = base.poison;

    if nerd_rage_active(f) {
        let r = f.perk_rank(perk::NERD_RAGE) as i32;
        all.physical += r;
        all.energy += r;
    }
    let shield = f.perk_rank(perk::JUNK_SHIELD) as i32;
    if shield > 0 {
        let per_five = (f.junk / 5) as i32;
        let bonus = per_five.min(shield);
        all.physical += bonus;
        all.energy += bonus;
    }
    if full_armor_set(worn, f) {
        let ironclad = f.perk_rank(perk::IRONCLAD) as i32;
        all.physical += ironclad;
        all.energy += ironclad;
        poison += match f.perk_rank(perk::FUNKY_DUDS) {
            0 => 0,
            1 => 5,
            2 => 8,
            _ => 10,
        };
    }
    for r in limbs.values_mut() {
        r.physical += all.physical;
        r.energy += all.energy;
        r.radiation += all.radiation;
    }

    // In Shining Armor: on the limbs the piece covers
    let shining = f.perk_rank(perk::IN_SHINING_ARMOR);
    if shining >= 1 {
        let covered: BTreeSet<Limb> = worn
            .iter()
            .filter(|p| is_metal(p))
            .flat_map(|p| p.covers.iter().copied())
            .collect();
        for limb in covered {
            if let Some(r) = limbs.get_mut(&limb) {
                r.energy += 2;
            }
        }
    }
    if shining >= 2 {
        let covered: BTreeSet<Limb> = worn
            .iter()
            .filter(|p| is_reflective_eyewear(p))
            .flat_map(|p| {
                if p.covers.is_empty() {
                    vec![Limb::Head]
                } else {
                    p.covers.clone()
                }
            })
            .collect();
        for limb in covered {
            if let Some(r) = limbs.get_mut(&limb) {
                r.energy += 1;
            }
        }
    }
    Defenses { limbs, poison }
}

// ---------------------------------------------------------------- weapons

/// What the weapon rules need to know about a weapon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponInfo {
    pub name: String,
    /// `skills.id`
    pub skill_id: i64,
    pub rate: i64,
    pub two_handed: bool,
    pub blast: bool,
    /// Has the Accurate quality.
    pub accurate: bool,
}

const BIG_GUNS: i64 = 3;
const ENERGY_WEAPONS: i64 = 4;
const SMALL_GUNS: i64 = 12;
const ATHLETICS: i64 = 1;
const MELEE: i64 = 8;
const UNARMED: i64 = 17;

impl WeaponInfo {
    fn lower(&self) -> String {
        self.name.to_lowercase()
    }

    fn is_gun(&self) -> bool {
        matches!(self.skill_id, BIG_GUNS | ENERGY_WEAPONS | SMALL_GUNS)
    }

    fn is_bow(&self) -> bool {
        let n = self.lower();
        n.contains("bow") && (self.skill_id == ATHLETICS || n.contains("crossbow") || n == "bow")
    }

    fn is_shotgun(&self) -> bool {
        self.lower().contains("shotgun")
    }

    fn is_gun_bash(&self) -> bool {
        self.lower().starts_with("gun bash")
    }

    /// Flame weapons, judged by name.
    fn is_fire(&self) -> bool {
        let n = self.lower();
        ["flamer", "incinerator", "molotov", "napalm", "flame"].iter().any(|w| n.contains(w))
    }

    fn is_bladed(&self) -> bool {
        if self.skill_id != MELEE {
            return false;
        }
        let n = self.lower();
        ["sword", "knife", "machete", "ripper", "blade", "axe", "switchblade", "bayonet", "shishkebab", "cleaver", "saw"]
            .iter()
            .any(|w| n.contains(w))
    }

    fn is_pipe(&self) -> bool {
        self.skill_id == SMALL_GUNS && self.lower().starts_with("pipe ")
    }
}

/// What the perks change on one weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WeaponBonus {
    /// Extra combat dice of damage.
    pub extra_cd: i32,
    /// Gains Vicious.
    pub vicious: bool,
    /// Extra Piercing X.
    pub piercing: i32,
    /// Extra shots of rate.
    pub rate: i32,
    /// Loses Unreliable.
    pub remove_unreliable: bool,
}

/// Perk bonuses for a weapon. Iron Fist's extra unarmed die is part of the
/// melee modifier in `derived`, so it is not counted again here.
///
/// Readings of the rules text: Gunslinger and Rifleman apply to guns only
/// (melee weapons have no rate to compare); Rifleman's piercing at rank 2 is
/// in addition to the die from rank 1.
pub fn weapon_bonus(f: &CharacterFacts, w: &WeaponInfo) -> WeaponBonus {
    let rank = |id: i64| f.perk_rank(id) as i32;
    let mut b = WeaponBonus::default();

    // combat dice
    if rank(perk::COMMANDO) > 0 && w.rate >= 3 {
        b.extra_cd += rank(perk::COMMANDO);
    }
    if rank(perk::GUNSLINGER) > 0 && w.is_gun() && !w.two_handed && w.rate <= 2 {
        b.extra_cd += rank(perk::GUNSLINGER);
    }
    if rank(perk::LASER_COMMANDER) > 0 && w.skill_id == ENERGY_WEAPONS {
        b.extra_cd += rank(perk::LASER_COMMANDER);
    }
    if rank(perk::PYROMANIAC) > 0 && w.is_fire() {
        b.extra_cd += rank(perk::PYROMANIAC);
    }
    if rank(perk::RIFLEMAN) > 0 && w.is_gun() && w.two_handed && w.rate <= 2 {
        b.extra_cd += rank(perk::RIFLEMAN);
        if rank(perk::RIFLEMAN) >= 2 {
            b.piercing += 1;
        }
    }
    if rank(perk::SIZE_MATTERS) > 0 && w.skill_id == BIG_GUNS {
        b.extra_cd += rank(perk::SIZE_MATTERS);
    }
    if rank(perk::ARCHER) > 0 && w.is_bow() {
        b.extra_cd += rank(perk::ARCHER);
    }
    // learned from magazines
    if rank(perk::STARLET_SNIPER) > 0 && w.accurate {
        b.extra_cd += 1;
    }
    if rank(perk::DEADLY_LASERS) > 0 && w.skill_id == ENERGY_WEAPONS {
        b.extra_cd += 1;
    }
    if rank(perk::NUKE_THE_MAN) > 0 {
        b.extra_cd += 1;
    }
    if nerd_rage_active(f) {
        b.extra_cd += rank(perk::NERD_RAGE);
    }

    // vicious
    if rank(perk::BASHER) > 0 && w.is_gun_bash() {
        b.vicious = true;
    }
    if rank(perk::BIG_LEAGUES) > 0 && w.skill_id == MELEE && w.two_handed {
        b.vicious = true;
    }
    if rank(perk::DEMOLITION_EXPERT) > 0 && w.blast {
        b.vicious = true;
    }
    if rank(perk::IRON_FIST) >= 2 && w.skill_id == UNARMED {
        b.vicious = true;
    }

    // piercing
    if rank(perk::PIERCING_STRIKE) > 0 && (w.skill_id == UNARMED || w.is_bladed()) {
        b.piercing += 1;
    }
    if rank(perk::SHOTGUN_SURGEON) > 0 && w.is_shotgun() {
        b.piercing += 1;
    }
    if rank(perk::INCISOR) > 0 && w.skill_id == MELEE {
        b.piercing += rank(perk::INCISOR);
    }
    if rank(perk::BOW_BEFORE_ME) > 0 && w.is_bow() {
        b.piercing += 1;
    }

    // rate and reliability
    if rank(perk::LOCK_AND_LOAD) > 0 && w.skill_id == BIG_GUNS && w.rate >= 1 {
        b.rate += rank(perk::LOCK_AND_LOAD);
    }
    if rank(perk::LICENSED_PLUMBER) > 0 && w.is_pipe() {
        b.remove_unreliable = true;
    }
    b
}

/// Applies a bonus to a weapon's effects list ((name, value) pairs).
pub fn apply_to_effects(effects: &mut Vec<(String, Option<i64>)>, bonus: &WeaponBonus) {
    if bonus.vicious && !effects.iter().any(|(n, _)| n.eq_ignore_ascii_case("vicious")) {
        effects.push(("Vicious".to_string(), None));
    }
    if bonus.piercing > 0 {
        match effects.iter_mut().find(|(n, _)| n.to_lowercase().starts_with("piercing")) {
            Some((_, value)) => *value = Some(value.unwrap_or(0) + bonus.piercing as i64),
            None => effects.push(("Piercing X".to_string(), Some(bonus.piercing as i64))),
        }
    }
}

/// Applies a bonus to a weapon's qualities list.
pub fn apply_to_qualities(qualities: &mut Vec<(String, Option<i64>)>, bonus: &WeaponBonus) {
    if bonus.remove_unreliable {
        qualities.retain(|(n, _)| !n.eq_ignore_ascii_case("unreliable"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attribute::Special;
    use std::collections::HashMap;

    fn facts(ranks: &[(i64, u32)]) -> CharacterFacts {
        CharacterFacts {
            level: 5,
            special: Special::new([5, 5, 6, 5, 5, 5, 5]), // endurance 6, luck 5, level 5: max hp 15
            perk_ranks: ranks.iter().copied().collect::<HashMap<_, _>>(),
            ..CharacterFacts::default()
        }
    }

    fn piece(id: i64, name: &str, kind: ApparelKind, covers: &[Limb]) -> ApparelPiece {
        ApparelPiece {
            id,
            name: name.to_string(),
            kind,
            dog: false,
            physical: 1,
            energy: 1,
            radiation: 0,
            covers: covers.to_vec(),
        }
    }

    fn gun(name: &str, skill_id: i64, rate: i64, two_handed: bool) -> WeaponInfo {
        WeaponInfo { name: name.to_string(), skill_id, rate, two_handed, blast: false, accurate: false }
    }

    #[test]
    fn learned_magazines_count() {
        let (none, all) = (facts(&[]), facts(&[
            (perk::MAD_RUSSIANS_REVENGE, 1), (perk::GIANT_INSECTS_INVADE, 1), (perk::SCIENCE_GONE_MAD, 1), (perk::ADVICE_FROM_MARRIED_MEN, 1),
            (perk::LIFE_LONG_BEST_FRIENDS, 1), (perk::NUKE_THE_MAN, 1), (perk::DEADLY_LASERS, 1), (perk::STARLET_SNIPER, 1),
        ]));
        let (a, b) = (crate::derived::derive(&none), crate::derived::derive(&all));
        let (x, y) = (a.damage_resistance, b.damage_resistance);
        assert_eq!((y.poison - x.poison, y.radiation - x.radiation, y.energy - x.energy, y.physical - x.physical), (2, 2, 2, 1));
        assert_eq!(b.max_health - a.max_health, 1);
        let rifle = gun("Hunting Rifle", SMALL_GUNS, 0, true);
        assert_eq!(weapon_bonus(&all, &rifle).extra_cd, 1);
        assert_eq!(weapon_bonus(&all, &WeaponInfo { accurate: true, ..rifle }).extra_cd, 2);
        assert_eq!(weapon_bonus(&all, &gun("Laser Gun", ENERGY_WEAPONS, 2, true)).extra_cd, 2);
    }

    #[test]
    fn adrenaline_rush_needs_a_wound() {
        let mut f = facts(&[(perk::ADRENALINE_RUSH, 1)]);
        assert_eq!(effective_facts(&f).special[Attribute::Strength], 5); // unknown hp: full
        f.current_health = Some(15);
        assert_eq!(effective_facts(&f).special[Attribute::Strength], 5);
        f.current_health = Some(14);
        assert_eq!(effective_facts(&f).special[Attribute::Strength], 10);
        assert!(!adrenaline_active(&facts(&[])));
    }

    #[test]
    fn nerd_rage_is_under_a_quarter() {
        let mut f = facts(&[(perk::NERD_RAGE, 2)]);
        f.current_health = Some(3); // 3 * 4 = 12 < 15
        assert!(nerd_rage_active(&f));
        f.current_health = Some(4); // 16 is not under 15
        assert!(!nerd_rage_active(&f));
        // +rank dice on every weapon, +rank on physical and energy everywhere
        f.current_health = Some(2);
        let w = gun("10mm Pistol", SMALL_GUNS, 2, false);
        assert_eq!(weapon_bonus(&f, &w).extra_cd, 2);
        let d = defenses(&f, &[piece(1, "Vest", ApparelKind::Armor, &[Limb::Torso])]);
        assert_eq!(d.limbs[&Limb::Torso].physical, 1 + 2);
        assert_eq!(d.limbs[&Limb::Head].energy, 2);
    }

    #[test]
    fn junk_shield_counts_fives_up_to_its_rank() {
        let mut f = facts(&[(perk::JUNK_SHIELD, 2)]);
        f.junk = 12;
        assert_eq!(defenses(&f, &[]).limbs[&Limb::Torso].physical, 2);
        f.junk = 7;
        assert_eq!(defenses(&f, &[]).limbs[&Limb::Torso].energy, 1);
        f.junk = 4;
        assert_eq!(defenses(&f, &[]).limbs[&Limb::Torso].physical, 0);
    }

    #[test]
    fn pack_rat_halves_junk_weight() {
        let mut f = facts(&[]);
        f.junk = 7;
        assert_eq!(junk_weight(&f), 14);
        f.perk_ranks.insert(perk::PACK_RAT, 1);
        assert_eq!(junk_weight(&f), 7);
    }

    #[test]
    fn a_full_set_of_armor_needs_every_limb() {
        let f = facts(&[(perk::IRONCLAD, 2), (perk::FUNKY_DUDS, 2)]);
        let all = [Limb::Head, Limb::LeftArm, Limb::RightArm, Limb::Torso, Limb::LeftLeg, Limb::RightLeg];
        let partial = [piece(1, "Armor", ApparelKind::Armor, &all[1..])];
        assert!(!full_armor_set(&partial, &f));
        assert_eq!(defenses(&f, &partial).poison, 0);
        let full = [piece(1, "Armor", ApparelKind::Armor, &all[1..]), piece(2, "Helmet", ApparelKind::Headgear, &[Limb::Head])];
        assert!(full_armor_set(&full, &f));
        let d = defenses(&f, &full);
        assert_eq!(d.poison, 8);
        assert_eq!(d.limbs[&Limb::Torso].physical, 1 + 2);
        // clothing does not count
        let cloth = [piece(3, "Jumpsuit", ApparelKind::Clothing, &all)];
        assert!(!full_armor_set(&cloth, &f));
    }

    #[test]
    fn in_shining_armor_follows_the_piece() {
        let f1 = facts(&[(perk::IN_SHINING_ARMOR, 1)]);
        let worn = [piece(1, "Metal Torso", ApparelKind::Armor, &[Limb::Torso])];
        let d = defenses(&f1, &worn);
        assert_eq!(d.limbs[&Limb::Torso].energy, 1 + 2);
        assert_eq!(d.limbs[&Limb::Head].energy, 0);
        let f2 = facts(&[(perk::IN_SHINING_ARMOR, 2)]);
        let worn = [piece(2, "Sunglasses", ApparelKind::Headgear, &[Limb::Head])];
        assert_eq!(defenses(&f2, &worn).limbs[&Limb::Head].energy, 1 + 1);
        assert_eq!(defenses(&f1, &worn).limbs[&Limb::Head].energy, 1);
    }

    #[test]
    fn weapon_dice_follow_the_weapon() {
        let f = facts(&[
            (perk::COMMANDO, 2),
            (perk::GUNSLINGER, 1),
            (perk::LASER_COMMANDER, 1),
            (perk::RIFLEMAN, 2),
            (perk::SIZE_MATTERS, 3),
        ]);
        // an automatic pistol: commando and gunslinger do not both fit (rate 3 is over 2)
        assert_eq!(weapon_bonus(&f, &gun("SMG", SMALL_GUNS, 3, false)).extra_cd, 2);
        assert_eq!(weapon_bonus(&f, &gun("10mm Pistol", SMALL_GUNS, 2, false)).extra_cd, 1);
        // a two-handed rifle at rate 1: rifleman die and piercing
        let rifle = weapon_bonus(&f, &gun("Hunting Rifle", SMALL_GUNS, 1, true));
        assert_eq!((rifle.extra_cd, rifle.piercing), (2, 1));
        // energy pistol: gunslinger and laser commander
        assert_eq!(weapon_bonus(&f, &gun("Laser Gun", ENERGY_WEAPONS, 2, false)).extra_cd, 2);
        // big gun
        assert_eq!(weapon_bonus(&f, &gun("Minigun", BIG_GUNS, 3, true)).extra_cd, 2 + 3);
        // melee weapons are never affected by the gun perks
        assert_eq!(weapon_bonus(&f, &gun("Sword", MELEE, 0, false)), WeaponBonus::default());
    }

    #[test]
    fn vicious_piercing_rate_and_reliability() {
        let f = facts(&[
            (perk::BASHER, 1),
            (perk::BIG_LEAGUES, 1),
            (perk::IRON_FIST, 2),
            (perk::PIERCING_STRIKE, 1),
            (perk::SHOTGUN_SURGEON, 1),
            (perk::INCISOR, 2),
            (perk::BOW_BEFORE_ME, 1),
            (perk::LOCK_AND_LOAD, 2),
            (perk::LICENSED_PLUMBER, 1),
        ]);
        assert!(weapon_bonus(&f, &gun("Gun Bash", MELEE, 0, false)).vicious);
        let sledge = weapon_bonus(&f, &gun("Sledgehammer", MELEE, 0, true));
        assert!(sledge.vicious);
        assert_eq!(sledge.piercing, 2); // incisor only: not bladed
        let sword = weapon_bonus(&f, &gun("Combat Knife", MELEE, 0, false));
        assert_eq!(sword.piercing, 1 + 2); // piercing strike + incisor
        assert!(weapon_bonus(&f, &gun("Unarmed Strike", UNARMED, 0, false)).vicious);
        assert_eq!(weapon_bonus(&f, &gun("Pump-Action Shotgun", SMALL_GUNS, 1, true)).piercing, 1);
        assert_eq!(weapon_bonus(&f, &gun("Crossbow", ATHLETICS, 0, true)).piercing, 1);
        assert_eq!(weapon_bonus(&f, &gun("Minigun", BIG_GUNS, 3, true)).rate, 2);
        assert_eq!(weapon_bonus(&f, &gun("Minigun", BIG_GUNS, 0, true)).rate, 0);
        assert!(weapon_bonus(&f, &gun("Pipe Gun", SMALL_GUNS, 1, false)).remove_unreliable);
        assert!(!weapon_bonus(&f, &gun("Lead Pipe", MELEE, 0, false)).remove_unreliable);
    }

    #[test]
    fn bonuses_change_the_effect_lists() {
        let bonus = WeaponBonus { vicious: true, piercing: 2, remove_unreliable: true, ..WeaponBonus::default() };
        let mut effects = vec![("Piercing X".to_string(), Some(1)), ("Burst".to_string(), None)];
        apply_to_effects(&mut effects, &bonus);
        assert_eq!(effects[0], ("Piercing X".to_string(), Some(3)));
        assert!(effects.iter().any(|(n, _)| n == "Vicious"));
        apply_to_effects(&mut effects, &bonus); // vicious is not added twice
        assert_eq!(effects.iter().filter(|(n, _)| n == "Vicious").count(), 1);
        let mut none: Vec<(String, Option<i64>)> = Vec::new();
        apply_to_effects(&mut none, &WeaponBonus { piercing: 1, ..WeaponBonus::default() });
        assert_eq!(none, vec![("Piercing X".to_string(), Some(1))]);
        let mut quals = vec![("Unreliable".to_string(), None), ("Reliable".to_string(), None)];
        apply_to_qualities(&mut quals, &bonus);
        assert_eq!(quals, vec![("Reliable".to_string(), None)]);
    }
}
