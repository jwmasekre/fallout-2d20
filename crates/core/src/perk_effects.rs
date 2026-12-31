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

/// What the armor on them weighs with Sturdy Frame: a quarter less for each
/// rank, rounded up. Not for power armor.
pub fn worn_armor_weight(f: &CharacterFacts, pounds: i64) -> i64 {
    let left = 4 - i64::from(f.perk_rank(perk::STURDY_FRAME).min(3));
    if pounds <= 0 { pounds } else { (pounds * left + 3) / 4 }
}

/// How many quarters of their maximum HP they have as radiation, 3 at most
/// (Radicool, Overly Generous).
fn quarters_of_rads(f: &CharacterFacts) -> i32 {
    (1..=3).rev().find(|q| f.rads > 0 && f.rads * 4 >= max_health(f) * q).unwrap_or(0)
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
    let mut f = f.clone();
    f.power_armor |= worn.iter().any(|p| p.kind == ApparelKind::PowerArmor);
    let f = &f;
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
    if shield > 0 && !f.power_armor {
        let per_five = (f.junk / 5) as i32;
        let bonus = per_five.min(shield);
        all.physical += bonus;
        all.energy += bonus;
    }
    // any armor will do, but not power armor
    if !f.power_armor && worn.iter().any(|p| matches!(p.kind, ApparelKind::Armor | ApparelKind::RobotArmor)) {
        let ironclad = f.perk_rank(perk::IRONCLAD) as i32;
        all.physical += ironclad;
        all.energy += ironclad;
    }
    if f.full_set {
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
    /// Gains Radioactive.
    pub radioactive: bool,
}

/// One perk's part in that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponPerk {
    pub name: &'static str,
    pub rank: i32,
    pub bonus: WeaponBonus,
}

/// Perk bonuses for a weapon, added up.
pub fn weapon_bonus(f: &CharacterFacts, w: &WeaponInfo) -> WeaponBonus {
    weapon_perks(f, w).iter().fold(WeaponBonus::default(), |sum, p| WeaponBonus {
        extra_cd: sum.extra_cd + p.bonus.extra_cd,
        vicious: sum.vicious || p.bonus.vicious,
        piercing: sum.piercing + p.bonus.piercing,
        rate: sum.rate + p.bonus.rate,
        remove_unreliable: sum.remove_unreliable || p.bonus.remove_unreliable,
        radioactive: sum.radioactive || p.bonus.radioactive,
    })
}

