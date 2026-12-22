//! Places to scavenge (4.2.0): core rulebook p. 195-199, GM's Toolkit p. 17-19.

use crate::dice::{roll_d20s, Rng, COMBAT_DIE_FACES};

pub const SCALES: [Scale; 4] = [
    Scale { name: "tiny", example: "a safe", minutes: 1, inhabitants: (0, 0) },
    Scale { name: "small", example: "a room", minutes: 10, inhabitants: (1, 3) },
    Scale { name: "average", example: "a small shop or home, or several rooms", minutes: 30, inhabitants: (3, 6) },
    Scale { name: "large", example: "a big building, or several shops or homes", minutes: 120, inhabitants: (5, 10) },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scale {
    pub name: &'static str,
    pub example: &'static str,
    /// How long a search takes.
    pub minutes: u32,
    pub inhabitants: (u32, u32),
}

/// How much others have searched it; the position is the search's difficulty.
pub const DEGREES: [&str; 4] = ["untouched", "partly searched", "mostly searched", "heavily searched"];

/// What the kinds of place hold in a tiny one: loot tables with how many
/// rolls, and how many of "other".
pub const CATEGORIES: [Category; 7] = [
    Category { key: "residential", name: "residential", example: "homes and gardens", rolls: &[(CLOTHING, 1), (FOOD, 1), (BEVERAGES, 1), (JUNK, 2)], other: 1 },
    Category { key: "commercial", name: "commercial", example: "shops, restaurants, offices", rolls: &[(FOOD, 1), (BEVERAGES, 1), (JUNK, 2)], other: 2 },
    Category { key: "industry", name: "industry", example: "factories, garages", rolls: &[(CLOTHING, 1), (ARMOR, 1), (BEVERAGES, 1), (JUNK, 2)], other: 1 },
    Category { key: "medical", name: "medical", example: "hospitals, clinics, ambulances", rolls: &[(CLOTHING, 1), (CHEMS, 2), (JUNK, 2)], other: 1 },
    Category { key: "agriculture", name: "agriculture", example: "farms, greenhouses", rolls: &[(FOOD, 3), (BEVERAGES, 1), (JUNK, 1)], other: 1 },
    Category { key: "military", name: "military", example: "bases, checkpoints, bunkers", rolls: &[(AMMO, 1), (ARMOR, 1), (CLOTHING, 1), (WEAPONS, 1)], other: 2 },
    // not in the book: a safe, a cave, a wreck
    Category { key: "other", name: "anything", example: "all from the \"other\" table", rolls: &[], other: 6 },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Category {
    pub key: &'static str,
    pub name: &'static str,
    pub example: &'static str,
    pub rolls: &'static [(&'static str, u32)],
    pub other: u32,
}

pub const AMMO: &str = "core_ammo";
pub const ARMOR: &str = "core_armor";
pub const CLOTHING: &str = "core_clothing";
pub const FOOD: &str = "core_food";
pub const BEVERAGES: &str = "core_beverages";
pub const CHEMS: &str = "core_chems";
pub const ODDITIES: &str = "core_oddities";
pub const JUNK: &str = "core_junk";
/// Any of the three weapon tables.
pub const WEAPONS: &str = "weapons";
pub const WEAPON_TABLES: [&str; 3] = ["core_ranged", "core_melee", "core_thrown"];

pub fn category(key: &str) -> &'static Category {
    CATEGORIES.iter().find(|c| c.key == key).unwrap_or(&CATEGORIES[6])
}

/// The "other" table (Toolkit p. 18).
fn other(roll: u32) -> &'static str {
    match roll {
        1..=3 => AMMO,
        4..=5 => ARMOR,
        6..=8 => CLOTHING,
        9..=11 => FOOD,
        12..=14 => BEVERAGES,
        15..=16 => CHEMS,
        17..=18 => WEAPONS,
        _ => ODDITIES,
    }
}

