//! Reputation with factions and places (4.4.0): GM's Toolkit p. 6-8,
//! Settler's Guide p. 100-112, Winter of Atom p. 38-39. The party has a rank;
//! a character can have their own instead.

use crate::settlement::REPUTATION;

const TOOLKIT: i64 = 100;
const SETTLERS: i64 = 3;
const ATOM: i64 = 5;
const VEGAS: i64 = 6;
const FLUSH: i64 = 7;

/// What a rank means with any faction (Toolkit p. 7).
pub const FACTION_RANKS: [&str; 6] = [
    "attacks on sight or sells you out; no trade, and they may take what you have",
    "wary: helps only for a real windfall, overcharges, and gives no shelter",
    "expects fair payment; helps if there's something in it for them",
    "open to trade and simple favors that suit their goals",
    "reliable: trades readily, sometimes rare gear or a discount, and comes when asked",
    "trusts you completely: gear and shelter, sometimes for free, and they'll ask you for help too",
];

/// What a rank means in a settlement (Winter of Atom p. 38).
pub const PLACE_RANKS: [&str; 6] = [
    "keeps you out, and the guards may attack",
    "unfair prices, closed mouths, and maybe no bed for the night",
    "nothing special either way: they'll trade and shelter you if there's some to spare",
    "you're known and greeted: trade, news, work, and cheap or free shelter",
    "discounts, loans and the good stock, and they'll try to keep you safe",
    "family: gifts for the road, and they'd come out to rescue you",
];

/// The questions for any faction (Toolkit p. 7-8).
const GOOD: &[&str] = &["met their goals in the quest", "kept to their rules", "killed an enemy of theirs", "did a job of theirs for free", "gave them gear or supplies"];
const BAD: &[&str] = &[
    "failed the quest",
    "went against their beliefs",
    "sided with their enemies",
    "killed one of theirs, or let it happen",
    "armed or supplied their enemies",
    "stole from them",
    "ignored a promise to them",
];

/// For settlements (Winter of Atom p. 39-40).
const PLACE_GOOD: &[&str] = &["finished a quest that helped them", "did odd jobs there", "saved them from a threat", "spent time there making friends"];
const PLACE_BAD: &[&str] = &["failed them in a quest", "lied, cheated or stole there", "attacked people there", "botched an odd job"];

/// A faction or settlement from the books.
#[derive(Debug)]
pub struct Known {
    pub key: &'static str,
    pub name: &'static str,
    pub place: bool,
    pub start: i32,
    /// A die at or over this is a complication in its reputation tests.
    pub complication: u32,
    pub good: &'static [&'static str],
    pub bad: &'static [&'static str],
    /// What each rank means with them; the general ones when there's none.
    pub ranks: Option<[&'static str; 6]>,
    pub book: i64,
    pub page: i64,
    pub note: &'static str,
    /// How the book rates a place: outlook, defenses, water.
    pub ratings: Option<[i32; 3]>,
}

const fn faction(key: &'static str, name: &'static str, start: i32, book: i64, page: i64, note: &'static str) -> Known {
    Known { key, name, place: false, start, complication: 20, good: GOOD, bad: BAD, ranks: None, book, page, note, ratings: None }
}

const fn place(key: &'static str, name: &'static str, start: i32, book: i64, page: i64) -> Known {
    Known { key, name, place: true, start, complication: 20, good: PLACE_GOOD, bad: PLACE_BAD, ranks: None, book, page, note: "", ratings: None }
}

const fn rated(outlook: i32, defenses: i32, water: i32, mut k: Known) -> Known {
    k.ratings = Some([outlook, defenses, water]);
    k
}

/// What a place is like, from 0 to 5 (Royal Flush p. 48): (what, a word for
/// each, what 0 means).
pub const RATINGS: [(&str, [&str; 6], &str); 3] = [
    ("outlook", ["falling apart", "very grim", "somewhat grim", "satisfied", "somewhat happy", "very happy"], "hostile to outsiders and to each other: the place may not last"),
    ("defenses", ["none", "very weak", "somewhat weak", "moderate", "somewhat strong", "very strong"], "helpless against any threat"),
    ("water", ["none", "scarce", "limited", "just enough", "stocked", "plentiful"], "people leave, or die"),
];

