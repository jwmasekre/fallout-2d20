//! Journeys (6.3.0). Three books have their own way to make one:
//! - the GM's Toolkit (p. 9, 15-17): a PER + Survival test for each day, and
//!   hours worked out from the ground and the slowest walker;
//! - Winter of Atom (p. 29-34): one END + Survival test, made easier or
//!   harder by the answers to five questions and by the pace;
//! - Royal Flush (p. 25-27): the same with its own list of circumstances,
//!   and being lost means starting over from the middle of nowhere.

use crate::weather::Going;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Method {
    #[default]
    Toolkit,
    Winter,
    Mojave,
}

impl Method {
    pub const ALL: [Method; 3] = [Method::Toolkit, Method::Winter, Method::Mojave];

    pub fn label(self) -> &'static str {
        match self {
            Method::Toolkit => "day by day",
            Method::Winter => "winter",
            Method::Mojave => "desert",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Method::Toolkit => "the GM's Toolkit: a PER + Survival test for each day on the road",
            Method::Winter => "Winter of Atom: one END + Survival test for the whole way",
            Method::Mojave => "Royal Flush: one END + Survival test for the whole way, with the desert's own troubles",
        }
    }

    /// (book, page)
    pub fn page(self) -> (i64, i64) {
        match self {
            Method::Toolkit => (crate::weather::TOOLKIT, 15),
            Method::Winter => (5, 29),
            Method::Mojave => (7, 25),
        }
    }

    /// The encounter table for a complication on the navigation test.
    pub fn trouble(self) -> Option<&'static str> {
        match self {
            Method::Toolkit => None,
            Method::Winter => Some("woa_journey"),
            Method::Mojave => Some("rf_journey"),
        }
    }

    /// The encounter table for whoever they run into.
    pub fn encounters(self) -> &'static str {
        match self {
            Method::Toolkit => "tk_type",
            Method::Winter => "woa_random",
            Method::Mojave => "rf_deck",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Pace {
    Cautious,
    #[default]
    Normal,
    Hurried,
}

impl Pace {
    pub const ALL: [Pace; 3] = [Pace::Cautious, Pace::Normal, Pace::Hurried];

    pub fn label(self) -> &'static str {
        match self {
            Pace::Cautious => "cautious",
            Pace::Normal => "normal",
            Pace::Hurried => "hurried",
        }
    }
}

/// What there is to steer by (the Toolkit, p. 16); the difficulty is the
/// place in the list plus one.
pub const GUIDES: [(&str, &str); 5] = [
    ("a clear trail", "a road, a river or a game trail that goes the right way"),
    ("large landmarks", "seen from far off"),
    ("small landmarks", "from one to the next"),
    ("a known direction", "southwest, and a way to tell where that is"),
    ("a gut feeling", "may be rolled with LCK + Survival instead"),
];

/// How well they know the way: (label, difficulty).
pub const KNOWN: [(&str, i64); 5] = [
    ("been there often", -2),
    ("been there once, or a good map", -1),
    ("vague directions", 0),
    ("heard of it from someone reliable", 1),
    ("only a rumor", 2),
];

/// (key, question, difficulty when ticked)
pub type Factor = (&'static str, &'static str, i64);

/// Winter of Atom p. 30: each thing that isn't so is +1.
pub const WINTER: [Factor; 5] = [
    ("w_route", "no established route between settlements", 1),
    ("w_strange", "they don't know the area", 1),
    ("w_unfriendly", "no friendly faction holds it", 1),
    ("w_directions", "no good directions or landmarks", 1),
    ("w_obstacles", "obstacles that can't be avoided", 1),
];

/// Royal Flush p. 25.
pub const MOJAVE: [Factor; 8] = [
    ("m_strange", "nobody knows the area or the destination", 1),
    ("m_terrain", "difficult terrain in the way", 1),
    ("m_hostile", "a hostile faction holds it", 1),
    ("m_far", "over a day's travel away", 1),
    ("m_bare", "no landmarks to know it by", 1),
    ("m_been", "one of them has been there", -1),
    ("m_road", "a road or path goes there", -1),
    ("m_famous", "it's well known, or has notable landmarks", -1),
];

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Leg {
    pub going: Going,
    pub miles: i64,
}

impl Default for Leg {
    fn default() -> Leg {
        Leg { going: Going::Normal, miles: 10 }
    }
}

/// Miles an hour on foot by the slowest one's AGI (under 4 as 4-5).
pub fn walking_mph(agility: i64) -> i64 {
    match agility {
        i64::MIN..=5 => 2,
        6..=8 => 3,
        _ => 4,
    }
}

/// Hours a day they can walk before it costs Fatigue.
pub fn walking_hours(endurance: i64) -> i64 {
    endurance.max(1) + 2
}

