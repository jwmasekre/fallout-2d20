//! One attack with one weapon: how hard it is, how many shots it takes and
//! what the combat dice come to. The same for a character's weapon, an NPC's
//! attack and a gun on a vehicle.

use crate::combat::{range_difficulty, RangeBand};
use crate::dice_pool::combat_total;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Attack {
    pub name: String,
    pub target: Option<u32>,
    /// A die up to this is a critical success.
    pub critical: u32,
    /// Combat dice.
    pub dice: u32,
    /// "Ph", "En", "Ph/En"...
    pub dtype: String,
    pub rate: i64,
    /// `None` for hand to hand.
    pub range: Option<RangeBand>,
    /// "Piercing 1", "Vicious"
    pub effects: Vec<String>,
    /// "Gatling", "Ammo-Hungry 5"
    pub qualities: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hurt {
    pub damage: i64,
    pub effects: i64,
    /// Damage resistance ignored.
    pub piercing: i64,
}

/// "Piercing 2", "Recoil (7)" -> its number; 1 when it has none.
fn rated(list: &[String], name: &str) -> Option<i64> {
    list.iter().find_map(|t| {
        let rest = t.trim().get(..name.len()).filter(|s| s.eq_ignore_ascii_case(name)).map(|_| &t.trim()[name.len()..])?;
        if rest.starts_with(|c: char| c.is_alphanumeric() || c == '-') {
            return None;
        }
        Some(rest.trim_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(1))
    })
}

impl Attack {
    pub fn has(&self, trait_name: &str) -> bool {
        rated(&self.effects, trait_name).or(rated(&self.qualities, trait_name)).is_some()
    }

    /// A die at or over this is a complication.
    pub fn complication(&self) -> u32 {
        if self.has("Unreliable") { 19 } else { 20 }
    }

    /// Whether it kicks too hard for this STR: +1 difficulty.
    pub fn too_strong_for(&self, strength: i64) -> bool {
        rated(&self.qualities, "Recoil").is_some_and(|n| strength < n)
    }

    /// Ammunition for the attack itself, and for each step of extra damage.
    pub fn shots(&self) -> i64 {
        let burst = if self.has("Gatling") { 10 } else { 1 };
        burst * rated(&self.qualities, "Ammo-Hungry").unwrap_or(1).max(1)
    }

    /// Combat dice for each step of extra damage.
    pub fn step_dice(&self) -> i64 {
        if self.has("Gatling") { 2 } else { 1 }
    }

    /// The most steps of extra damage: the fire rate, or what `left` rounds
    /// allow after the attack itself.
    pub fn most_extra(&self, left: Option<i64>) -> i64 {
        let rate = self.rate.max(0);
        left.map_or(rate, |n| rate.min(n / self.shots() - 1)).max(0)
    }

    /// Without the GM's own changes: against `defense`, at `range` when it's
    /// known. Blast weapons go for the zone, at 2.
    pub fn difficulty(&self, defense: i64, range: Option<RangeBand>) -> i64 {
        let base = if self.has("Blast") { 2 } else { defense };
        base + self.range_penalty(range)
    }

    pub fn range_penalty(&self, range: Option<RangeBand>) -> i64 {
        match (range, self.range) {
            (Some(r), Some(own)) => range_difficulty(r, own),
            _ => 0,
        }
    }

    /// What combat dice faces do: Vicious adds one for each Effect, Piercing
    /// ignores its number for each.
    pub fn hurt(&self, faces: &[u32]) -> Hurt {
        let (damage, effects) = combat_total(faces);
        let (damage, effects) = (i64::from(damage), i64::from(effects));
        Hurt {
            damage: damage + if rated(&self.effects, "Vicious").is_some() { effects } else { 0 },
            effects,
            piercing: rated(&self.effects, "Piercing").unwrap_or(0) * effects,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn rifle() -> Attack {
        Attack { rate: 2, range: Some(RangeBand::Medium), effects: list(&["Piercing 2"]), ..Default::default() }
    }

    #[test]
    fn traits_and_their_numbers() {
        let l = list(&["Persistent (Poison)", "Recoil (7)", "Ammo-Hungry (5)", "Unreliable"]);
        assert_eq!((rated(&l, "Persistent"), rated(&l, "Recoil"), rated(&l, "Ammo-Hungry")), (Some(1), Some(7), Some(5)));
        assert_eq!((rated(&l, "Reliable"), rated(&l, "Ammo"), rated(&[], "Burst")), (None, None, None));
    }

    #[test]
    fn shots() {
        let mut a = rifle();
        assert_eq!((a.shots(), a.step_dice()), (1, 1));
        assert_eq!([None, Some(9), Some(2), Some(1), Some(0)].map(|n| a.most_extra(n)), [2, 2, 1, 0, 0]);
        a.qualities = list(&["Gatling"]);
        assert_eq!((a.shots(), a.step_dice()), (10, 2));
        assert_eq!([Some(30), Some(29), Some(5)].map(|n| a.most_extra(n)), [2, 1, 0]);
        a.qualities = list(&["Ammo-Hungry 5"]);
        assert_eq!(a.shots(), 5);
    }

    #[test]
    fn difficulty() {
        let mut a = rifle();
        assert_eq!(a.difficulty(1, None), 1);
        assert_eq!(a.difficulty(2, Some(RangeBand::Extreme)), 4);
        a.qualities = list(&["Blast", "Unreliable"]);
        assert_eq!((a.difficulty(5, Some(RangeBand::Close)), a.complication()), (3, 19));
        a.qualities = list(&["Recoil (7)"]);
        assert!(a.too_strong_for(6) && !a.too_strong_for(7) && !rifle().too_strong_for(1));
        a.range = None;
        assert_eq!(a.range_penalty(Some(RangeBand::Long)), 0);
    }

    #[test]
    fn effects_count() {
        // 2 + 1 + 0 + 1 + 1, two Effects
        let faces = [2, 1, 3, 5, 6];
        let mut a = rifle();
        assert_eq!(a.hurt(&faces), Hurt { damage: 5, effects: 2, piercing: 4 });
        a.effects = list(&["Vicious"]);
        assert_eq!(a.hurt(&faces), Hurt { damage: 7, effects: 2, piercing: 0 });
    }
}