pub static KNOWN: [Known; 57] = [
    Known {
        good: &[
            "completed a quest for the Brotherhood",
            "obeyed a superior",
            "respected the Chain That Binds",
            "preserved pre-War technology",
            "handed over pre-War technology",
            "handed over scientific knowledge",
            "killed mutated creatures",
            "killed synths",
        ],
        bad: &[
            "failed a goal the Brotherhood set",
            "disobeyed or disrespected an officer",
            "destroyed pre-War technology",
            "shared technology or science with people who could abuse it",
            "spared mutants or synths",
        ],
        ranks: Some([
            "attacks on sight with everything it has, and takes your technology by force; Speech tests are 3 harder",
            "doesn't trust you with technology, and may turn down talks or help",
            "indifferent, and less friendly than most: you've proved nothing yet",
            "hears you out, and may deal or share information when it suits its creed",
            "sells supplies, armor and weapons at a fair price, and may offer membership",
            "one of their own: promotion, ready access to arms and technology, and soldiers who'd die for you",
        ]),
        ..faction("brotherhood", "Brotherhood of Steel", 1, SETTLERS, 100, "")
    },
    Known {
        good: &[
            "completed a quest for the church",
            "sought Division through radiation",
            "received a vision or message",
            "defended the church",
            "gave the church time or donations",
        ],
        bad: &[
            "cleaned up radiation or got rid of a radioactive device",
            "cured someone's radiation poisoning",
            "were greedy or materialistic",
            "refused a confessor's or mother's commandment",
        ],
        ranks: Some([
            "a threat to the faith: they'll try to Divide you with gamma guns",
            "doubts why you're there; converting, or being irradiated, may be the price of staying",
            "warm, welcoming and a bit pushy: they want converts",
            "greets you by name and treats you as one of the flock; some churches ask for a rite first",
            "shares what it has in hard times, but won't risk lives for your own goals",
            "sees you as chosen by Atom, and will risk lives for what you share",
        ]),
        ..faction("children_of_atom", "Children of Atom", 1, SETTLERS, 103, "a Child of Atom character in Winter of Atom starts at 2 with the Last Son's sect (p. 25)")
    },
    Known {
        complication: 18,
        good: &[
            "completed a quest for the Institute",
            "brought back a runaway synth",
            "helped finish one of its projects",
            "brought it valuable technology",
            "dealt the Brotherhood a real defeat",
            "dealt the Railroad a real defeat",
        ],
        bad: &["helped the Railroad free a synth", "let the Brotherhood have technology it wanted", "sabotaged one of its operations", "gave away its secrets"],
        ranks: Some([
            "sends old synths in waves, or a courser",
            "its informants watch you, and anything it once lent you is gone",
            "looks down on you as on all the surface, from the shadows",
            "a short contract that suits the Institute, and little said",
            "equipment, backup and sometimes Gen 3 synths, but only on its missions",
            "taken in as an operative or scientist, with a home and its synths behind you",
        ]),
        ..faction("institute", "The Institute", 1, SETTLERS, 105, "its motives are hard to read: an 18 or more is a complication, and each one costs a rank whatever the balance")
    },
    Known {
        good: &[
            "completed a quest for the Minutemen",
            "rescued Minutemen or people they protect",
            "gave to people who can't help themselves",
            "dealt the Gunners a real defeat",
            "turned down the Minutemen's payment",
            "gave or repaired weapons and armor for them",
        ],
        bad: &[
            "stole from a settlement, caravan or camp",
            "harmed settlers or traders",
            "sided with raiders, super mutants, Gunners or the like",
            "left the defenseless unprotected",
        ],
        ranks: Some([
            "won't always attack, but wants you gone from the places it protects",
            "short with you: stay out of the way unless you'll help",
            "friendly and helpful as a duty; defends you for free, but won't attack for you",
            "supplies, news and help in a fight, and maybe an offer to join",
            "fights beside you and commits real resources when it's for the greater good",
            "would move its posts to defend a settlement you choose, and some would die for it",
        ]),
        ..faction("minutemen", "Commonwealth Minutemen", 1, SETTLERS, 107, "")
    },
    Known {
        good: &[
            "completed a quest for the NCR",
            "promoted democracy and liberty",
            "dealt an enemy of the NCR a real defeat",
            "turned down the NCR's payment",
            "protected its caravans or settlements",
            "talked a settlement into joining",
        ],
        bad: &[
            "failed a quest for the NCR",
            "harmed the republic or worked with an enemy",
            "enslaved others",
            "gambled",
            "sold or bought sex",
            "carried weapons openly",
            "were drunk or high in public",
        ],
        ranks: Some([
            "wanted: a bounty, soldiers who try to capture you, and no promise of a fair trial",
            "uneasy about what it has heard of you",
            "welcomes anyone who keeps the peace and trades honestly",
            "local leaders do simple favors and seek you out",
            "its leaders listen, and the army sometimes protects you",
            "doors are open: provisions, gear and troops, and it will ask for your help in turn",
        ]),
        ..faction("ncr", "New California Republic", 1, SETTLERS, 109, "these are for its leaders; a caravan company or the army can have a reputation of its own")
    },
    Known {
        good: &[
            "completed a quest for the Railroad",
            "helped a synth escape the Institute",
            "treated synths as people",
            "sheltered or helped its agents",
            "dealt the Institute a real defeat",
            "gave it weapons, armor or ammo",
        ],
        bad: &[
            "returned a synth to the Institute",
            "enslaved others",
            "showed bigotry toward synths",
            "dealt the Railroad a real defeat",
            "exposed an agent, or got one killed",
        ],
        ranks: Some([
            "its agents try to kill you, quickly and quietly",
            "keeps tabs on you and may sabotage quests that get in its way",
            "you barely know it exists, and it likes that",
            "a \"tourist\": you run errands and pass on news, and can't expect much back",
            "let into its bases, maybe as an agent, with runners and safehouses to call on",
            "everything it can muster, its best agents included, for a quest that fits its goals",
        ]),
        ..faction("railroad", "The Railroad", 1, SETTLERS, 111, "")
    },
    faction("legion", "Caesar's Legion", 0, SETTLERS, 102, "the book says characters can't ally with it: the Legion only takes slaves"),
    faction("enclave", "The Enclave", 1, SETTLERS, 104, "it sees everyone else as inferior: the book suggests any reputation here is a trick, if the group is fine with that"),
    Known {
        good: &["helped the helpless", "treated the wounded", "got people to work together", "completed a quest for them", "gave them medicine or supplies"],
        ..faction("followers", "Followers of the Apocalypse", 1, FLUSH, 58, "")
    },
    faction("wrights", "The Wrights", 2, FLUSH, 57, "at 0 they send bounty hunters (p. 74)"),
    faction("bishops", "The Bishops", 2, FLUSH, 57, "at 0 they send bounty hunters (p. 74)"),
    faction("van_graffs", "The Van Graffs", 2, FLUSH, 58, "at 0 they send bounty hunters (p. 74)"),
    faction("mordinos", "The Mordinos", 2, FLUSH, 130, "in Silver Springs"),
    faction("mormons", "Mormons of Silver Springs", 3, FLUSH, 130, ""),
    faction("kings", "The Kings", 2, FLUSH, 203, "each side quest for them in Freeside is +1; the King sees you at 4"),
    place("diamond_city", "Diamond City", 2, ATOM, 100),
    place("goodneighbor", "Goodneighbor", 2, ATOM, 114),
    place("mirage", "Mirage", 2, ATOM, 122),
    place("big_top", "Big Top", 2, ATOM, 132),
    place("beatsville", "Beatsville", 1, ATOM, 140),
    place("mechminster", "Mechminster Abbey", 2, ATOM, 147),
    place("crater_of_atom", "Crater of Atom", 1, ATOM, 207),
    place("camp_mccarran", "Camp McCarran", 2, VEGAS, 18),
    place("hidden_valley", "Hidden Valley Bunker", 1, VEGAS, 21),
    place("ncrcf", "NCR Correctional Facility", 1, VEGAS, 23),
    place("nellis", "Nellis Air Force Base", 0, VEGAS, 26),
    place("mormon_fort", "Old Mormon Fort", 3, VEGAS, 28),
    place("red_rock", "Red Rock Canyon", 1, VEGAS, 31),
    place("fortification_hill", "Fortification Hill", 0, VEGAS, 33),
    place("goodsprings", "Goodsprings", 3, VEGAS, 35),
    place("jacobstown", "Jacobstown", 2, VEGAS, 38),
    rated(3, 4, 3, place("novac", "Novac", 2, VEGAS, 40)),
    place("primm", "Primm", 0, VEGAS, 43),
    place("vault_3", "Vault 3", 0, VEGAS, 45),
    place("vault_19", "Vault 19", 2, VEGAS, 49),
    place("vault_34", "Vault 34", 0, VEGAS, 53),
    place("black_mountain", "Black Mountain", 0, VEGAS, 55),
    place("helios_one", "HELIOS One", 2, VEGAS, 57),
    place("hoover_dam", "Hoover Dam", 1, VEGAS, 59),
    place("mojave_outpost", "Mojave Outpost", 1, VEGAS, 62),
    place("gomorrah", "Gomorrah", 2, VEGAS, 69),
    place("the_tops", "The Tops", 2, VEGAS, 71),
    place("ultra_luxe", "The Ultra-Luxe", 1, VEGAS, 73),
    place("lucky_38", "Lucky 38", 1, VEGAS, 75),
    rated(1, 1, 5, place("tahoe", "Tahoe", 2, FLUSH, 88)),
    rated(3, 3, 4, place("carson", "Carson", 2, FLUSH, 114)),
    rated(4, 2, 2, place("virginia_city", "Virginia City", 1, FLUSH, 118)),
    rated(1, 5, 1, place("hawthorne", "Hawthorne", 1, FLUSH, 144)),
    rated(4, 3, 2, Known { note: "the book prints \"Neutral (3)\"; this takes the word", ..place("gridlock", "Gridlock", 2, FLUSH, 152) }),
    rated(2, 3, 4, Known { note: "0 if they take you for Vipers", ..place("markleeville", "Markleeville", 1, FLUSH, 155) }),
    rated(3, 4, 3, place("marco", "MarCo", 2, FLUSH, 164)),
    rated(4, 2, 5, place("gateway", "Gateway", 2, FLUSH, 171)),
    rated(4, 4, 5, place("paoha", "Paoha Island", 2, FLUSH, 173)),
    rated(3, 4, 4, Known { note: "the book prints \"Stocked (5)\" and \"Satisfied (4)\"; this takes the words", ..place("arsenal", "Arsenal", 1, FLUSH, 178) }),
    rated(2, 3, 1, place("beatty", "Beatty", 2, FLUSH, 196)),
    rated(3, 5, 5, place("new_vegas", "New Vegas", 2, FLUSH, 201)),
    rated(2, 5, 3, Known { note: "Royal Flush keeps a rank with each family instead: the Bishops, Van Graffs and Wrights", ..place("new_reno", "New Reno", 2, FLUSH, 98) }),
];

