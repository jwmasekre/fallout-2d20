//! Traps and hazards (6.2.0), in the app's own words with the page to read
//! more on: what sets them off, the test to spot or avoid them, and the
//! damage they do.

use crate::combat::roll_combat_dice_detail;
use crate::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sort {
    Trap,
    /// Something lying around that goes off.
    Object,
    Hazard,
    Winter,
    /// What the ground and the weather can do (6.3.0).
    Ground,
}

impl Sort {
    pub const ALL: [Sort; 5] = [Sort::Trap, Sort::Object, Sort::Hazard, Sort::Winter, Sort::Ground];

    pub fn label(self) -> &'static str {
        match self {
            Sort::Trap => "traps",
            Sort::Object => "dangerous objects",
            Sort::Hazard => "hazards",
            Sort::Winter => "winter hazards",
            Sort::Ground => "weather and terrain",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hazard {
    pub sort: Sort,
    pub name: &'static str,
    /// What sets it off; empty when it's simply there.
    pub trigger: &'static str,
    /// The test to spot or get past it.
    pub test: &'static str,
    /// Combat dice; 0 when it does none by itself.
    pub dice: i64,
    /// "Stun", "Piercing"...
    pub effects: &'static str,
    /// Ph, En, Rad or Poi
    pub dtype: &'static str,
    /// It hits everyone in the zone.
    pub zone: bool,
    pub note: &'static str,
    /// `sourcebooks.id`
    pub book: i64,
    pub page: i64,
}

const SETTLERS: i64 = 3;
const CORE: i64 = 1;
const ATOM: i64 = 5;
const ROYAL_FLUSH: i64 = 7;
const RUST_DEVILS: i64 = 10;
const MARIPOSA: i64 = 13;
const AWESOME_TALES: i64 = 14;
const INTO_THE_ABYSS: i64 = 15;
const MAPS_VAULT: i64 = 17;
const MAPS_LOCALES: i64 = 18;

const fn h(sort: Sort, name: &'static str, trigger: &'static str, test: &'static str, damage: (i64, &'static str, &'static str), zone: bool, note: &'static str) -> Hazard {
    let (book, page) = match sort {
        Sort::Trap => (SETTLERS, 189),
        Sort::Winter => (ATOM, 28),
        Sort::Ground => (crate::weather::TOOLKIT, 10),
        _ => (CORE, 39),
    };
    Hazard { sort, name, trigger, test, dice: damage.0, effects: damage.1, dtype: damage.2, zone, note, book, page }
}

/// The same from another book.
const fn from(book: i64, page: i64, mut h: Hazard) -> Hazard {
    h.book = book;
    h.page = page;
    h
}

const SPOT: &str = "spot: difficulty 2";
const DODGE: &str = "AGI + Athletics, difficulty 2";
const SPOT_PER: &str = "PER + Survival, difficulty 2";

pub const HAZARDS: &[Hazard] = &[
    h(Sort::Trap, "Tesla arc", "tripwire or pressure plate", SPOT, (5, "Stun", "En"), true, ""),
    h(Sort::Trap, "Flamethrower", "tripwire or pressure plate", SPOT, (4, "Persistent", "En"), true, ""),
    h(Sort::Trap, "Spike trap", "pressure plate", SPOT, (4, "", "Ph"), true, ""),
    h(Sort::Trap, "Trapdoor", "varies", "spot: varies", (0, "", "Ph"), false, "harmless by itself: it leads to a fall or another trap"),
    h(Sort::Trap, "Spring trap", "pressure plate", SPOT, (2, "", "Ph"), false, ""),
    h(Sort::Trap, "Grenade bouquet", "tripwire", SPOT, (6, "Blast", "Ph"), false, "for each grenade, three at most"),
    h(Sort::Trap, "Radiation emitter", "proximity", SPOT, (3, "", "Rad"), true, ""),
    h(Sort::Trap, "Jury-rigged guns", "tripwire or tension", SPOT, (0, "", "Ph"), false, "one successful attack with the gun that was used"),
    h(Sort::Trap, "Clapping cymbal monkey", "proximity", SPOT, (0, "", "Ph"), true, "stay near it for more than a round and it makes a noise heard as far as Medium range"),
    h(Sort::Object, "Frag mine", "coming within Reach", DODGE, (6, "", "Ph"), true, ""),
    h(Sort::Object, "Flammable gas", "a spark, or a complication", DODGE, (4, "Persistent", "En"), false, ""),
    h(Sort::Object, "Rigged grenades", "tripwire", SPOT_PER, (6, "", "Ph"), true, ""),
    h(Sort::Object, "Rigged shotgun", "pressure plate", DODGE, (6, "Vicious", "Ph"), false, ""),
    h(Sort::Object, "Sentry turret", "its sensors", "PER + Survival, difficulty 3", (0, "", "Ph"), false, "attacks whoever is nearest each turn: add a turret to the fight"),
    from(RUST_DEVILS, 33, h(Sort::Object, "Assaultron totem", "a laser tripwire, on entering the zone", "AGI + Survival, difficulty 2", (5, "Piercing", "En"), true, "AGI + Energy Weapons, difficulty 2, disarms it: 1 CD common materials, and an Assaultron Head on an Effect")),
    from(RUST_DEVILS, 36, h(Sort::Object, "Gas jets", "tripwire", DODGE, (4, "Persistent", "En"), false, "")),
    h(Sort::Hazard, "Falling debris", "", "", (3, "", "Ph"), false, ""),
    h(Sort::Hazard, "Falling", "", "", (3, "Stun", "Ph"), false, "for each zone fallen"),
    h(Sort::Hazard, "Open flame", "", "", (2, "", "En"), false, ""),
    h(Sort::Hazard, "Raging fire", "", "", (3, "Persistent", "En"), false, ""),
    h(Sort::Hazard, "Electrical discharge", "", "", (3, "Stun", "En"), false, ""),
    h(Sort::Hazard, "Toxic spill", "", "", (2, "", "Poi"), false, ""),
    h(Sort::Hazard, "Immersed in toxins", "", "", (3, "Persistent", "Poi"), false, ""),
    h(Sort::Hazard, "Irradiated water", "", "", (2, "Persistent", "Rad"), false, ""),
    h(Sort::Hazard, "Irradiated air", "", "", (2, "Piercing", "Rad"), false, ""),
    h(Sort::Hazard, "Radioactive waste", "", "", (5, "", "Rad"), false, "for being near it"),
    from(RUST_DEVILS, 38, h(Sort::Hazard, "Active forge", "a stray shot or a misfire", "", (2, "", "En"), true, "")),
    from(MARIPOSA, 19, h(Sort::Hazard, "Red force field", "passing through", "INT + Science, difficulty 2, at its terminal turns it off", (3, "Piercing, Burst", "En"), false, "where the Energy DR is lowest; its frame has 20 HP and 5 DR")),
    from(MARIPOSA, 23, h(Sort::Hazard, "FEV goo", "", "", (5, "Persistent", "Ph"), false, "Physical and Radiation both, past every resistance, immunity and armor, on entering or starting a turn in it; not to the mutated")),
    from(MARIPOSA, 23, h(Sort::Hazard, "FEV fumes", "", "", (1, "Piercing", "Poi"), true, "at the start of each turn; not to the mutated")),
    from(AWESOME_TALES, 28, h(Sort::Hazard, "Heavy fallout", "crossing the crater", "AGI + Survival, difficulty 4", (5, "", "Rad"), false, "failed: 8 CD Piercing, Vicious instead, and another hour and test")),
    from(AWESOME_TALES, 75, h(Sort::Hazard, "Irradiated sludge", "", "", (1, "", "Rad"), false, "for every minute wading in it")),
    from(AWESOME_TALES, 81, h(Sort::Hazard, "Electrified fence", "being thrown or driven into it", "", (5, "Stun", "Ph"), false, "")),
    from(INTO_THE_ABYSS, 13, h(Sort::Hazard, "Drowning", "", "", (4, "", "Ph"), false, "every turn, ignoring Physical DR, once out of breath: END rounds in a fight, END x 10 seconds outside one")),
    from(INTO_THE_ABYSS, 21, h(Sort::Hazard, "Leaking reactor", "", "", (5, "", "Rad"), true, "every turn")),
    from(INTO_THE_ABYSS, 24, h(Sort::Hazard, "Glowing ink cloud", "", "", (2, "Persistent", "Rad"), true, "on starting a turn in it or moving through; PER and END tests in it are 1 harder")),
    from(MAPS_VAULT, 9, h(Sort::Hazard, "Better Place mist", "breathing it", "END + Survival, difficulty 3, after an hour, and again every hour until it works", (0, "", "Poi"), true, "everything looks lovely, and CHA tests against anyone affected are 2 easier; Addictol cures it, chem immunity or a gas mask keeps it out")),
    from(MAPS_VAULT, 24, h(Sort::Hazard, "Better Place, concentrated", "", "END + Survival, difficulty 3, every round", (0, "", "Poi"), true, "failed: lost in a dream of bliss, perhaps for good; Addictol cures it")),
    from(MAPS_LOCALES, 13, h(Sort::Hazard, "Fallout-soaked street", "", "", (1, "", "Rad"), true, "every minute; 1 AP makes a spot within Close range do 2 CD")),
    h(Sort::Winter, "Icicles", "", "", (3, "Piercing", "Ph"), false, ""),
    h(Sort::Winter, "Irradiated snow", "", "", (2, "Vicious", "Rad"), false, ""),
    h(Sort::Winter, "Snowslide", "", "", (2, "Stun", "Ph"), false, ""),
    h(Sort::Winter, "Poisonous plants", "", "", (2, "Persistent", "Poi"), false, ""),
    h(Sort::Winter, "Rad beacon", "", SPOT_PER, (4, "Persistent", "Rad"), false, ""),
    h(Sort::Winter, "Anti-rad dissembler", "", SPOT_PER, (4, "Vicious", "En"), false, "6 CD to anyone suffering from radiation"),
    h(Sort::Winter, "Chemical dispersal unit", "pressure plate", SPOT_PER, (4, "Persistent", "Poi"), false, ""),
    h(Sort::Winter, "Spike pit", "a false covering", DODGE, (4, "Vicious", "Ph"), false, ""),
    h(Sort::Ground, "Forest fire", "", "", (3, "Persistent", "En"), true, "at the start of their turn; it spreads to a zone next to it each turn"),
    h(Sort::Ground, "Smoke", "", "", (2, "", "Poi"), true, "at the start of their turn, next to a fire that has burned for a round"),
    h(Sort::Ground, "Avalanche", "", "notice: PER + Survival, difficulty 2; out of the way: STR or AGI + Athletics, difficulty 1", (10, "Vicious", "Ph"), true, "and buried, on failing"),
    h(Sort::Ground, "The edge of an avalanche", "", "", (4, "", "Ph"), true, "on passing, 2 CD less for each AP; STR + Athletics to get free, difficulty the Effects"),
    h(Sort::Ground, "Sandstorm", "", "", (2, "Spread, Piercing", "Ph"), true, "at the start of each round without shelter"),
    h(Sort::Ground, "Sliding down a slope", "falling prone on it", "", (3, "Stun", "Ph"), false, ""),
    h(Sort::Ground, "Wading in a bog", "", "", (1, "", "Rad"), false, "to a leg, for each minute"),
    h(Sort::Ground, "Swimming in bad water", "", "", (1, "Persistent", "Rad"), false, "for each full half hour, all rolled at the end"),
    h(Sort::Ground, "Exploding car", "a complication or a blast", "AGI + Athletics, difficulty 2, for half", (8, "Radioactive", "En"), true, "a round later"),
    from(ROYAL_FLUSH, 24, h(Sort::Ground, "Flash flood", "", "END + Survival, difficulty 2, when still prone", (3, "Breaking", "Ph"), false, "and swept 2 zones along")),
    from(ROYAL_FLUSH, 24, h(Sort::Ground, "Rad-dust storm", "", "END + Survival, difficulty 3", (5, "Vicious, Persistent", "Rad"), true, "at the start of their turn, out in it")),
    from(ATOM, 27, h(Sort::Ground, "Rad-izzard", "", "END + Survival, difficulty 1 to 3", (2, "Vicious", "Rad"), true, "and 1 Fatigue, at the start of their turn without shelter")),
    from(CORE, 38, h(Sort::Ground, "Radstorm", "", "", (2, "", "Rad"), true, "at the start of each turn without shelter")),
    from(MAPS_LOCALES, 35, h(Sort::Ground, "Desert radstorm", "", "", (4, "", "Rad"), true, "every hour without shelter or protection")),
];

/// What makes a trap harder to spot (Settler's Guide p. 189).
pub const HARDER_TO_SPOT: &str = "Harder to spot: +1 or +2 in poor light, +1 camouflaged, +1 or +2 hidden. In pitch darkness it can't be seen at all without a light or night vision.";

impl Hazard {
    pub fn type_name(&self) -> &'static str {
        match self.dtype {
            "En" => "Energy",
            "Rad" => "Radiation",
            "Poi" => "Poison",
            _ => "Physical",
        }
    }

    /// "4 CD Persistent Energy", or "" when it does no damage itself.
    pub fn damage(&self) -> String {
        if self.dice == 0 {
            return String::new();
        }
        let effects = if self.effects.is_empty() { String::new() } else { format!("{} ", self.effects) };
        format!("{} CD {effects}{}", self.dice, self.type_name())
    }

    /// One line for a place's notes.
    pub fn summary(&self) -> String {
        let trigger = if self.trigger.is_empty() { String::new() } else { format!("Set off by: {}", self.trigger) };
        let zone = if self.zone && self.dice > 0 { "everyone in the zone" } else { "" };
        let parts = [trigger.as_str(), self.test, &self.damage(), zone, self.note].iter().filter(|p| !p.is_empty()).map(|p| p.to_string()).collect::<Vec<_>>();
        parts.join("; ")
    }

    /// The damage of going off once. Vicious adds one for each Effect.
    pub fn roll(&self, rng: &mut Rng, dice: i64) -> Strike {
        let (total, effects) = roll_combat_dice_detail(rng, dice);
        let vicious = if self.effects.contains("Vicious") { effects } else { 0 };
        // Piercing on its own ignores one point of DR per Effect
        let piercing = if self.effects.contains("Piercing") { effects } else { 0 };
        Strike { damage: total + vicious, effects, piercing }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strike {
    pub damage: i64,
    pub effects: i64,
    pub piercing: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_well() {
        let find = |n: &str| HAZARDS.iter().find(|h| h.name == n).unwrap();
        assert_eq!(find("Flamethrower").damage(), "4 CD Persistent Energy");
        assert_eq!(find("Trapdoor").damage(), "");
        assert_eq!(find("Spike trap").summary(), "Set off by: pressure plate; spot: difficulty 2; 4 CD Physical; everyone in the zone");
        let mut names: Vec<_> = HAZARDS.iter().map(|h| h.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), HAZARDS.len());
    }

    #[test]
    fn vicious_and_piercing() {
        let mut rng = Rng::new(3);
        let pit = HAZARDS.iter().find(|h| h.name == "Spike pit").unwrap();
        let ice = HAZARDS.iter().find(|h| h.name == "Icicles").unwrap();
        for _ in 0..200 {
            let s = pit.roll(&mut rng, 4);
            assert!(s.damage >= 2 * s.effects && s.piercing == 0);
            let s = ice.roll(&mut rng, 3);
            assert_eq!(s.piercing, s.effects);
        }
    }
}
