//! Weather and terrain (6.3.0), in the app's own words with the page to
//! read more on.

use crate::needs::Climate;

/// The GM's Toolkit has no items, so it isn't in `sourcebooks`.
pub const TOOLKIT: i64 = 100;
const CORE: i64 = 1;
const ATOM: i64 = 5;
const ROYAL_FLUSH: i64 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weather {
    /// Saved with a journey: never change these.
    pub key: &'static str,
    pub name: &'static str,
    pub text: &'static str,
    /// What it makes of the temperature, if anything.
    pub climate: Option<Climate>,
    pub book: i64,
    pub page: i64,
}

const fn w(key: &'static str, name: &'static str, climate: Option<Climate>, book: i64, page: i64, text: &'static str) -> Weather {
    Weather { key, name, text, climate, book, page }
}

pub const WEATHER: &[Weather] = &[
    w("dark", "Poor light", None, CORE, 38, "+1 to +3 difficulty on sight PER tests and every ranged attack, by how dark it is."),
    w("fog", "Mist and fog", None, CORE, 38, "+1 difficulty on sight PER tests and ranged attacks against anything at Medium range or farther."),
    w("rain", "Rain", None, CORE, 38, "+1 or +2 difficulty on attacks with energy weapons and on Survival tests."),
    w("radstorm", "Radstorm", None, CORE, 38, "Anyone without shelter takes 2 CD Radiation damage at the start of each turn."),
    w("freeze", "Flash freeze", Some(Climate::SevereCold), ATOM, 27, "+1 to +3 difficulty on END tests, by how long they've been out in it."),
    w("snow", "Snow on the ground", Some(Climate::Cold), ATOM, 27, "+1 to +3 difficulty to spot or avoid dangerous things under it, by how deep it is."),
    w("ice", "Icy ground", Some(Climate::Cold), ATOM, 27, "Sprint takes AGI + Athletics, difficulty 1 to 3. Failing: no movement, prone, and stunned until their next turn."),
    w("blizzard", "Blizzard", Some(Climate::Cold), ATOM, 27, "+1 to +3 difficulty on sight PER tests and on attacks at Medium range or farther."),
    w("radizzard", "Rad-izzard", Some(Climate::Cold), ATOM, 27, "Without shelter, at the start of each turn: END + Survival, difficulty 1 to 3, or 1 Fatigue and 2 CD Vicious Radiation damage."),
    w("rainfall", "Refreshing rain", None, ROYAL_FLUSH, 24, "Clean water: with something to catch it in, 2+2 CD bottles of Purified Water."),
    w("extreme", "Heat wave or flash freeze", Some(Climate::Hot), ROYAL_FLUSH, 24, "Heat by day, cold by night: +1 difficulty on END tests while out in it, and +1 more for each further hour."),
    w("haze", "Heat haze", Some(Climate::Hot), ROYAL_FLUSH, 24, "+2 difficulty on sight PER tests and on attacks at Extreme range or farther."),
    w("flood", "Flash flood", None, ROYAL_FLUSH, 24, "Out in it, at the start of each turn: STR + Athletics, difficulty 3, or fall prone. Still prone a turn later: END + Survival, difficulty 2, or be swept 2 zones along and take 3 CD Breaking Physical damage."),
    w("dust", "Dust storm", None, ROYAL_FLUSH, 24, "+2 difficulty on sight PER tests, on attacks at Medium range or farther, and on END tests that depend on breathing. An Effect on the roll for how long it lasts makes it a rad-dust storm."),
    w("raddust", "Rad-dust storm", None, ROYAL_FLUSH, 24, "As a dust storm, and at the start of each turn out in it: END + Survival, difficulty 3, or 5 CD Vicious, Persistent Radiation damage."),
];

pub fn weather(key: &str) -> Option<&'static Weather> {
    WEATHER.iter().find(|x| x.key == key)
}

/// How fast the ground lets them go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Going {
    Open,
    #[default]
    Normal,
    Rough,
    Hard,
}

impl Going {
    pub const ALL: [Going; 4] = [Going::Open, Going::Normal, Going::Rough, Going::Hard];