pub fn known(key: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.key == key)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Standing {
    pub rank: i32,
    /// Succeeded at a cost: instead of the next test, the rank drops by 1.
    pub owes: bool,
}

/// Something done for or against them since the last test.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Deed {
    pub good: bool,
    pub what: String,
    /// A character's id; None for the whole party.
    pub who: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Faction {
    /// `Known::key`; "" for one of the GM's own.
    pub key: String,
    /// A settlement: other questions and a kinder test.
    pub place: bool,
    pub complication: u32,
    pub party: Standing,
    /// Characters with a rank of their own: (id, standing).
    pub own: Vec<(String, Standing)>,
    pub deeds: Vec<Deed>,
    /// For everyone.
    pub about: String,
    /// The GM's.
    pub notes: String,
    /// Outlook, defenses and water, when the GM keeps track of them: see
    /// `RATINGS`.
    pub ratings: Option<[i32; 3]>,
    /// Rank changes, newest first.
    pub log: Vec<String>,
}

impl Default for Faction {
    fn default() -> Faction {
        Faction {
            key: String::new(),
            place: false,
            complication: 20,
            party: Standing { rank: 1, owes: false },
            own: Vec::new(),
            deeds: Vec::new(),
            about: String::new(),
            notes: String::new(),
            ratings: None,
            log: Vec::new(),
        }
    }
}