/// Who's walking, or what they're riding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Travelers {
    pub mph: i64,
    /// Hours a day without tiring; `None` in a vehicle.
    pub hours: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Journey {
    pub to: String,
    pub method: Method,
    pub legs: Vec<Leg>,
    pub pace: Pace,
    /// Into `GUIDES` and `KNOWN`.
    pub guide: usize,
    pub known: usize,
    /// Ticked `WINTER` and `MOJAVE` factors.
    pub factors: Vec<String>,
    /// More difficulty: fog, darkness, terrain that hides the way.
    pub sight: i64,
    pub navigator: Option<String>,
    pub helpers: Vec<String>,
    /// One of the party's vehicles instead of walking.
    pub vehicle: Option<String>,
    /// The hours the GM gives the journey, whatever the miles say.
    pub set_hours: Option<i64>,
    /// Hours on the move each day; 0: as long as they can without tiring.
    pub day_hours: i64,
    /// Failed tests since the last good one.
    pub lost: i64,
    /// Difficulty off the next test.
    pub eased: i64,
    /// An ideal campsite was found: difficulty off making camp.
    pub good_site: i64,
    /// Minutes of the way behind them, and on the road altogether.
    pub done: i64,
    pub spent: i64,
    pub days: i64,
    pub arrived: bool,
    /// Weather there now, and the hours it has left (0: until it's changed).
    pub weather: Option<(String, i64)>,
    pub log: Vec<String>,
}

/// What a test came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stage {
    /// Minutes on the road.
    pub minutes: i64,
    /// Miles nearer.
    pub miles: i64,
    /// For pressing on: too fast, or too long.
    pub fatigue: i64,
    pub arrived: bool,
}

/// The AP spends the app keeps track of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Spends {
    /// The Toolkit: half the time for this part.
    pub fast: bool,
    /// Half as long again, for complications.
    pub slower: u32,
    /// Difficulty off the next test and off the camp.
    pub guidance: i64,
    pub site: i64,
}

impl Journey {
    pub fn new(to: &str, method: Method) -> Journey {
        Journey { to: to.into(), method, legs: vec![Leg::default()], guide: 1, known: 2, ..Default::default() }
    }

    pub fn miles(&self) -> i64 {
        self.legs.iter().map(|l| l.miles).sum()
    }

    /// Any of it off the easy ground (a vehicle burns more fuel).
    pub fn rough(&self) -> bool {
        self.legs.iter().any(|l| matches!(l.going, Going::Rough | Going::Hard))
    }

    /// The way at a normal pace, in minutes.
    pub fn base_minutes(&self, who: Travelers) -> i64 {
        if let Some(h) = self.set_hours {
            return h.max(1) * 60;
        }
        self.legs.iter().map(|l| (l.miles * 60 * 4) / (who.mph.max(1) * l.going.quarters())).sum::<i64>().max(1)
    }

    /// The whole way at their pace, in minutes.
    pub fn minutes(&self, who: Travelers) -> i64 {
        let base = self.base_minutes(who);
        match (self.pace, self.method) {
            (Pace::Hurried, _) => (base / 2).max(1),
            (Pace::Cautious, Method::Winter | Method::Mojave) => base * 2,
            _ => base,
        }
    }

    pub fn left(&self, who: Travelers) -> i64 {
        (self.minutes(who) - self.done).max(0)
    }

    /// Hours on the move each day.
    pub fn hours_a_day(&self, who: Travelers) -> i64 {
        match (self.day_hours, who.hours) {
            (0, Some(h)) => h,
            (0, None) => 12,
            (n, _) => n,
        }
    }

    pub fn ticked(&self, key: &str) -> bool {
        self.factors.iter().any(|f| f == key)
    }

