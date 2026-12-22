//! Companions (6.1.0): which ones a perk gives, and who they're for.
//! Settler's Guide pp. 60-75, core p. 63.

/// `perks.id`
pub const DOGMEAT: i64 = 28;
pub const HIRED_HELP: i64 = 105;
pub const ROBOT_WRANGLER: i64 = 118;
/// The perks that give a companion.
pub const PERKS: [i64; 3] = [DOGMEAT, HIRED_HELP, ROBOT_WRANGLER];

pub struct Kind {
    /// The codex NPC's name (it has the Companion keyword).
    pub name: &'static str,
    pub perk: i64,
    /// Origins it's for; everyone when empty.
    only: &'static [i64],
    /// Origins it isn't for.
    never: &'static [i64],
}

const BROTHERHOOD: &[i64] = &[1, 15];
const HOUNDS: &[i64] = &[3, 16];
// "wastelander" is taken as survivors, Minutemen, NCR, tribals, couriers, the
// Three Families, Followers and Vipers
const MONGRELS: &[i64] = &[2, 5, 7, 8, 17, 18, 19, 21, 22];
const YARD: &[i64] = &[5, 6, 7, 8, 17, 18, 19, 21, 22];
const HUNTERS: &[i64] = &[1, 5, 6, 7, 8, 15, 17, 18, 19, 21, 22];

const fn kind(name: &'static str, perk: i64, only: &'static [i64], never: &'static [i64]) -> Kind {
    Kind { name, perk, only, never }
}

pub const KINDS: [Kind; 13] = [
    kind("Dogmeat", DOGMEAT, &[], &[]),
    kind("Dog, Mongrel", DOGMEAT, MONGRELS, &[]),
    kind("Dog, Junkyard", DOGMEAT, YARD, &[]),
    kind("Dog, Hunting", DOGMEAT, HUNTERS, &[]),
    kind("Dog, Mutant Hound", DOGMEAT, HOUNDS, &[]),
    kind("Eyebot Sentry", ROBOT_WRANGLER, &[], &[]),
    kind("Mister Handy Valet", ROBOT_WRANGLER, &[], &[]),
    kind("Protectron Bodyguard", ROBOT_WRANGLER, &[], &[]),
    kind("Super Mutant Muscle", HIRED_HELP, &[], BROTHERHOOD),
    kind("Brotherhood Squire", HIRED_HELP, BROTHERHOOD, &[]),
    kind("Brotherhood Field Scribe", HIRED_HELP, BROTHERHOOD, &[]),
    kind("Hired Gun", HIRED_HELP, &[], &[]),
    kind("Minuteman Ally", HIRED_HELP, &[], &[]),
];

impl Kind {
    /// The books offer it to characters of this origin.
    pub fn suits(&self, origin: i64) -> bool {
        (self.only.is_empty() || self.only.contains(&origin)) && !self.never.contains(&origin)
    }
}

/// The companions of a perk.
pub fn of_perk(perk: i64) -> impl Iterator<Item = &'static Kind> {
    KINDS.iter().filter(move |k| k.perk == perk)
}

/// The Barbarian ability's damage resistance at a Strength.
pub fn barbarian(strength: i64) -> i64 {
    match strength {
        i64::MIN..=6 => 0,
        7 | 8 => 1,
        9 | 10 => 2,
        _ => 3,
    }
}

/// How many levels that give a trained creature's attack +1CD (5, 10, 15...)
/// lie between two levels.
pub fn training(from: i64, to: i64) -> i64 {
    (to.max(0) / 5 - from.max(0) / 5).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_gets_which() {
        let names = |perk, origin| of_perk(perk).filter(|k| k.suits(origin)).map(|k| k.name).collect::<Vec<_>>();
        assert_eq!(names(DOGMEAT, 3), ["Dogmeat", "Dog, Mutant Hound"]);
        assert_eq!(names(DOGMEAT, 6), ["Dogmeat", "Dog, Junkyard", "Dog, Hunting"]);
        assert_eq!(names(HIRED_HELP, 1), ["Brotherhood Squire", "Brotherhood Field Scribe", "Hired Gun", "Minuteman Ally"]);
        assert_eq!(names(HIRED_HELP, 5), ["Super Mutant Muscle", "Hired Gun", "Minuteman Ally"]);
        assert_eq!(names(ROBOT_WRANGLER, 2).len(), 3);
    }

    #[test]
    fn growth() {
        assert_eq!([(1, 4), (4, 5), (1, 10), (5, 9)].map(|(a, b)| training(a, b)), [0, 1, 2, 0]);
        assert_eq!([6, 8, 9, 11].map(barbarian), [0, 1, 2, 3]);
    }
}
