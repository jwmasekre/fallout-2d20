//! NPC building rules (core rulebook "Creatures" and "Characters", see
//! docs/npc-rules.md): attribute and skill budgets, derived statistics and
//! XP, and what a level-up adds.

use crate::derived::staggered_bonus;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcType {
    Normal,
    Mighty,
    Legendary,
    Notable,
    Major,
    Minion,
}

impl NpcType {
    /// Creature types are stored in `creature_types` (1-3), character types
    /// in `character_types` (1-4).
    pub fn from_ids(creature: bool, id: i64) -> NpcType {
        match (creature, id) {
            (true, 2) => NpcType::Mighty,
            (true, 3) => NpcType::Legendary,
            (false, 2) => NpcType::Notable,
            (false, 3) => NpcType::Major,
            (false, 4) => NpcType::Minion,
            _ => NpcType::Normal,
        }
    }

    pub fn id(self) -> i64 {
        match self {
            NpcType::Normal => 1,
            NpcType::Mighty | NpcType::Notable => 2,
            NpcType::Legendary | NpcType::Major => 3,
            NpcType::Minion => 4,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            NpcType::Normal => "Normal",
            NpcType::Mighty => "Mighty",
            NpcType::Legendary => "Legendary",
            NpcType::Notable => "Notable",
            NpcType::Major => "Major",
            NpcType::Minion => "Minion",
        }
    }

    pub fn for_creatures() -> [NpcType; 3] {
        [NpcType::Normal, NpcType::Mighty, NpcType::Legendary]
    }

    pub fn for_characters() -> [NpcType; 4] {
        [NpcType::Normal, NpcType::Notable, NpcType::Major, NpcType::Minion]
    }

    /// 1 for Normal and Minion, 2 for Mighty / Notable, 3 for Legendary / Major.
    fn tier(self) -> i64 {
        match self {
            NpcType::Normal | NpcType::Minion => 1,
            NpcType::Mighty | NpcType::Notable => 2,
            NpcType::Legendary | NpcType::Major => 3,
        }
    }
}

fn half_up(level: i64) -> i64 {
    (level.max(0) + 1) / 2
}

/// Normal XP for levels 1-20; +7 per level above 20.
const NORMAL_XP: [i64; 20] = [10, 17, 24, 31, 38, 45, 52, 60, 67, 74, 81, 88, 95, 102, 109, 116, 123, 130, 137, 144];

/// XP an NPC is worth. Mighty / Notable double, Legendary / Major triple.
/// Minions (later books) are worth a third, rounded.
pub fn xp(level: i64, t: NpcType) -> i64 {
    let level = level.max(1);
    let normal = if level <= 20 { NORMAL_XP[(level - 1) as usize] } else { 144 + 7 * (level - 20) };
    match t {
        NpcType::Minion => (normal + 1) / 3,
        _ => normal * t.tier(),
    }
}

// ------------------------------------------------------------- creatures

/// Body + Mind a creature may have: 8 + half its level (rounded up), +2 for
/// Mighty, +4 for Legendary.
pub fn creature_attribute_budget(level: i64, t: NpcType) -> i64 {
    8 + half_up(level)
        + match t {
            NpcType::Mighty => 2,
            NpcType::Legendary => 4,
            _ => 0,
        }
}

pub const CREATURE_ATTRIBUTE_RANGE: (i64, i64) = (4, 12);

/// Body + level (Little: Body + half level, rounded up; Big: + level more),
/// then x2 Mighty, x3 Legendary. Minions have 1.
pub fn creature_health(body: i64, level: i64, t: NpcType, big: bool, little: bool) -> i64 {
    if t == NpcType::Minion {
        return 1;
    }
    let mut hp = if little { body + half_up(level) } else { body + level };
    if big {
        hp += level;
    }
    hp * match t {
        NpcType::Mighty => 2,
        NpcType::Legendary => 3,
        _ => 1,
    }
}

pub fn creature_initiative(body: i64, mind: i64) -> i64 {
    body + mind
}

/// 1, +1 for Little, -1 for Big (minimum 1).
pub fn creature_defense(big: bool, little: bool) -> i64 {
    (1 + little as i64 - big as i64).max(1)
}

// ------------------------------------------------------------ characters

/// Sum of a character's S.P.E.C.I.A.L.: 35 / 42 / 49 + half level.
pub fn character_special_budget(level: i64, t: NpcType) -> i64 {
    28 + 7 * t.tier() + half_up(level)
}

pub const CHARACTER_ATTRIBUTE_RANGE: (i64, i64) = (4, 10);
pub const CHARACTER_SKILL_MAX: i64 = 5;
/// Tag skills start at this rank for free.
pub const TAG_RANK: i64 = 2;

pub fn tag_count(t: NpcType) -> usize {
    match t.tier() {
        3 => 4,
        2 => 3,
        _ => 2,
    }
}

/// Skill points on top of the free tag ranks: INT + level.
pub fn skill_points(intelligence: i64, level: i64) -> i64 {
    intelligence + level
}

/// Points spent: every rank, less the free ranks of tagged skills.
pub fn skill_points_spent(ranks: &[i64], tagged: &[bool]) -> i64 {
    ranks
        .iter()
        .zip(tagged)
        .map(|(r, t)| if *t { (r - TAG_RANK).max(0) } else { *r })
        .sum()
}

/// END + level; Notable + LCK, Major + 2 x LCK. Minions have 1.
pub fn character_health(endurance: i64, luck: i64, level: i64, t: NpcType) -> i64 {
    match t {
        NpcType::Minion => 1,
        NpcType::Notable => endurance + level + luck,
        NpcType::Major => endurance + level + 2 * luck,
        _ => endurance + level,
    }
}