impl Faction {
    /// One from the books, at its starting rank.
    pub fn of(k: &Known) -> Faction {
        Faction { key: k.key.into(), place: k.place, complication: k.complication, party: Standing { rank: k.start, owes: false }, ratings: k.ratings, ..Faction::default() }
    }

    /// One of the GM's own: 1 with a faction (Toolkit p. 7), 2 in a place.
    pub fn custom(place: bool) -> Faction {
        Faction { place, party: Standing { rank: if place { 2 } else { 1 }, owes: false }, ..Faction::default() }
    }

    pub fn known(&self) -> Option<&'static Known> {
        known(&self.key)
    }

    /// Changes one of the ratings, and notes it.
    pub fn rate(&mut self, which: usize, to: i32) {
        let Some(now) = self.ratings.as_mut().and_then(|r| r.get_mut(which)) else { return };
        let (from, to) = (*now, to.clamp(0, 5));
        if from != to {
            *now = to;
            let (what, words, _) = &RATINGS[which];
            self.log.insert(0, format!("{what}: {} to {}", words[from.clamp(0, 5) as usize], words[to as usize]));
        }
    }

    /// The questions worth asking: (good, bad).
    pub fn questions(&self) -> (&'static [&'static str], &'static [&'static str]) {
        match self.known() {
            Some(k) => (k.good, k.bad),
            None if self.place => (PLACE_GOOD, PLACE_BAD),
            None => (GOOD, BAD),
        }
    }

    /// Where the questions and ranks come from: (book, page).
    pub fn source(&self) -> (i64, i64) {
        match self.known() {
            Some(k) => (k.book, k.page),
            None if self.place => (ATOM, 38),
            None => (TOOLKIT, 7),
        }
    }

    pub fn meaning(&self, rank: i32) -> &'static str {
        let ranks = self.known().and_then(|k| k.ranks.as_ref()).unwrap_or(if self.place { &PLACE_RANKS } else { &FACTION_RANKS });
        ranks[rank.clamp(0, 5) as usize]
    }

    /// A character's standing: their own, or the party's.
    pub fn standing(&self, who: Option<&str>) -> &Standing {
        who.and_then(|w| self.own.iter().find(|(id, _)| id == w)).map(|(_, s)| s).unwrap_or(&self.party)
    }

    pub fn standing_mut(&mut self, who: Option<&str>) -> &mut Standing {
        match who.and_then(|w| self.own.iter().position(|(id, _)| id == w)) {
            Some(i) => &mut self.own[i].1,
            None => &mut self.party,
        }
    }

    pub fn has_own(&self, who: &str) -> bool {
        self.own.iter().any(|(id, _)| id == who)
    }

    /// Gives a character their own rank, from the party's, or takes it away.
    pub fn set_own(&mut self, who: &str, own: bool) {
        if own && !self.has_own(who) {
            self.own.push((who.into(), self.party.clone()));
        } else if !own {
            self.own.retain(|(id, _)| id != who);
        }
    }

    /// (good, bad) that count for the party, or for a character with their
    /// own rank: what everyone did and what they did. What such a character
    /// did alone is theirs, not the party's.
    pub fn influences(&self, who: Option<&str>) -> (u32, u32) {
        let counts = |d: &&Deed| match (who, d.who.as_deref()) {
            (_, None) => true,
            (Some(w), Some(d)) => w == d,
            (None, Some(d)) => !self.has_own(d),
        };
        let good = self.deeds.iter().filter(counts).filter(|d| d.good).count() as u32;
        (good, self.deeds.iter().filter(counts).count() as u32 - good)
    }

    /// How hard it is to get help (CHA + Speech) or supplies (CHA + Barter)
    /// from them (Toolkit p. 8); 0 needs no roll.
    pub fn asking(&self, rank: i32, offers: bool, speech: bool) -> u32 {
        let hated = speech && rank <= 0 && self.key == "brotherhood"; // Settler's Guide p. 102
        (5 - rank.clamp(0, 5)) as u32 + if offers { 0 } else { 2 } + if hated { 3 } else { 0 }
    }

    /// Sets a rank, 0 to 5, and logs the change with the reason.
    pub fn set_rank(&mut self, who: Option<&str>, name: &str, rank: i32, why: &str) {
        let s = self.standing_mut(who);
        let (from, to) = (s.rank.clamp(0, 5), rank.clamp(0, 5));
        s.rank = to;
        if from != to {
            self.log.insert(0, format!("{name}: {} to {} ({why})", REPUTATION[from as usize], REPUTATION[to as usize]));
            self.log.truncate(50);
        }
    }
}

