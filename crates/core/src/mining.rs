//! Ore (6.4.0): Wanderer's Guide p. 94. What's found is on the ore loot
//! table; it's smelted at a chemistry station into materials.

use crate::combat::roll_combat_dice_detail;
use crate::junk::Material;
use crate::Rng;

/// (the ore in the gear list, what it becomes, combat dice of it for each
/// unit; 0: one). Coal isn't smelted: it's found as the material.
pub const ORES: [(&str, &str, i64); 7] = [
    ("Aluminum Ore", "Aluminum", 0),
    ("Copper Ore", "Copper", 0),
    ("Crystal Ore", "Crystal", 0),
    ("Gold Ore", "Gold", 0),
    ("Iron Ore", "Iron", 2),
    ("Silver Ore", "Silver", 0),
    ("Uranium Ore", "Nuclear Material", 0),
];

/// How much one test smelts: the Science rank, and one more for each AP.
pub fn most(science: i64, ap: u32) -> u32 {
    science.max(0) as u32 + ap
}

/// What this much of an ore becomes.
pub fn smelt(ore: &str, units: u32, rng: &mut Rng) -> Option<(Material, u32)> {
    let (_, what, dice) = ORES.iter().find(|(o, ..)| *o == ore)?;
    let n = if *dice > 0 { roll_combat_dice_detail(rng, dice * i64::from(units)).0 as u32 } else { units };
    Some((Material::named(what)?, n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ore_becomes_something() {
        let mut rng = Rng::new(2);
        for (ore, what, dice) in ORES {
            let (m, n) = smelt(ore, 3, &mut rng).unwrap();
            assert_eq!(m.name(), what);
            assert!(if dice == 0 { n == 3 } else { n <= 12 });
        }
        assert_eq!(smelt("Coal", 1, &mut rng), None);
        assert_eq!((most(3, 2), most(-1, 0)), (5, 0));
    }
}