    pub fn label(self) -> &'static str {
        match self {
            Going::Open => "open (x1 1/2)",
            Going::Normal => "normal",
            Going::Rough => "rough (x3/4)",
            Going::Hard => "hard (x1/2)",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Going::Open => "roads, well-used paths, cleared and settled land",
            Going::Normal => "fields, plains, desert, most ruins",
            Going::Rough => "forest, shallow bog, rubble, thick undergrowth",
            Going::Hard => "deep bog, steep slopes, mountains, water without a boat",
        }
    }

    /// Quarters of normal speed.
    pub fn quarters(self) -> i64 {
        match self {
            Going::Open => 6,
            Going::Normal => 4,
            Going::Rough => 3,
            Going::Hard => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terrain {
    pub name: &'static str,
    pub going: &'static str,
    pub sight: &'static str,
    pub combat: &'static str,
    /// Something that can go wrong there.
    pub peril: &'static str,
    pub page: i64,
}

pub const TERRAIN: &[Terrain] = &[
    Terrain {
        name: "Forest",
        going: "Rough, or normal along a trail.",
        sight: "+1 difficulty on PER tests to spot danger.",
        combat: "Many small zones. Trees give 2 CD cover, undergrowth costs 1 AP to cross, fallen trees are obstacles, and it can be dim under the leaves: +1 difficulty on PER tests and ranged attacks.",
        peril: "Fire: dry growth can catch from an energy weapon. 3 CD Persistent Energy to anyone in a burning zone at the start of their turn; it spreads to a zone next to it each turn. After a full round, the zones around it fill with smoke: like fog, and 2 CD Poison.",
        page: 10,
    },
    Terrain {
        name: "Marsh",
        going: "Rough in shallow bog and growth, hard in deep bog.",
        sight: "Often misty: +1 difficulty on PER tests to spot danger.",
        combat: "Many small zones of firm ground. Hedges give 1 CD cover; crossing costs 1 AP, 2 in shallow bog, 3 in deep. The water does 1 CD Radiation to a leg for each minute of wading.",
        peril: "Quicksand: PER + Survival, difficulty 1, to see it, with no chance in a hurry. STR + Athletics, difficulty 3, as a major action to keep from sinking, and 2 AP to climb out. After three failures in a row they go under.",
        page: 11,
    },
    Terrain {
        name: "Hills",
        going: "Gentle ones make no difference. Steep ones are hard going up, rough coming down.",
        sight: "From the top: -1 difficulty on PER tests.",
        combat: "One zone for the top and two or more around it; 2 or 3 AP up a steep slope. Falling prone on a slope means sliding down it: 3 CD Stun Physical.",
        peril: "",
        page: 11,
    },
    Terrain {
        name: "Mountains",
        going: "Rough and hard, with places nobody gets past without climbing gear.",
        sight: "",
        combat: "2 or 3 AP up a slope or cliff and 1 or 2 down, 1 AP over rubble; chasms and sheer cliffs can't be crossed.",
        peril: "Avalanche: PER + Survival, difficulty 2, to notice in time; late, the way out is +1. STR or AGI + Athletics, difficulty 1: failing means 10 CD Vicious Physical and being buried; passing, 4 CD Physical (2 CD less for each AP) and STR + Athletics to get free, difficulty the Effects rolled. High up, thin air costs 1 Fatigue for each hour of travel.",
        page: 11,
    },
    Terrain {
        name: "Desert",
        going: "Normal; rough over broken, rocky ground. Dunes are like hills.",
        sight: "Clear, though heat haze hides what's far off.",
        combat: "Large zones, with smaller ones for dunes and rocks.",
        peril: "Sandstorm: nothing to be seen or heard past Close range, and 2 CD Spread, Piercing 1 Physical at the start of each round without shelter. It usually ends with the scene. Water is hard to find.",
        page: 12,
    },
    Terrain {
        name: "Plains",
        going: "Normal; rough through crops, tall grass and bushes.",
        sight: "",
        combat: "Growth gives 1 CD cover and makes Sneak tests 1 easier. A ditch gives 2 CD against anyone outside it and costs 1 AP to climb out of; fences and hedges cost 1 AP.",
        peril: "",
        page: 13,
    },
    Terrain {
        name: "Water",
        going: "Hard, without a boat. They tire after half their END in hours, plus 1.",
        sight: "+2 difficulty on PER tests under water.",
        combat: "1 AP to cross, 2 in a strong current. Being under gives 2 CD cover from ranged attacks, and a complication can mean 1 Radiation.",
        peril: "Radiation: 1 CD Persistent for each full half hour in it, rolled together at the end.",
        page: 13,
    },
    Terrain {
        name: "Ruins",
        going: "Normal; open on good road, rough through collapsed streets and wrecks.",
        sight: "Poor in the street, better from a tall building: -1 difficulty on PER tests at the top.",
        combat: "2 or 3 CD cover almost everywhere.",
        peril: "Wrecked cars: a complication or a blast can set one off a round later, for 8 CD Radioactive Energy to the zone. AGI + Athletics, difficulty 2, halves it. Floors give way and walls come down.",
        page: 14,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_one_of_a_kind() {
        let mut keys: Vec<_> = WEATHER.iter().map(|w| w.key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), WEATHER.len());
        assert_eq!(weather("dust").unwrap().page, 24);
    }
}