/// A reputation test, for a faction (Toolkit p. 8) or a place (Winter of Atom
/// p. 39).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepTest {
    pub place: bool,
    /// Below this complications cost a rank even when the good outweighs the
    /// bad (the Institute); 20 for everyone else.
    pub complication: u32,
    pub rank: i32,
    pub target: u32,
    pub good: u32,
    pub bad: u32,
    pub difficulty: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub successes: u32,
    pub complications: u32,
    pub passed: bool,
    pub change: i32,
    /// For the GM's pool (places).
    pub gm_ap: u32,
}

impl RepTest {
    /// `harder`: difficulty on top, such as Royal Flush's hunted Enclave
    /// remnant (p. 11).
    pub fn new(f: &Faction, who: Option<&str>, cha: i32, harder: u32) -> RepTest {
        let (good, bad) = f.influences(who);
        let rank = f.standing(who).rank.clamp(0, 5);
        RepTest {
            place: f.place,
            complication: f.complication.clamp(2, 20),
            rank,
            target: (cha + rank).max(0) as u32,
            good,
            bad,
            difficulty: bad + harder + u32::from(f.place),
        }
    }

    pub fn dice(&self) -> u32 {
        self.good + if self.place { 2 } else { 0 }
    }

    pub fn outcome(&self, dice: &[u32]) -> Outcome {
        let successes = dice.iter().map(|d| if *d as i32 <= self.rank { 2 } else { u32::from(*d <= self.target) }).sum();
        let complications = dice.iter().filter(|d| **d >= self.complication).count() as u32;
        // with no dice there's nothing to pass with
        let passed = !dice.is_empty() && successes >= self.difficulty;
        let mut change = i32::from(passed);
        if self.place {
            if !passed && self.bad > self.good {
                change = -1;
            }
        } else if self.bad > self.good || self.complication < 20 {
            change -= complications as i32;
        }
        Outcome { successes, complications, passed, change, gm_ap: if self.place { 2 * complications } else { 0 } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(f: &mut Faction, good: u32, bad: u32) {
        f.deeds = (0..good + bad).map(|i| Deed { good: i < good, ..Deed::default() }).collect();
    }

    #[test]
    fn the_list_is_sound() {
        let mut keys: Vec<_> = KNOWN.iter().map(|k| k.key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), KNOWN.len());
        assert!(KNOWN.iter().all(|k| (0..=5).contains(&k.start) && !k.good.is_empty() && !k.bad.is_empty() && k.page > 0));
    }

    #[test]
    fn faction_tests() {
        let mut f = Faction::custom(false);
        with(&mut f, 3, 2);
        let t = RepTest::new(&f, None, 7, 0);
        assert_eq!((t.dice(), t.difficulty, t.target), (3, 2, 8));
        // a 1 is at the rank: two successes
        assert_eq!(t.outcome(&[1, 15, 20]).change, 1);
        assert_eq!(t.outcome(&[8, 15, 20]).change, 0);
        assert_eq!(RepTest::new(&f, None, 7, 2).difficulty, 4);
        // more bad than good: complications cost ranks
        with(&mut f, 2, 3);
        assert_eq!(RepTest::new(&f, None, 7, 0).outcome(&[20, 20]).change, -2);
        with(&mut f, 0, 2);
        assert_eq!(RepTest::new(&f, None, 7, 0).outcome(&[]).change, 0);
        // nothing doubles at rank 0
        f.party.rank = 0;
        with(&mut f, 1, 0);
        assert_eq!(RepTest::new(&f, None, 7, 0).outcome(&[1]).successes, 1);
        // the Institute
        let mut i = Faction::of(known("institute").unwrap());
        with(&mut i, 3, 0);
        assert_eq!(RepTest::new(&i, None, 7, 0).outcome(&[18, 19, 5]).change, -1);
    }

    #[test]
    fn place_tests() {
        let mut f = Faction::of(known("diamond_city").unwrap());
        with(&mut f, 1, 2);
        let t = RepTest::new(&f, None, 6, 0);
        assert_eq!((t.dice(), t.difficulty), (3, 3));
        let o = t.outcome(&[9, 10, 20]);
        assert_eq!((o.change, o.gm_ap), (-1, 2));
        assert_eq!(t.outcome(&[2, 7, 20]).change, 1);
        with(&mut f, 2, 2);
        assert_eq!(RepTest::new(&f, None, 6, 0).outcome(&[9, 9, 9, 9]).change, 0);
    }

    #[test]
    fn party_and_own() {
        let mut f = Faction::custom(false);
        let deed = |good, who: Option<&str>| Deed { good, what: String::new(), who: who.map(Into::into) };
        f.deeds = vec![deed(true, None), deed(true, Some("a")), deed(false, Some("b"))];
        assert_eq!(f.influences(None), (2, 1));
        f.set_own("b", true);
        // b's doing is b's own now
        assert_eq!((f.influences(None), f.influences(Some("b"))), ((2, 0), (1, 1)));
        f.set_rank(None, "the party", 9, "a test");
        assert_eq!((f.party.rank, f.standing(Some("a")).rank, f.standing(Some("b")).rank), (5, 5, 1));
        assert_eq!(f.log, ["the party: cautious to allied (a test)"]);
        f.set_own("b", false);
        assert_eq!(f.standing(Some("b")).rank, 5);
        assert_eq!([f.asking(5, true, true), f.asking(5, false, true), f.asking(1, true, false)], [0, 2, 4]);
    }

    #[test]
    fn places_have_ratings() {
        let k = known("hawthorne").unwrap();
        let mut f = Faction::of(k);
        assert_eq!(f.ratings, Some([1, 5, 1]));
        f.rate(0, 2);
        f.rate(0, 2);
        assert_eq!((f.ratings, f.log.len(), f.log[0].as_str()), (Some([2, 5, 1]), 1, "outlook: very grim to somewhat grim"));
        f.ratings = None;
        f.rate(1, 0);
        assert_eq!(f.ratings, None);
        assert!(KNOWN.iter().filter_map(|k| k.ratings).flatten().all(|n| (0..=5).contains(&n)));
        assert!(KNOWN.iter().all(|k| k.place || k.ratings.is_none()));
    }
}