/// The perks that change a weapon, and what each of them does. Iron Fist's
/// extra unarmed die is part of the melee modifier in `derived`, so it is not
/// counted again here.
///
/// Readings of the rules text: Gunslinger and Rifleman apply to guns only
/// (melee weapons have no rate to compare); Rifleman's piercing at rank 2 is
/// in addition to the die from rank 1.
pub fn weapon_perks(f: &CharacterFacts, w: &WeaponInfo) -> Vec<WeaponPerk> {
    let rank = |id: i64| f.perk_rank(id) as i32;
    let none = WeaponBonus::default();
    let dice = |extra_cd: i32| WeaponBonus { extra_cd, ..none };
    let piercing = |piercing: i32| WeaponBonus { piercing, ..none };
    let vicious = WeaponBonus { vicious: true, ..none };
    let mut out = Vec::new();
    // (perk, its name, whether it's about this weapon, what it does)
    let mut perk = |id: i64, name: &'static str, applies: bool, bonus: WeaponBonus| {
        if applies && rank(id) > 0 && bonus != none {
            out.push(WeaponPerk { name, rank: rank(id), bonus });
        }
    };

    // combat dice
    perk(perk::COMMANDO, "Commando", w.rate >= 3, dice(rank(perk::COMMANDO)));
    perk(perk::GUNSLINGER, "Gunslinger", w.is_gun() && !w.two_handed && w.rate <= 2, dice(rank(perk::GUNSLINGER)));
    perk(perk::LASER_COMMANDER, "Laser Commander", w.skill_id == ENERGY_WEAPONS, dice(rank(perk::LASER_COMMANDER)));
    perk(perk::PYROMANIAC, "Pyromaniac", w.is_fire(), dice(rank(perk::PYROMANIAC)));
    perk(
        perk::RIFLEMAN,
        "Rifleman",
        // (the book leaves out heavy weapons)
        w.is_gun() && w.skill_id != BIG_GUNS && w.two_handed && w.rate <= 2,
        WeaponBonus { extra_cd: rank(perk::RIFLEMAN), piercing: i32::from(rank(perk::RIFLEMAN) >= 2), ..none },
    );
    perk(perk::SIZE_MATTERS, "Size Matters", w.skill_id == BIG_GUNS, dice(rank(perk::SIZE_MATTERS)));
    perk(perk::ARCHER, "Archer", w.is_bow(), dice(rank(perk::ARCHER)));
    // Wanderer's Guide Book (8.26.0)
    perk(perk::GLADIATOR, "Gladiator", w.skill_id == MELEE && !w.two_handed, dice(rank(perk::GLADIATOR)));
    let melee = matches!(w.skill_id, MELEE | UNARMED);
    let quarters = quarters_of_rads(f);
    perk(perk::RADICOOL, "Radicool", melee, dice(quarters));
    perk(perk::OVERLY_GENEROUS, "Overly Generous", melee && quarters > 0, WeaponBonus { radioactive: true, ..none });
    perk(perk::STABILIZED, "Stabilized (power armor)", w.skill_id == BIG_GUNS && f.power_armor, piercing(1));
    // learned from magazines
    perk(perk::STARLET_SNIPER, "Starlet Sniper", w.accurate, dice(1));
    perk(perk::DEADLY_LASERS, "Deadly Lasers", w.skill_id == ENERGY_WEAPONS, dice(1));
    perk(perk::NUKE_THE_MAN, "Nuke the Man", true, dice(1));
    perk(perk::NERD_RAGE, "Nerd Rage!", nerd_rage_active(f), dice(rank(perk::NERD_RAGE)));

    // vicious
    perk(perk::BASHER, "Basher", w.is_gun_bash(), vicious);
    perk(perk::BIG_LEAGUES, "Big Leagues", w.skill_id == MELEE && w.two_handed, vicious);
    perk(perk::DEMOLITION_EXPERT, "Demolition Expert", w.blast, vicious);
    perk(perk::IRON_FIST, "Iron Fist", rank(perk::IRON_FIST) >= 2 && w.skill_id == UNARMED, vicious);

    // piercing
    perk(perk::PIERCING_STRIKE, "Piercing Strike", w.skill_id == UNARMED || w.is_bladed(), piercing(1));
    perk(perk::SHOTGUN_SURGEON, "Shotgun Surgeon", w.is_shotgun(), piercing(1));
    perk(perk::INCISOR, "Incisor", w.skill_id == MELEE, piercing(rank(perk::INCISOR)));
    perk(perk::BOW_BEFORE_ME, "Bow Before Me", w.is_bow(), piercing(1));

    // rate and reliability
    perk(perk::LOCK_AND_LOAD, "Lock and Load", w.skill_id == BIG_GUNS && w.rate >= 1, WeaponBonus { rate: rank(perk::LOCK_AND_LOAD), ..none });
    perk(perk::LICENSED_PLUMBER, "Licensed Plumber", w.is_pipe(), WeaponBonus { remove_unreliable: true, ..none });
    out
}

/// Applies a bonus to a weapon's effects list ((name, value) pairs).
pub fn apply_to_effects(effects: &mut Vec<(String, Option<i64>)>, bonus: &WeaponBonus) {
    if bonus.vicious && !effects.iter().any(|(n, _)| n.eq_ignore_ascii_case("vicious")) {
        effects.push(("Vicious".to_string(), None));
    }
    if bonus.radioactive && !effects.iter().any(|(n, _)| n.eq_ignore_ascii_case("radioactive")) {
        effects.push(("Radioactive".to_string(), None));
    }
    if bonus.piercing > 0 {
        match effects.iter_mut().find(|(n, _)| n.to_lowercase().starts_with("piercing")) {
            Some((_, value)) => *value = Some(value.unwrap_or(0) + bonus.piercing as i64),
            None => effects.push(("Piercing X".to_string(), Some(bonus.piercing as i64))),
        }
    }
}