/// PER + AGI; Notable +2, Major +4.
pub fn character_initiative(perception: i64, agility: i64, t: NpcType) -> i64 {
    perception
        + agility
        + match t {
            NpcType::Notable => 2,
            NpcType::Major => 4,
            _ => 0,
        }
}

/// Normal and Minion characters have none; Notable half LCK (rounded up);
/// Major LCK.
pub fn character_luck_points(luck: i64, t: NpcType) -> Option<i64> {
    match t {
        NpcType::Notable => Some(half_up(luck)),
        NpcType::Major => Some(luck),
        _ => None,
    }
}

pub fn character_defense(agility: i64) -> i64 {
    if agility >= 9 {
        2
    } else {
        1
    }
}

pub fn character_carry_weight(strength: i64) -> i64 {
    150 + 10 * strength
}

/// Extra melee damage dice from STR; None when there is none.
pub fn character_melee_bonus(strength: i64) -> Option<i64> {
    match staggered_bonus(strength as i32) as i64 {
        0 => None,
        b => Some(b),
    }
}

// --------------------------------------------------------------- level up

/// What gaining levels adds, beyond what the budgets grow by (attributes on
/// odd levels, a skill point per level, HP): the choices the book asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LevelUpGains {
    /// Attribute points (one per odd-numbered level gained).
    pub attributes: i64,
    /// Character skill points (one per level).
    pub skills: i64,
    /// Creatures: +1CD to one attack per 2 levels.
    pub attack_dice: i64,
    /// Creatures: +1 to one damage resistance type on all locations per 2 levels.
    pub resistances: i64,
    /// Characters: weapon upgrades (higher rarity or a mod) per 2 levels.
    pub weapon_upgrades: i64,
    /// Characters: armor / clothing upgrades per 2 levels.
    pub armor_upgrades: i64,
    /// Characters: +1 Wealth per 3 levels.
    pub wealth: i64,
}

pub fn level_up_gains(from: i64, to: i64, creature: bool) -> LevelUpGains {
    let gained = (to - from).max(0);
    let odd = ((from + 1)..=to).filter(|l| l % 2 == 1).count() as i64;
    let pairs = gained / 2;
    if creature {
        LevelUpGains { attributes: odd, attack_dice: pairs, resistances: pairs, ..Default::default() }
    } else {
        LevelUpGains {
            attributes: odd,
            skills: gained,
            weapon_upgrades: pairs,
            armor_upgrades: pairs,
            wealth: gained / 3,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xp_follows_the_table() {
        assert_eq!(xp(1, NpcType::Normal), 10);
        assert_eq!(xp(8, NpcType::Normal), 60);
        assert_eq!(xp(13, NpcType::Major), 285);
        assert_eq!(xp(10, NpcType::Notable), 148);
        assert_eq!(xp(22, NpcType::Normal), 158);
        assert_eq!(xp(9, NpcType::Minion), 22);
        assert_eq!(xp(10, NpcType::Minion), 25);
        assert_eq!(xp(6, NpcType::Minion), 15);
    }

    #[test]
    fn creature_numbers_match_book_blocks() {
        // Bloodbug, level 5: Body 6 + Mind 5 = 11 = 8 + 3
        assert_eq!(creature_attribute_budget(5, NpcType::Normal), 11);
        // Radroach: Little, Body 5, level 1 -> 6
        assert_eq!(creature_health(5, 1, NpcType::Normal, false, true), 6);
        // Deathclaw: Big, Body 9, level 11 -> 31
        assert_eq!(creature_health(9, 11, NpcType::Normal, true, false), 31);
        // Mighty doubles after modifiers
        assert_eq!(creature_health(9, 11, NpcType::Mighty, true, false), 62);
        assert_eq!(creature_defense(true, false), 1);
        assert_eq!(creature_defense(false, true), 2);
        assert_eq!(creature_health(9, 11, NpcType::Minion, false, false), 1);
    }

    #[test]
    fn character_numbers_match_book_blocks() {
        // Raider, level 2: S6 P5 E6 C4 I5 A6 L4 = 36 = 35 + 1
        assert_eq!(character_special_budget(2, NpcType::Normal), 36);
        assert_eq!(character_health(6, 4, 2, NpcType::Normal), 8);
        // Elder, Major level 10: PER 8 + AGI 7 + 4 = 19
        assert_eq!(character_initiative(8, 7, NpcType::Major), 19);
        assert_eq!(character_luck_points(5, NpcType::Notable), Some(3));
        assert_eq!(character_luck_points(5, NpcType::Normal), None);
        assert_eq!(tag_count(NpcType::Major), 4);
        assert_eq!(character_melee_bonus(6), None);
        assert_eq!(character_melee_bonus(9), Some(2));
        assert_eq!(character_carry_weight(6), 210);
        // Raider: tags Melee Weapons 2, Small Guns 2; others 1,1,1,1,1,2 = 7 = INT 5 + 2
        let ranks = [2, 2, 1, 1, 1, 1, 1, 2];
        let tagged = [true, true, false, false, false, false, false, false];
        assert_eq!(skill_points_spent(&ranks, &tagged), 7);
        assert_eq!(skill_points(5, 2), 7);
    }

    #[test]
    fn level_up_gains_follow_the_book() {
        let c = level_up_gains(3, 7, true);
        assert_eq!((c.attributes, c.attack_dice, c.resistances), (2, 2, 2));
        let p = level_up_gains(2, 8, false);
        assert_eq!((p.attributes, p.skills, p.weapon_upgrades, p.wealth), (3, 6, 3, 2));
        // the gains match how the budgets grow
        assert_eq!(
            character_special_budget(8, NpcType::Normal) - character_special_budget(2, NpcType::Normal),
            p.attributes
        );
    }
}
