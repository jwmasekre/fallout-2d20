//! Derived statistics: carry weight, damage resistance, health, defense,
//! initiative, melee damage, xp and perk slots.

use crate::attribute::Attribute;
use crate::facts::CharacterFacts;
use crate::ids::{perk, traits};

/// Damage resistance value that means "immune".
pub const IMMUNE: i32 = 99;

/// The recurring staggered bonus: 0 below 7, +1 at 7-8, +2 at 9-10, +3 above.
pub fn staggered_bonus(base: i32) -> i32 {
    match base {
        i32::MIN..=6 => 0,
        7..=8 => 1,
        9..=10 => 2,
        _ => 3,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DamageResistance {
    pub physical: i32,
    pub energy: i32,
    pub radiation: i32,
    pub poison: i32,
}

/// Melee damage bonuses, in combat dice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MeleeDamage {
    /// Applies to all melee and unarmed attacks.
    pub base: i32,
    /// The part of `base` that a trait gives, not Strength.
    pub from_trait: i32,
    /// Extra for unarmed attacks only.
    pub unarmed_extra: i32,
    /// Extra for sneak attacks only.
    pub sneak_attack_extra: i32,
}

pub fn max_carry_weight(f: &CharacterFacts) -> i32 {
    let strength = f.special[Attribute::Strength];
    let strong_back = 25 * f.perk_rank(perk::STRONG_BACK) as i32;
    let base = if [
        traits::MISTER_HANDY_ROBOT,
        traits::ROBOBRAIN_ROBOT,
        traits::MK_I_SECURITRON,
        traits::DESIGNED_FOR_THE_FRONTLINE,
    ]
    .iter()
    .any(|t| f.has_trait(*t))
    {
        150
    } else if f.has_trait(traits::PROTECT_OR_DESTROY) {
        225
    } else if f.has_trait(traits::SMALL_FRAME) {
        150 + 5 * strength
    } else {
        150 + 10 * strength
    };
    base + strong_back + f.conditions.carry_weight
}

pub fn base_damage_resistance(f: &CharacterFacts) -> DamageResistance {
    let mut dr = DamageResistance::default();
    let kind = f.kind();
    let agility_bonus = staggered_bonus(f.special[Attribute::Agility]);

    if kind.is_rad_immune() {
        dr.radiation = IMMUNE;
    }
    if kind.is_poison_immune() {
        dr.poison = IMMUNE;
    }
    if f.perk_rank(perk::SNAKEATER) > 0 {
        dr.poison += 2;
    }
    if f.has_trait(traits::RAD_SPONGE) {
        dr.radiation += 1;
    }
    dr.radiation += f.perk_rank(perk::RAD_RESISTANCE) as i32;
    // the book: not in power armor, and Evasive not while encumbered either
    if f.perk_rank(perk::BARBARIAN) > 0 && !f.power_armor {
        dr.physical += staggered_bonus(f.special[Attribute::Strength]);
    }
    dr.physical += f.perk_rank(perk::TOUGHNESS) as i32;
    if f.perk_rank(perk::EVASIVE) > 0 && !f.power_armor && !f.encumbered {
        dr.physical += agility_bonus;
        dr.energy += agility_bonus;
    }
    dr.energy += f.perk_rank(perk::REFRACTOR) as i32;
    if f.perk_rank(perk::WHAT_RADS) > 0 {
        dr.radiation += 5;
    }
    // learned from magazines
    for (id, by, what) in [
        (perk::MAD_RUSSIANS_REVENGE, 2, &mut dr.poison),
        (perk::GIANT_INSECTS_INVADE, 2, &mut dr.radiation),
        (perk::SCIENCE_GONE_MAD, 2, &mut dr.energy),
        (perk::ADVICE_FROM_MARRIED_MEN, 1, &mut dr.physical),
    ] {
        if f.perk_rank(id) > 0 {
            *what += by;
        }
    }
    dr
}

pub fn max_luck_points(f: &CharacterFacts) -> i32 {
    let luck = f.special[Attribute::Luck];
    if f.has_trait(traits::GIFTED) {
        (luck - 1).max(0)
    } else {
        luck
    }
}

pub fn defense(f: &CharacterFacts) -> i32 {
    if f.special[Attribute::Agility] >= 9 {
        2
    } else {
        1
    }
}

pub fn initiative(f: &CharacterFacts) -> i32 {
    f.special[Attribute::Perception] + f.special[Attribute::Agility]
}

/// END + LCK, +1 for each level after the first, + END per Life Giver rank,
/// + what conditions add (well rested, ...), before radiation.
pub fn full_health(f: &CharacterFacts) -> i32 {
    let endurance = f.special[Attribute::Endurance];
    let luck = f.special[Attribute::Luck];
    let levels = f.level.saturating_sub(1) as i32;
    let friends = i32::from(f.perk_rank(perk::LIFE_LONG_BEST_FRIENDS) > 0);
    // Rejuvenated: while their hunger is "full"
    let fed = if f.conditions.full && f.perk_rank(perk::REJUVENATED) > 0 { 2 } else { 0 };
    fed + endurance + luck + levels + f.perk_rank(perk::LIFE_GIVER) as i32 * endurance + friends + f.conditions.max_health
}

/// The most HP they can have now: radiation takes 1 off for each point
/// (core rulebook p. 31).
pub fn max_health(f: &CharacterFacts) -> i32 {
    (full_health(f) - f.rads.max(0)).max(0)
}

/// Current HP once they have this much radiation: never over what's left of
/// the maximum.
pub fn health_with_rads(full: i64, rads: i64, health: i64) -> i64 {
    if rads > 0 {
        health.min((full - rads).max(0))
    } else {
        health
    }
}

pub fn melee_damage(f: &CharacterFacts) -> MeleeDamage {
    let from_trait = i32::from(f.has_trait(traits::HEAVY_HANDED) || f.has_trait(traits::DESIGNED_FOR_THE_FRONTLINE));
    MeleeDamage {
        base: staggered_bonus(f.special[Attribute::Strength]) + from_trait,
        from_trait,
        unarmed_extra: if f.perk_rank(perk::IRON_FIST) > 0 { 1 } else { 0 },
        sneak_attack_extra: if f.perk_rank(perk::NINJA) > 0 && !f.power_armor { 2 } else { 0 },
    }
}

// ------------------------------------------------------------------ xp

/// Total xp needed to reach `level`: level * (level - 1) * 50.
pub fn xp_for_level(level: u32) -> u64 {
    let l = level as u64;
    l * l.saturating_sub(1) * 50
}

/// The highest level the given xp total pays for.
pub fn level_for_xp(xp: u64) -> u32 {
    let mut level = 1;
    while xp_for_level(level + 1) <= xp {
        level += 1;
    }
    level
}

/// xp still needed for the next level. Zero or negative means the
/// character can level up (the sheet shows the level-up button).
pub fn xp_to_next_level(level: u32, xp: u64) -> i64 {
    xp_for_level(level + 1) as i64 - xp as i64
}

/// Perks a character owes at this level: one per level, plus one for the
/// trait named "Perk".
pub fn perk_slots(level: u32, trait_ids: &[i64]) -> u32 {
    level + if trait_ids.contains(&traits::EXTRA_PERK) { 1 } else { 0 }
}

// ------------------------------------------------------------- summary

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DerivedStats {
    pub max_carry_weight: i32,
    pub damage_resistance: DamageResistance,
    pub max_luck_points: i32,
    pub defense: i32,
    pub initiative: i32,
    pub max_health: i32,
    pub melee_damage: MeleeDamage,
    pub perk_slots: u32,
}

pub fn derive(f: &CharacterFacts) -> DerivedStats {
    DerivedStats {
        max_carry_weight: max_carry_weight(f),
        damage_resistance: base_damage_resistance(f),
        max_luck_points: max_luck_points(f),
        defense: defense(f),
        initiative: initiative(f),
        max_health: max_health(f),
        melee_damage: melee_damage(f),
        perk_slots: perk_slots(f.level, &f.trait_ids),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attribute::Special;

    fn facts(special: [i32; 7]) -> CharacterFacts {
        CharacterFacts {
            level: 1,
            special: Special::new(special),
            ..CharacterFacts::default()
        }
    }

    #[test]
    fn staggered_bonus_steps() {
        assert_eq!(staggered_bonus(1), 0);
        assert_eq!(staggered_bonus(6), 0);
        assert_eq!(staggered_bonus(7), 1);
        assert_eq!(staggered_bonus(8), 1);
        assert_eq!(staggered_bonus(9), 2);
        assert_eq!(staggered_bonus(10), 2);
        assert_eq!(staggered_bonus(11), 3);
    }

    #[test]
    fn basic_derived_values() {
        // S P E C I A L = 6 5 7 4 5 9 6
        let f = facts([6, 5, 7, 4, 5, 9, 6]);
        let d = derive(&f);
        assert_eq!(d.max_carry_weight, 150 + 60);
        assert_eq!(d.max_health, 7 + 6);
        assert_eq!(d.initiative, 5 + 9);
        assert_eq!(d.defense, 2);
        assert_eq!(d.max_luck_points, 6);
        assert_eq!(d.melee_damage.base, 0);
        assert_eq!(d.perk_slots, 1);
        assert_eq!(d.damage_resistance, DamageResistance::default());
    }

    #[test]
    fn carry_weight_variants() {
        let mut f = facts([8, 5, 5, 5, 5, 5, 5]);
        f.trait_ids = vec![traits::SMALL_FRAME];
        assert_eq!(max_carry_weight(&f), 150 + 40);
        f.trait_ids = vec![traits::PROTECT_OR_DESTROY];
        assert_eq!(max_carry_weight(&f), 225);
        f.trait_ids = vec![traits::MK_I_SECURITRON];
        f.perk_ranks.insert(perk::STRONG_BACK, 2);
        assert_eq!(max_carry_weight(&f), 150 + 50);
    }

    #[test]
    fn gifted_costs_a_luck_point() {
        let mut f = facts([5, 5, 5, 5, 5, 5, 6]);
        f.trait_ids = vec![traits::GIFTED];
        assert_eq!(max_luck_points(&f), 5);
    }

    #[test]
    fn life_giver_adds_endurance_per_rank() {
        let mut f = facts([5, 5, 6, 5, 5, 5, 4]);
        f.perk_ranks.insert(perk::LIFE_GIVER, 2);
        assert_eq!(max_health(&f), 6 + 4 + 2 * 6);
    }

    #[test]
    fn melee_damage_bonuses() {
        let mut f = facts([9, 5, 5, 5, 5, 5, 5]);
        f.trait_ids = vec![traits::HEAVY_HANDED];
        f.perk_ranks.insert(perk::IRON_FIST, 2);
        f.perk_ranks.insert(perk::NINJA, 1);
        let m = melee_damage(&f);
        assert_eq!(m.base, 3);
        assert_eq!(m.unarmed_extra, 1);
        assert_eq!(m.sneak_attack_extra, 2);
    }

    #[test]
    fn damage_resistance_from_perks() {
        let mut f = facts([7, 5, 5, 5, 5, 9, 5]);
        f.perk_ranks.insert(perk::BARBARIAN, 1);
        f.perk_ranks.insert(perk::TOUGHNESS, 2);
        f.perk_ranks.insert(perk::EVASIVE, 1);
        f.perk_ranks.insert(perk::REFRACTOR, 1);
        f.perk_ranks.insert(perk::RAD_RESISTANCE, 2);
        f.perk_ranks.insert(perk::SNAKEATER, 1);
        let dr = base_damage_resistance(&f);
        assert_eq!(dr.physical, 1 + 2 + 2);
        assert_eq!(dr.energy, 2 + 1);
        assert_eq!(dr.radiation, 2);
        assert_eq!(dr.poison, 2);
    }

    #[test]
    fn immunities_come_from_the_origin() {
        let mut f = facts([5; 7]);
        f.origin_id = 3; // super mutant
        let dr = base_damage_resistance(&f);
        assert_eq!(dr.radiation, IMMUNE);
        assert_eq!(dr.poison, IMMUNE);

        let mut g = facts([5; 7]);
        g.is_ghoul = true;
        let dr = base_damage_resistance(&g);
        assert_eq!(dr.radiation, IMMUNE);
        assert_eq!(dr.poison, 0);
    }

    #[test]
    fn xp_curve() {
        assert_eq!(xp_for_level(1), 0);
        assert_eq!(xp_for_level(2), 100);
        assert_eq!(xp_for_level(3), 300);
        assert_eq!(xp_for_level(5), 1000);
        assert_eq!(level_for_xp(0), 1);
        assert_eq!(level_for_xp(299), 2);
        assert_eq!(level_for_xp(300), 3);
        assert_eq!(xp_to_next_level(2, 250), 50);
        assert!(xp_to_next_level(2, 300) <= 0);
    }

    #[test]
    fn perk_slot_count() {
        assert_eq!(perk_slots(3, &[]), 3);
        assert_eq!(perk_slots(3, &[traits::EXTRA_PERK]), 4);
    }

    #[test]
    fn max_health_grows_by_one_a_level() {
        let mut f = CharacterFacts::default();
        f.special[Attribute::Endurance] = 6;
        f.special[Attribute::Luck] = 5;
        f.level = 1;
        assert_eq!(max_health(&f), 11);
        f.level = 5;
        assert_eq!(max_health(&f), 15);
    }

    #[test]
    fn radiation_lowers_the_maximum() {
        let mut f = CharacterFacts { level: 5, special: Special::uniform(5), ..CharacterFacts::default() };
        assert_eq!((full_health(&f), max_health(&f)), (14, 14));
        f.rads = 4;
        assert_eq!((full_health(&f), max_health(&f)), (14, 10));
        f.rads = 40;
        assert_eq!(max_health(&f), 0);
        assert_eq!([(14, 4, 12), (14, 4, 8), (14, 20, 8), (14, 0, 16)].map(|(m, r, h)| health_with_rads(m, r, h)), [10, 8, 0, 16]);
    }
}