/// What perks add only against some enemies or at some moments, which the
/// numbers on the sheet can't have in them: (perk, what).
pub fn situational(f: &CharacterFacts) -> Vec<(&'static str, String)> {
    let end = f.special[Attribute::Endurance];
    let mut out = Vec::new();
    let mut say = |id: i64, name: &'static str, text: &dyn Fn(i32) -> String| {
        let rank = f.perk_rank(id) as i32;
        if rank > 0 {
            out.push((name, text(rank)));
        }
    };
    // when they're hit
    say(perk::ADAMANTIUM_SKELETON, "Adamantium Skeleton", &|r| format!("critical hits on them take {} damage", 5 + r));
    say(perk::BLOCKER, "Blocker", &|r| format!("+{r} physical or energy DR against melee attacks"));
    say(perk::BULLET_SHIELD, "Bullet Shield", &|r| format!("+{} DR while wielding a big gun", r + 1));
    say(perk::FIREPROOF, "Fireproof", &|r| format!("+{r} energy DR against fire and Blast weapons"));
    if f.full_set {
        say(perk::SIZZLING_STYLE, "Sizzling Style", &|_| "+5 energy DR against fire".into());
    }
    say(perk::GOAT_LEGS, "Goat Legs", &|r| format!("+{} DR against falls", r * 2));
    say(perk::ATTACK_OF_THE_METAL_MEN, "Attack of the Metal Men!", &|_| "+2 physical and energy DR against robots".into());
    say(perk::I_MARRIED_A_ROBOT, "I Married a Robot", &|_| "+2 to every DR against robots".into());
    say(perk::MOVING_TARGET, "Moving Target", &|_| "+1 defense after sprinting".into());
    say(perk::NOCTURNAL_FORTITUDE, "Nocturnal Fortitude", &|_| format!("+{end} maximum HP at night"));
    // when they hit
    say(perk::BLACK_WIDOW_LADY_KILLER, "Black Widow / Lady Killer", &|_| "+1 CD against the chosen gender".into());
    say(perk::GLOW_SIGHT, "Glow Sight", &|r| format!("+{r} CD against glowing enemies"));
    say(perk::ATTACK_OF_THE_FISHMEN, "Attack of the Fishmen!", &|_| "+1 CD against mirelurks".into());
    say(perk::RISE_OF_THE_MUTANTS, "Rise of the Mutants!", &|_| "+1 CD against super mutants".into());
    say(perk::CURSE_OF_THE_BURNED, "Curse of the Burned!", &|_| "+1 CD against ghouls".into());
    say(perk::SURROUNDED_BY_THE_DEAD, "Surrounded by the Dead!", &|_| "+1 CD when spending ammunition for more damage".into());
    say(perk::REVENANT, "Revenant", &|_| "+2 CD for the scene once revived".into());
    say(perk::BLITZ, "Blitz", &|r| if r > 1 { "+1 CD on a melee attack after closing in".into() } else { "re-roll 1d20 on a melee attack after closing in".into() });
    if !f.power_armor {
        say(perk::NINJA, "Ninja", &|_| "+2 CD on melee and unarmed sneak attacks".into());
        say(perk::MISTER_SANDMAN, "Mister Sandman", &|_| "+2 CD on sneak attacks with a silenced gun".into());
    }
    say(perk::COVERT_OPERATOR, "Covert Operator", &|_| "+2 CD on sneak attacks with small guns and energy weapons".into());
    say(perk::FOLLOW_THROUGH, "Follow-Through", &|r| format!("+{r} CD against the target of a ranged sneak attack that hit"));
    say(perk::HUNTER, "Hunter", &|_| "Vicious against mutated mammals, lizards and insects".into());
    say(perk::ENTOMOLOGIST, "Entomologist", &|_| "+1 Piercing against insects".into());
    say(perk::AWARENESS, "Awareness", &|_| "+1 Piercing after aiming at close range".into());
    say(perk::CRACK_SHOT, "Crack Shot", &|r| format!("one-handed guns: +1 range{} after aiming", if r > 1 { " and Accurate" } else { "" }));
    say(perk::NUCLEAR_PHYSICIST, "Nuclear Physicist", &|_| "+1 radiation damage for each Effect with radiation weapons".into());
    out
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
    fn gladiators_hit_harder_with_one_hand() {
        let f = facts(&[(perk::GLADIATOR, 2), (perk::NUKE_THE_MAN, 1)]);
        let machete = gun("Machete", MELEE, 0, false);
        assert_eq!(weapon_bonus(&f, &machete).extra_cd, 3);
        let named: Vec<_> = weapon_perks(&f, &machete).iter().map(|p| (p.name, p.rank, p.bonus.extra_cd)).collect();
        assert_eq!(named, [("Gladiator", 2, 2), ("Nuke the Man", 1, 1)]);
        // not with both hands, a fist or a gun
        for w in [gun("Super Sledge", MELEE, 0, true), gun("Boxing Glove", UNARMED, 0, false), gun("10mm Pistol", SMALL_GUNS, 2, false)] {
            assert_eq!(weapon_bonus(&f, &w).extra_cd, 1, "{}", w.name);
        }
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
    fn armor_perks_go_by_what_is_worn() {
        let mut f = facts(&[(perk::IRONCLAD, 2), (perk::FUNKY_DUDS, 2)]);
        let vest = [piece(1, "Leather Torso", ApparelKind::Armor, &[Limb::Torso])];
        let d = defenses(&f, &vest);
        // Ironclad counts everywhere, whatever armor it is; not for clothes or power armor
        assert_eq!((d.limbs[&Limb::Torso].physical, d.limbs[&Limb::Head].physical, d.poison), (1 + 2, 2, 0));
        for kind in [ApparelKind::Clothing, ApparelKind::PowerArmor] {
            assert_eq!(defenses(&f, &[piece(3, "T-51 Torso", kind, &[Limb::Torso])]).limbs[&Limb::Head].physical, 0);
        }
        f.full_set = true;
        assert_eq!(defenses(&f, &vest).poison, 8);
    }

    #[test]
    fn some_perks_stop_in_power_armor() {
        let mut f = facts(&[(perk::JUNK_SHIELD, 1), (perk::EVASIVE, 1), (perk::BARBARIAN, 1), (perk::TOUGHNESS, 1), (perk::WHAT_RADS, 1)]);
        f.special = Special::new([7, 5, 6, 5, 5, 7, 5]);
        f.junk = 5;
        let torso = |f: &CharacterFacts| defenses(f, &[]).limbs[&Limb::Torso];
        assert_eq!((torso(&f).physical, torso(&f).energy, torso(&f).radiation), (4, 2, 5));
        f.encumbered = true;
        assert_eq!((torso(&f).physical, torso(&f).energy), (3, 1));
        f.power_armor = true;
        assert_eq!((torso(&f).physical, torso(&f).energy, torso(&f).radiation), (1, 0, 5));
    }

    #[test]
    fn rads_make_melee_attacks_worse_to_take() {
        // 15 HP at most without radiation
        let mut f = facts(&[(perk::RADICOOL, 1), (perk::OVERLY_GENEROUS, 1)]);
        let sword = gun("Sword", MELEE, 0, false);
        for (rads, dice) in [(0, 0), (2, 0), (3, 1), (5, 2), (7, 3), (15, 3)] {
            f.rads = rads;
            let b = weapon_bonus(&f, &sword);
            assert_eq!((b.extra_cd, b.radioactive), (dice, dice > 0), "{rads} rads of {}", max_health(&f));
        }
        assert_eq!(weapon_bonus(&f, &gun("10mm Pistol", SMALL_GUNS, 2, false)), WeaponBonus::default());
        let mut effects = Vec::new();
        apply_to_effects(&mut effects, &weapon_bonus(&f, &sword));
        assert_eq!(effects, [("Radioactive".to_string(), None)]);
    }

    #[test]
    fn stabilized_needs_power_armor() {
        let mut f = facts(&[(perk::STABILIZED, 1)]);
        let big = gun("Minigun", BIG_GUNS, 5, true);
        assert_eq!(weapon_bonus(&f, &big).piercing, 0);
        f.power_armor = true;
        assert_eq!(weapon_bonus(&f, &big).piercing, 1);
        assert_eq!(weapon_bonus(&f, &gun("Hunting Rifle", SMALL_GUNS, 0, true)).piercing, 0);
    }

    #[test]
    fn sturdy_frames_and_full_stomachs() {
        let mut f = facts(&[(perk::STURDY_FRAME, 1), (perk::REJUVENATED, 1)]);
        assert_eq!((worn_armor_weight(&f, 10), worn_armor_weight(&f, -10)), (8, -10));
        f.perk_ranks.insert(perk::STURDY_FRAME, 3);
        assert_eq!(worn_armor_weight(&f, 20), 5);
        let before = max_health(&f);
        f.conditions.full = true;
        assert_eq!(max_health(&f), before + 2);
    }

    #[test]
    fn what_only_counts_sometimes_is_said() {
        let f = facts(&[(perk::BLOCKER, 2), (perk::SIZZLING_STYLE, 1), (perk::TOUGHNESS, 1)]);
        assert_eq!(situational(&f), [("Blocker", "+2 physical or energy DR against melee attacks".to_string())]);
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
        // a heavy weapon is no rifle, however slow
        assert_eq!(weapon_bonus(&f, &gun("Missile Launcher", BIG_GUNS, 0, true)).extra_cd, 3);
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
