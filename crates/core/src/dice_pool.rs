//! Dice as the table sees them (3.4.0): a skill test's d20s and a hand of
//! combat dice, kept face by face so single dice can be rolled again.

use crate::dice::{roll_d20s, Rng, COMBAT_DIE_FACES};

/// What a skill test is made against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Test {
    /// Attribute + skill.
    pub target: u32,
    /// A die at or under this is a critical success (a tag skill's rank, at
    /// least 1).
    pub critical: u32,
    /// A die at or over this is a complication (20, lower when it's risky).
    pub complication: u32,
    pub difficulty: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Critical,
    Success,
    Miss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestResult {
    pub successes: u32,
    pub complications: u32,
    pub passed: bool,
    /// Successes beyond the difficulty, when it passed.
    pub ap: u32,
}

impl Test {
    pub fn face(&self, die: u32) -> Face {
        // a 1 is always a critical success
        if die <= self.critical.max(1) {
            Face::Critical
        } else if die <= self.target {
            Face::Success
        } else {
            Face::Miss
        }
    }

    pub fn complicates(&self, die: u32) -> bool {
        die >= self.complication
    }

    pub fn result(&self, dice: &[u32]) -> TestResult {
        let successes = dice
            .iter()
            .map(|d| match self.face(*d) {
                Face::Critical => 2,
                Face::Success => 1,
                Face::Miss => 0,
            })
            .sum();
        let passed = successes >= self.difficulty;
        TestResult {
            successes,
            complications: dice.iter().filter(|d| self.complicates(**d)).count() as u32,
            passed,
            ap: if passed { successes - self.difficulty } else { 0 },
        }
    }
}

fn plural(n: u32, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

impl Test {
    /// "3 successes: passed, 1 AP, 1 complication"
    pub fn verdict(&self, dice: &[u32]) -> String {
        let r = self.result(dice);
        let mut out = format!("{}: {}", plural(r.successes, "success", "successes"), if r.passed { "passed" } else { "failed" });
        if r.ap > 0 {
            out.push_str(&format!(", {} AP", r.ap));
        }
        if r.complications > 0 {
            out.push_str(&format!(", {}", plural(r.complications, "complication", "complications")));
        }
        out
    }
}

pub fn d20s(rng: &mut Rng, count: u32) -> Vec<u32> {
    (0..count).map(|_| roll_d20s(rng, 1)).collect()
}

/// Combat dice as faces 1 to 6.
pub fn combat_dice(rng: &mut Rng, count: u32) -> Vec<u32> {
    (0..count).map(|_| rng.below(6) + 1).collect()
}

/// (damage, effects): 1 and 2 are that much, 3 and 4 nothing, 5 and 6 one
/// damage and an Effect.
pub fn combat_total(faces: &[u32]) -> (u32, u32) {
    let damage = faces.iter().map(|f| COMBAT_DIE_FACES[(f.clamp(&1, &6) - 1) as usize]).sum();
    (damage, faces.iter().filter(|f| **f >= 5).count() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test() -> Test {
        Test { target: 11, critical: 3, complication: 20, difficulty: 2 }
    }

    #[test]
    fn successes_criticals_and_complications() {
        let t = test();
        assert_eq!(t.result(&[3, 11]), TestResult { successes: 3, complications: 0, passed: true, ap: 1 });
        assert_eq!(t.result(&[12, 20]), TestResult { successes: 0, complications: 1, passed: false, ap: 0 });
        assert_eq!(t.result(&[4, 12, 20]), TestResult { successes: 1, complications: 1, passed: false, ap: 0 });
        // difficulty 0: every success is AP
        assert_eq!(Test { difficulty: 0, ..t }.result(&[5, 15]).ap, 1);
        assert_eq!(Test { complication: 18, ..t }.result(&[18, 19, 17]).complications, 2);
    }

    #[test]
    fn a_one_is_always_critical() {
        let t = Test { target: 0, critical: 0, complication: 20, difficulty: 1 };
        assert_eq!(t.face(1), Face::Critical);
        assert_eq!(t.face(2), Face::Miss);
    }

    #[test]
    fn combat_dice_count_damage_and_effects() {
        assert_eq!(combat_total(&[1, 2, 3, 4, 5, 6]), (5, 2));
        assert_eq!(combat_total(&[]), (0, 0));
        let mut rng = Rng::new(9);
        assert!(combat_dice(&mut rng, 100).iter().all(|f| (1..=6).contains(f)));
        assert!(d20s(&mut rng, 100).iter().all(|f| (1..=20).contains(f)));
    }
}