    pub fn factors(&self) -> &'static [Factor] {
        match self.method {
            Method::Toolkit => &[],
            Method::Winter => &WINTER,
            Method::Mojave => &MOJAVE,
        }
    }

    /// The difficulty, with what makes it up.
    pub fn difficulty(&self, who: Travelers) -> (i64, Vec<(String, i64)>) {
        let mut parts: Vec<(String, i64)> = Vec::new();
        let mut add = |what: &str, n: i64| {
            if n != 0 {
                parts.push((what.to_string(), n));
            }
        };
        let total = match self.method {
            Method::Toolkit => {
                let guide = self.guide.min(4);
                let known = KNOWN[self.known.min(4)];
                add(GUIDES[guide].0, guide as i64 + 1);
                add(known.0, known.1);
                add("poor visibility", self.sight);
                add("lost", self.lost);
                add("guidance", -self.eased);
                (guide as i64 + 1 + known.1 + self.sight + self.lost - self.eased).max(0)
            }
            Method::Winter | Method::Mojave => {
                let mut base = 0;
                for (key, what, n) in self.factors() {
                    if self.ticked(key) {
                        add(what, *n);
                        base += n;
                    }
                }
                // Winter of Atom: past the first 24 hours, +1 for each 24 more
                let days = (self.base_minutes(who) - 1) / (24 * 60);
                if self.method == Method::Winter && days > 0 {
                    add("a long way", days);
                    base += days;
                }
                add("poor visibility", self.sight);
                let pace = match self.pace {
                    Pace::Cautious => -2,
                    Pace::Normal => -1,
                    Pace::Hurried => 0,
                };
                // the circumstances stay within 0 to 5 before the pace
                let base = (base + self.sight).clamp(0, 5);
                add(&format!("{} pace", self.pace.label()), pace);
                add("a plan, or finding the way again", -self.eased);
                (base + pace - self.eased).clamp(0, 5)
            }
        };
        (total, parts)
    }

    /// A die at or over this is a complication; 21: there are none.
    pub fn complication(&self) -> u32 {
        match (self.method, self.pace) {
            (Method::Toolkit, _) => 20,
            (_, Pace::Cautious) => 21,
            (_, Pace::Normal) => 19,
            (_, Pace::Hurried) => 17,
        }
    }

    /// Fatigue for a day like this: an hour at double speed is free, and so
    /// are END + 2 hours of walking.
    fn day_fatigue(&self, minutes: i64, who: Travelers) -> i64 {
        let Some(free) = who.hours else { return 0 };
        let hours = (minutes + 59) / 60;
        let long = (hours - free).max(0);
        let fast = if self.pace == Pace::Hurried && self.method == Method::Toolkit { (hours - 1).max(0) } else { 0 };
        long + fast
    }

    /// The navigation test is made: one day's worth with the Toolkit, the
    /// whole way with the others.
    pub fn resolve(&mut self, passed: bool, spends: Spends, who: Travelers) -> Stage {
        let left = self.left(who);
        let was = self.done;
        let mut stage = match self.method {
            Method::Toolkit => {
                let day = self.hours_a_day(who) * 60;
                self.days += 1;
                if passed {
                    // how far a day gets them, in minutes of the way
                    let gain = day * if spends.fast { 2 } else { 1 } * 2 / (2 + i64::from(spends.slower));
                    let gain = gain.max(1);
                    let goes = gain.min(left);
                    let minutes = (day * goes + gain - 1) / gain;
                    self.done += goes;
                    Stage { minutes, arrived: goes == left, ..Default::default() }
                } else {
                    Stage { minutes: day, ..Default::default() }
                }
            }
            Method::Winter | Method::Mojave => {
                self.days += (left + 24 * 60 - 1) / (24 * 60);
                match (passed, self.method) {
                    (true, _) => {
                        self.done += left;
                        Stage { minutes: left, arrived: true, ..Default::default() }
                    }
                    // halfway through, and somewhere else
                    (false, Method::Mojave) => Stage { minutes: left / 2, ..Default::default() },
                    (false, _) => Stage { minutes: left, ..Default::default() },
                }
            }
        };
        let whole = self.minutes(who).max(1);
        let gone = if stage.arrived { whole } else { self.done };
        // nearer by this much, counted from the start so nothing is lost to rounding
        stage.miles = if passed { self.miles() * gone / whole - self.miles() * was / whole } else { 0 };
        stage.fatigue = if self.method == Method::Toolkit { self.day_fatigue(stage.minutes, who) } else { 0 };
        self.spent += stage.minutes;
        self.eased = spends.guidance;
        self.good_site = spends.site;
        if passed {
            self.lost = 0;
            self.arrived = stage.arrived;
        } else {
            self.lost += 1;
            // Winter of Atom: the next try is 2 easier
            if self.method == Method::Winter {
                self.eased += 2;
            }
        }
        stage
    }

    /// The weather goes on for a while and clears up.
    pub fn weather_passes(&mut self, minutes: i64) {
        if let Some((_, hours)) = self.weather.as_mut().filter(|(_, h)| *h > 0) {
            *hours -= (minutes + 59) / 60;
            if *hours <= 0 {
                self.weather = None;
            }
        }
    }
}