/// (loot table, minimum, maximum) for a new place. The degree takes its
/// points off the minimums, or off the maximums of what has none left
/// (never below 1); which is up to the GM, so here it's by chance.
pub fn loot_lines(category: &Category, scale: usize, degree: usize, rng: &mut Rng) -> Vec<(&'static str, u32, u32)> {
    let times = scale as u32 + 1;
    let mut max: Vec<(&str, u32)> = category.rolls.iter().map(|(t, n)| (*t, n * times)).collect();
    for _ in 0..category.other * times {
        let table = other(roll_d20s(rng, 1));
        match max.iter_mut().find(|(t, _)| *t == table) {
            Some((_, n)) => *n += 1,
            None => max.push((table, 1)),
        }
    }
    let mut lines: Vec<(&str, u32, u32)> = max.into_iter().map(|(t, n)| (t, n, n)).collect();
    for _ in 0..(degree as u32 + 2) * times {
        let mut open: Vec<usize> = (0..lines.len()).filter(|i| lines[*i].1 > 0).collect();
        if open.is_empty() {
            open = (0..lines.len()).filter(|i| lines[*i].2 > 1).collect();
        }
        if open.is_empty() {
            break;
        }
        let line = &mut lines[open[rng.below(open.len() as u32) as usize]];
        if line.1 > 0 {
            line.1 -= 1;
        } else {
            line.2 -= 1;
        }
    }
    lines
}

/// The combat dice for a place's level: the party's level and the degree's
/// difficulty.
pub fn level_dice(party_level: i64, degree: usize) -> u32 {
    party_level.max(1) as u32 + degree as u32
}

/// The level they come to; with problems each Effect adds one more. It can
/// be 0, but then nobody lives there.
pub fn level(dice: u32, problems: bool, rng: &mut Rng) -> i64 {
    (0..dice)
        .map(|_| {
            let face = rng.below(6) as usize;
            i64::from(COMBAT_DIE_FACES[face]) + i64::from(problems && face >= 4)
        })
        .sum()
}

/// 1, one more from level 6, and again every 5 levels; 5 at most.
pub fn obstacle_difficulty(level: i64) -> i64 {
    (1 + (level - 1).max(0) / 5).min(5)
}

/// Combat dice for a hazard that strikes now and then: 3, and one for
/// every four levels.
pub fn hazard_dice(level: i64) -> u32 {
    3 + (level.max(0) / 4) as u32
}

/// One that's always there does 1 combat die this often, in minutes.
pub fn hazard_every(level: i64) -> u32 {
    if level >= 11 {
        1
    } else {
        10
    }
}

/// "30 minutes", "1 hour", "2 1/2 hours"
pub fn time_text(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, 1) => "1 minute".into(),
        (0, m) => format!("{m} minutes"),
        (1, 0) => "1 hour".into(),
        (h, 0) => format!("{h} hours"),
        (h, 30) => format!("{h} 1/2 hours"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// What a complication on the search can mean (core p. 196).
pub const COMPLICATIONS: [&str; 5] = [
    "less here than they thought: they can't search again until something changes",
    "it takes half as long again",
    "inhabitants turn up, or come back",
    "a hazard goes off",
    "one of the finds is locked away behind an obstacle",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_hold_what_the_book_says() {
        let mut rng = Rng::new(8);
        for c in &CATEGORIES {
            assert_eq!(c.rolls.iter().map(|(_, n)| n).sum::<u32>() + c.other, 6, "{}", c.key);
            for scale in 0..4 {
                let times = scale as u32 + 1;
                for degree in 0..4 {
                    let lines = loot_lines(c, scale, degree, &mut rng);
                    let (min, max): (u32, u32) = (lines.iter().map(|l| l.1).sum(), lines.iter().map(|l| l.2).sum());
                    assert_eq!((min, max), ((4 - degree as u32) * times, 6 * times), "{} {scale} {degree}", c.key);
                    assert!(lines.iter().all(|l| l.1 <= l.2 && l.2 > 0));
                }
            }
        }
    }

    #[test]
    fn levels_and_dangers() {
        let mut rng = Rng::new(2);
        for _ in 0..100 {
            assert!((0..=12).contains(&level(6, false, &mut rng)));
        }
        assert_eq!(level_dice(4, 2), 6);
        assert_eq!([1, 5, 6, 10, 11, 16, 21, 40].map(obstacle_difficulty), [1, 1, 2, 2, 3, 4, 5, 5]);
        assert_eq!([0, 4, 9].map(hazard_dice), [3, 4, 5]);
        assert_eq!((hazard_every(10), hazard_every(11)), (10, 1));
        assert_eq!((time_text(1), time_text(45), time_text(120), time_text(150)), ("1 minute".into(), "45 minutes".into(), "2 hours".into(), "2 1/2 hours".into()));
    }
}
