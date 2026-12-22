//! Camps (6.3.0): Winter of Atom p. 35-37 and Royal Flush p. 17-23. The
//! levels cost the same in both; the tests, what failing does and who may
//! turn up differ.

use crate::dice_pool::{combat_dice, combat_total};
use crate::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Style {
    Winter,
    #[default]
    Mojave,
}

/// Common, uncommon and rare materials for each level.
pub const MATERIALS: [[u32; 3]; 6] = [[2, 0, 0], [3, 0, 0], [4, 2, 0], [5, 3, 0], [6, 4, 2], [7, 5, 3]];

/// A place to look for by the ground.
pub const SITES: [(&str, &str); 5] = [
    ("Hills", "an old mine, a shack, a fire warden's tower"),
    ("Mountains", "a radio relay station, a cave"),
    ("Deserts", "an oasis, abandoned tents"),
    ("Ruins", "a store, a house, a gas station, a basement"),
    ("Forests", "a cabin, a clearing, a fallen giant of a tree"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trait {
    /// Saved with a camp: never change these.
    pub key: &'static str,
    pub name: &'static str,
    pub text: &'static str,
    /// It can be picked more than once.
    pub again: bool,
    /// Only Royal Flush has it.
    pub mojave: bool,
    /// Camping gear that brings it without using up a trait.
    pub item: &'static str,
}

pub const TRAITS: [Trait; 10] = [
    Trait { key: "fire", name: "Campfire", text: "Warmth against the cold for a while. It can be seen: without a shelter, the longer they stay the likelier someone comes.", again: false, mojave: false, item: "" },
    Trait { key: "shelter", name: "Shelter", text: "Out of the weather and the sun. With a fire, a warm place to sleep and to be rid of Fatigue from the cold.", again: false, mojave: false, item: "Camping Tent" },
    Trait { key: "beds", name: "Comfortable bedding", text: "Eight hours' sleep leaves them well rested: +2 maximum HP until they sleep again. It isn't sleeping rough.", again: false, mojave: false, item: "Bedroll" },
    Trait { key: "stove", name: "Cooking station", text: "Food and drink can be cooked here. Enough warmth for one of them.", again: false, mojave: false, item: "Portable Stove" },
    Trait { key: "alarm", name: "Alarmed site", text: "Coming in unnoticed takes an AGI test (Sneak), difficulty the camp's level, or the alarm goes: about a round's warning.", again: false, mojave: false, item: "" },
    Trait { key: "clean", name: "Cleaned site", text: "Rid of disease and poison, with irradiated spots marked. Tests to resist a disease are 1 easier while resting here.", again: false, mojave: false, item: "" },
    Trait { key: "hidden", name: "Concealed site", text: "Tracking them here is 2 harder, and fewer visitors find it.", again: false, mojave: false, item: "Camouflage Kit" },
    Trait { key: "walls", name: "Defensible site", text: "2 CD of cover, and 1 CD more each time it's picked again, up to 4.", again: true, mojave: false, item: "" },
    Trait { key: "water", name: "Water source", text: "1 CD+1 Purified Water every eight hours, and 1 CD more each time it's picked again.", again: true, mojave: true, item: "Drip Purifier" },
    Trait { key: "traps", name: "Hunting traps", text: "1 CD+1 Critter Meat every eight hours, and 1 CD more each time it's picked again.", again: true, mojave: true, item: "Critter Traps" },
];

pub fn camp_trait(key: &str) -> Option<&'static Trait> {
    TRAITS.iter().find(|t| t.key == key)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Has {
    pub key: String,
    /// From gear or from the place itself: it doesn't count against the level.
    pub free: bool,
    pub broken: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Camp {
    pub name: String,
    pub style: Style,
    /// What they're trying for, and what it is once it's up (0: not yet).
    pub plan: usize,
    pub level: usize,
    /// Traits bought with 3 AP each.
    pub bought: usize,
    pub traits: Vec<Has>,
    /// Materials used, for taking it down again.
    pub spent: [u32; 3],
    pub hours: i64,
    pub about: String,
    pub log: Vec<String>,
}

/// What time alone did to a camp.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Left {
    pub broken: Vec<String>,
    pub taken_over: bool,
}

impl Camp {
    pub fn new(name: &str, style: Style) -> Camp {
        Camp { name: name.into(), style, plan: 1, ..Default::default() }
    }

    pub fn up(&self) -> bool {
        self.level > 0
    }

    pub fn materials(&self) -> [u32; 3] {
        MATERIALS[self.plan.clamp(1, 6) - 1]
    }

    /// The test to put it up; `eased` from a good place found on the way.
    pub fn difficulty(&self, eased: i64) -> i64 {
        let plan = self.plan.clamp(1, 6);
        let d = match self.style {
            Style::Winter => [0, 2, 3, 4, 5, 6][plan - 1],
            Style::Mojave => plan as i64 - 1,
        };
        // a good place never makes it easier than 1
        if eased > 0 {
            (d - eased).max(d.min(1))
        } else {
            d
        }
    }

    /// The test, and what failing means.
    pub fn test(&self) -> (&'static str, &'static str) {
        match self.style {
            Style::Winter => ("a group INT test, with whatever skills fit", "failing builds it two levels lower"),
            Style::Mojave => ("a group PER + Survival test", "failing builds it at level 1, and the materials are gone"),
        }
    }

    /// The materials are spent and the test is made.
    pub fn build(&mut self, passed: bool) {
        self.spent = self.materials();
        self.level = match (passed, self.style) {
            (true, _) => self.plan,
            (false, Style::Winter) => self.plan.saturating_sub(2).max(1),
            (false, Style::Mojave) => 1,
        };
        if !passed && self.style == Style::Mojave {
            // lost, not built in: there's only a level 1 camp to take apart
            self.spent = MATERIALS[0];
        }
    }

    /// (used, allowed) traits.
    pub fn room(&self) -> (usize, usize) {
        (self.traits.iter().filter(|t| !t.free).count(), self.level + self.bought)
    }

    /// How many of a trait still work.
    pub fn works(&self, key: &str) -> usize {
        self.traits.iter().filter(|t| t.key == key && !t.broken).count()
    }

    /// Combat dice of cover.
    pub fn cover(&self) -> usize {
        match self.works("walls") {
            0 => 0,
            n => (n + 1).min(4),
        }
    }

    /// Sleeping here: beds make it well rested.
    pub fn good_sleep(&self) -> bool {
        self.works("beds") > 0
    }

    /// Combat dice to see whether anyone comes, after this many hours
    /// (Royal Flush p. 20-22). 0: roll on the visitors' table instead.
    pub fn visitor_dice(&self, hours: i64) -> i64 {
        if self.style == Style::Winter {
            return 0;
        }
        let open_fire = self.works("fire") > 0 && self.works("shelter") == 0;
        // one, and one more for each odd level it has reached
        let dice = if open_fire { 1 + hours.max(0) } else { 1 + (self.level as i64 + 1) / 2 };
        (dice - i64::from(self.works("hidden") > 0)).max(0)
    }

    /// The table of who turns up.
    pub fn visitors(&self) -> &'static str {
        match self.style {
            Style::Winter => "woa_campsite",
            Style::Mojave => "rf_visitors",
        }
    }

    /// Water and meat in eight hours: "1 CD+1", and a die more for each more
    /// of them.
    pub fn yields(&self, key: &str, rng: &mut Rng) -> u32 {
        match self.works(key) {
            0 => 0,
            n => combat_total(&combat_dice(rng, n as u32)).0 + 1,
        }
    }

    /// Nobody was here for this many hours (Royal Flush p. 22): 1 CD for
    /// every six. Each point breaks a trait; an Effect means someone moved in.
    pub fn alone(&mut self, hours: i64, rng: &mut Rng) -> Left {
        let faces = combat_dice(rng, (hours.max(0) / 6) as u32);
        let (damage, effects) = combat_total(&faces);
        let mut out = Left { taken_over: effects > 0, ..Default::default() };
        for _ in 0..damage {
            let whole: Vec<usize> = (0..self.traits.len()).filter(|i| !self.traits[*i].broken).collect();
            if whole.is_empty() {
                break;
            }
            let i = whole[rng.below(whole.len() as u32) as usize];
            self.traits[i].broken = true;
            out.broken.push(camp_trait(&self.traits[i].key).map(|t| t.name).unwrap_or("something").to_string());
        }
        out
    }

    /// What taking it down carefully gives back: half, rounded up in Winter
    /// of Atom; Royal Flush adds one material for each AP.
    pub fn recovered(&self, ap: u32) -> [u32; 3] {
        let mut back = match self.style {
            Style::Winter => self.spent.map(|n| n.div_ceil(2)),
            Style::Mojave => self.spent.map(|n| n / 2),
        };
        if self.style == Style::Mojave {
            for _ in 0..ap {
                // the best that's still missing
                if let Some(slot) = (0..3).rev().find(|s| back[*s] < self.spent[*s]) {
                    back[slot] += 1;
                }
            }
        }
        back
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camp(style: Style, level: usize, traits: &[&str]) -> Camp {
        Camp { plan: level, level, traits: traits.iter().map(|t| Has { key: t.to_string(), ..Default::default() }).collect(), ..Camp::new("camp", style) }
    }

    #[test]
    fn putting_it_up() {
        let mut c = Camp::new("camp", Style::Winter);
        c.plan = 5;
        assert_eq!((c.difficulty(0), c.difficulty(2), c.materials()), (5, 3, [6, 4, 2]));
        c.build(false);
        assert_eq!((c.level, c.spent, c.room()), (3, [6, 4, 2], (0, 3)));
        assert_eq!(c.recovered(3), [3, 2, 1]);
        let mut c = Camp { plan: 3, ..Camp::new("camp", Style::Mojave) };
        assert_eq!((c.difficulty(0), c.difficulty(9)), (2, 1));
        c.build(false);
        assert_eq!((c.level, c.recovered(0)), (1, [1, 0, 0]));
        c.build(true);
        assert_eq!((c.level, c.recovered(0), c.recovered(1)), (3, [2, 1, 0], [2, 2, 0]));
    }

    #[test]
    fn what_it_does() {
        let c = camp(Style::Mojave, 5, &["walls", "walls", "beds", "hidden", "shelter"]);
        assert_eq!((c.cover(), c.good_sleep(), c.visitor_dice(8)), (3, true, 3));
        assert_eq!(camp(Style::Mojave, 1, &["fire"]).visitor_dice(8), 9);
        assert_eq!(camp(Style::Mojave, 1, &["fire", "shelter"]).visitor_dice(8), 2);
        assert_eq!(camp(Style::Winter, 1, &[]).visitor_dice(8), 0);
        let mut rng = Rng::new(4);
        assert_eq!(c.yields("water", &mut rng), 0);
        for _ in 0..50 {
            assert!((1..=5).contains(&camp(Style::Mojave, 2, &["water", "water"]).yields("water", &mut rng)));
        }
    }

    #[test]
    fn left_alone() {
        let mut rng = Rng::new(11);
        let mut c = camp(Style::Mojave, 3, &["fire", "beds", "walls"]);
        assert_eq!(c.alone(5, &mut rng), Left::default());
        let left = c.alone(600, &mut rng);
        assert_eq!((left.broken.len(), left.taken_over, c.cover()), (3, true, 0));
    }
}