/// What AP does on the road: (name, cost, what it does). A `+` cost can be
/// paid more than once.
pub fn ap_spends(method: Method) -> &'static [(&'static str, &'static str, &'static str)] {
    match method {
        Method::Toolkit => &[
            ("good progress", "2", "half the time"),
            ("uneventful", "1+", "one encounter die less, for each AP"),
            ("discovery", "2", "something useful a little way off"),
            ("guidance", "2", "the next navigation test is 1 easier"),
            ("a place to stop", "2", "good shelter or a good view, for a camp"),
        ],
        _ => &[
            ("a good campsite", "1+", "making camp is 1 easier for each AP (never under 1)"),
            ("a clever plan", "2+", "the next navigation test is 1 easier for every 2 AP"),
            ("a lucky break", "3", "avoid an encounter from a complication"),
            ("treasure from trash", "3", "somewhere to scavenge"),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALK: Travelers = Travelers { mph: 3, hours: Some(8) };

    fn way(method: Method, legs: &[(Going, i64)]) -> Journey {
        Journey { legs: legs.iter().map(|(going, miles)| Leg { going: *going, miles: *miles }).collect(), ..Journey::new("there", method) }
    }

    #[test]
    fn how_long_it_takes() {
        assert_eq!([4, 5, 6, 8, 9, 12].map(walking_mph), [2, 2, 3, 3, 4, 4]);
        // 9 miles at 4 1/2, 3, 2 1/4 and 1 1/2 miles an hour
        let j = way(Method::Toolkit, &[(Going::Open, 9), (Going::Normal, 9), (Going::Rough, 9), (Going::Hard, 9)]);
        assert_eq!(j.base_minutes(WALK), 120 + 180 + 240 + 360);
        let mut j = way(Method::Mojave, &[(Going::Normal, 30)]);
        assert_eq!(j.minutes(WALK), 600);
        j.pace = Pace::Cautious;
        assert_eq!((j.minutes(WALK), j.complication()), (1200, 21));
        j.pace = Pace::Hurried;
        assert_eq!((j.minutes(WALK), j.complication()), (300, 17));
        j.set_hours = Some(18);
        assert_eq!(j.minutes(WALK), 540);
    }

    #[test]
    fn day_by_day() {
        // 48 miles: two days of 8 hours
        let mut j = way(Method::Toolkit, &[(Going::Normal, 48)]);
        assert_eq!(j.difficulty(WALK).0, 2);
        let s = j.resolve(false, Spends::default(), WALK);
        assert_eq!((s.minutes, s.miles, s.arrived, j.done), (480, 0, false, 0));
        assert_eq!(j.difficulty(WALK).0, 3, "lost: harder to find the way");
        let s = j.resolve(true, Spends { guidance: 1, ..Default::default() }, WALK);
        assert_eq!((s.minutes, s.miles, s.arrived), (480, 24, false));
        assert_eq!(j.difficulty(WALK).0, 1, "found it again, with guidance");
        // half the time for the rest
        let s = j.resolve(true, Spends { fast: true, ..Default::default() }, WALK);
        assert_eq!((s.minutes, s.arrived, j.spent, j.days), (240, true, 1200, 3));
    }

    #[test]
    fn setbacks_and_hurry() {
        let mut j = way(Method::Toolkit, &[(Going::Normal, 48)]);
        // half as long again: two thirds of a day's way
        j.resolve(true, Spends { slower: 1, ..Default::default() }, WALK);
        assert_eq!(j.done, 320);
        let mut j = way(Method::Toolkit, &[(Going::Normal, 48)]);
        j.pace = Pace::Hurried;
        j.day_hours = 10;
        // 16 hours' way in 8: seven hours too fast, none too long
        let s = j.resolve(true, Spends::default(), WALK);
        assert_eq!((s.minutes, s.fatigue, s.arrived), (480, 7, true));
        let car = Travelers { mph: 50, hours: None };
        let mut j = way(Method::Toolkit, &[(Going::Normal, 100)]);
        assert_eq!(j.resolve(true, Spends::default(), car), Stage { minutes: 120, miles: 100, fatigue: 0, arrived: true });
    }

    #[test]
    fn one_test_for_the_whole_way() {
        let mut j = way(Method::Winter, &[(Going::Normal, 30)]);
        j.factors = ["w_route", "w_strange", "w_directions"].map(String::from).to_vec();
        assert_eq!(j.difficulty(WALK).0, 2);
        let s = j.resolve(false, Spends::default(), WALK);
        assert_eq!((s.minutes, s.arrived), (600, false));
        assert_eq!(j.difficulty(WALK).0, 0, "2 easier after getting lost");
        assert!(j.resolve(true, Spends::default(), WALK).arrived);
        let mut j = way(Method::Mojave, &[(Going::Normal, 30)]);
        j.factors = ["m_famous", "m_road", "m_been"].map(String::from).to_vec();
        assert_eq!(j.difficulty(WALK).0, 0, "never under 0");
        assert_eq!(j.resolve(false, Spends::default(), WALK).minutes, 300, "lost halfway");
        // two days and a bit
        let mut j = way(Method::Winter, &[]);
        j.set_hours = Some(50);
        assert_eq!(j.difficulty(WALK).0, 1);
    }

    #[test]
    fn weather_clears_up() {
        let mut j = Journey { weather: Some(("dust".into(), 3)), ..Default::default() };
        j.weather_passes(120);
        assert_eq!(j.weather, Some(("dust".into(), 1)));
        j.weather_passes(30);
        assert_eq!(j.weather, None);
    }
}
