//! Random encounter tables (4.1.0): rolling and drawing on them, how many
//! turn up, and how hard the fight is (Winter of Atom p. 42, Royal Flush
//! p. 38: 10 XP a level plus 10, for each player character).

use crate::dice::{parse_quantity, roll_quantity, Rng};

/// Some NPCs in a result.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Group {
    /// (kind, id) in the codex; the first unless another is picked.
    pub npcs: Vec<(String, String)>,
    /// See `HowMany::read`.
    pub count: String,
    /// Not out for a fight: left out of the difficulty.
    pub friendly: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EncounterRow {
    pub low: u32,
    pub high: u32,
    pub title: String,
    pub text: String,
    pub who: Vec<Group>,
    /// Roll on this table next, this many times.
    pub target: Option<String>,
    pub times: u32,
    /// Stands when it comes up twice on such a roll; others are rolled again.
    pub repeats: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EncounterTable {
    pub id: String,
    pub name: String,
    pub category: String,
    pub sourcebook_id: i64,
    pub page: Option<i64>,
    /// Drawn from (52 cards) instead of rolled on.
    pub deck: bool,
    /// How many d20s, added up.
    pub d20s: u32,
    pub note: String,
    pub rows: Vec<EncounterRow>,
}

impl EncounterTable {
    pub fn at(&self, value: u32) -> Option<&EncounterRow> {
        self.rows.iter().find(|r| r.low <= value && value <= r.high)
    }

    pub fn throw(&self, rng: &mut Rng) -> u32 {
        (0..self.d20s.max(1)).map(|_| rng.below(20) + 1).sum()
    }

    /// The roll as the table shows it.
    pub fn value_name(&self, value: u32) -> String {
        if self.deck {
            card_name(value)
        } else {
            value.to_string()
        }
    }
}

/// Cards 1 to 52: ace to king of clubs, hearts, spades, diamonds.
pub fn card_name(card: u32) -> String {
    let i = card.clamp(1, 52) - 1;
    let suit = ["clubs", "hearts", "spades", "diamonds"][(i / 13) as usize];
    let rank = match i % 13 {
        0 => "ace".to_string(),
        10 => "jack".into(),
        11 => "queen".into(),
        12 => "king".into(),
        n => (n + 1).to_string(),
    };
    format!("{rank} of {suit}")
}

/// A card that isn't out.
pub fn draw(out: &[u32], rng: &mut Rng) -> Option<u32> {
    let left: Vec<u32> = (1..=52).filter(|c| !out.contains(c)).collect();
    (!left.is_empty()).then(|| left[rng.below(left.len() as u32) as usize])
}

/// What a roll came to: the rolls on the way, the last being the result.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Hit {
    pub path: Vec<(String, u32)>,
}

impl Hit {
    pub fn table(&self) -> &str {
        self.path.last().map(|(t, _)| t.as_str()).unwrap_or("")
    }

    pub fn value(&self) -> u32 {
        self.path.last().map(|(_, v)| *v).unwrap_or(0)
    }
}

/// Rolls on a table, and on those its results lead to. A deck's cards are
/// added to `out` as they're drawn; an empty deck gives nothing.
pub fn roll(tables: &[EncounterTable], id: &str, out: &mut Vec<u32>, rng: &mut Rng) -> Vec<Hit> {
    let value = |t: &EncounterTable, out: &mut Vec<u32>, rng: &mut Rng| {
        if !t.deck {
            return Some(t.throw(rng));
        }
        let card = draw(out, rng)?;
        out.push(card);
        Some(card)
    };
    let Some(t) = tables.iter().find(|t| t.id == id) else { return Vec::new() };
    let Some(v) = value(t, out, rng) else { return Vec::new() };
    follow(tables, vec![(id.to_string(), v)], out, rng)
}

/// The same from a result that's already known, as when the GM picks one.
pub fn follow(tables: &[EncounterTable], path: Vec<(String, u32)>, out: &mut Vec<u32>, rng: &mut Rng) -> Vec<Hit> {
    let find = |id: &str| tables.iter().find(|t| t.id == id);
    let here = path.last().and_then(|(t, v)| Some((t.clone(), find(t)?.at(*v)?)));
    let Some((id, row)) = here else { return Vec::new() };
    let Some((target, next)) = row.target.as_deref().and_then(|t| Some((t, find(t)?))).filter(|_| path.len() < 6) else {
        return vec![Hit { path }];
    };
    let mut hits = Vec::new();
    let mut seen: Vec<u32> = Vec::new();
    for _ in 0..row.times.max(1) {
        // rolled again: a match, or on the same table what led here
        for _ in 0..200 {
            let v = if next.deck {
                let Some(card) = draw(out, rng) else { break };
                out.push(card);
                card
            } else {
                next.throw(rng)
            };
            let Some(r) = next.at(v) else { continue };
            if (seen.contains(&r.low) && !r.repeats) || (target == id && r.target.is_some()) {
                continue;
            }
            seen.push(r.low);
            let mut path = path.clone();
            path.push((target.to_string(), v));
            hits.extend(follow(tables, path, out, rng));
            break;
        }
    }
    hits
}

/// How many of a group there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum HowMany {
    /// What the book says, rolled.
    Book(u32),
    /// The book doesn't say; our own number.
    Ours(u32),
    /// The book doesn't say: enough for an average fight (`fit`).
    Fit,
}

impl HowMany {
    /// "2+1CD", "5", "1+1d3" (any die), "pcs", "pcs+1", "3xpcs"; "~" in
    /// front of one of our own, "~fit". `None` when it can't be read.
    pub fn read(text: &str, pcs: u32, rng: &mut Rng) -> Option<HowMany> {
        if text == "~fit" {
            return Some(HowMany::Fit);
        }
        if let Some(ours) = text.strip_prefix('~') {
            return Some(HowMany::Ours(ours.parse().ok()?));
        }
        let n = if let Some(times) = text.strip_suffix("xpcs") {
            times.parse::<u32>().ok()?.checked_mul(pcs)?
        } else if let Some(more) = text.strip_prefix("pcs") {
            pcs + if more.is_empty() { 0 } else { more.strip_prefix('+')?.parse().ok()? }
        } else if let Some((base, faces)) = text.split_once("+1d") {
            base.parse::<u16>().ok().map(u32::from)? + rng.below(faces.parse::<u16>().ok().filter(|f| *f > 0)?.into()) + 1
        } else {
            parse_quantity(text)?;
            roll_quantity(rng, text)
        };
        Some(HowMany::Book(n))
    }
}

/// The count as the books would print it, for the table.
pub fn count_text(text: &str) -> String {
    match text {
        "pcs" => "as many as the party".into(),
        "pcs+1" => "one more than the party".into(),
        "2xpcs" => "two for each character".into(),
        "3xpcs" => "three times the party".into(),
        t if t.starts_with('~') => String::new(),
        t => t.replace("CD", " CD"),
    }
}

/// XP for a fight of this encounter level.
pub fn xp_budget(level: i64, pcs: i64) -> i64 {
    10 * (level.max(0) + 1) * pcs.max(1)
}

/// The party's level for this: the average, rounded up.
pub fn party_level(levels: &[i64]) -> i64 {
    let n = levels.len() as i64;
    if n == 0 {
        return 1;
    }
    (levels.iter().sum::<i64>() + n - 1) / n
}

/// How hard a fight worth this much XP is for a party. Simple is a level or
/// two below theirs, average up to one above, hard up to five.
pub fn difficulty(xp: i64, level: i64, pcs: i64) -> &'static str {
    let up_to = |l: i64| xp <= xp_budget(l, pcs);
    if xp <= 0 {
        "no fight"
    } else if up_to(level - 1) {
        "simple"
    } else if up_to(level + 1) {
        "average"
    } else if up_to(level + 5) {
        "hard"
    } else {
        "beyond hard"
    }
}

/// "392 XP: an average fight for 5 characters at level 7 (...)", for a party
/// of (how many, level).
pub fn difficulty_text(xp: i64, (pcs, level): (i64, i64)) -> String {
    let who = if pcs == 1 { "1 character".to_string() } else { format!("{pcs} characters") };
    let word = difficulty(xp, level, pcs);
    let article = if word == "average" { "an" } else { "a" };
    let fight = if word == "beyond hard" { "beyond a hard fight".to_string() } else { format!("{article} {word} fight") };
    let hard = xp_budget(level + 5, pcs);
    format!("{xp} XP: {fight} for {who} at level {level} (average {} to {}, hard up to {hard})", xp_budget(level, pcs), xp_budget(level + 1, pcs))
}

/// How many of each to fill what's left of the budget: one of each at
/// least, then around in turn. `most` caps each.
pub fn fit(xps: &[i64], left: i64, most: u32) -> Vec<u32> {
    let mut out = vec![1u32; xps.len()];
    let mut left = left - xps.iter().sum::<i64>();
    loop {
        let mut added = false;
        for (n, xp) in out.iter_mut().zip(xps) {
            if *xp > 0 && *xp <= left && *n < most {
                *n += 1;
                left -= xp;
                added = true;
            }
        }
        if !added {
            return out;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(low: u32, high: u32, target: Option<&str>, times: u32) -> EncounterRow {
        EncounterRow { low, high, target: target.map(Into::into), times, ..Default::default() }
    }

    fn table(id: &str, deck: bool, rows: Vec<EncounterRow>) -> EncounterTable {
        EncounterTable { id: id.into(), deck, rows, ..Default::default() }
    }

    #[test]
    fn rolls_lead_on() {
        let tables = [
            table("type", false, vec![row(1, 20, Some("sides"), 2)]),
            table("sides", false, vec![row(1, 19, None, 1), row(20, 20, None, 1)]),
            table("rooms", false, vec![row(1, 10, None, 1), row(11, 19, None, 1), row(20, 20, Some("rooms"), 2)]),
        ];
        let mut rng = Rng::new(3);
        let hits = roll(&tables, "type", &mut Vec::new(), &mut rng);
        assert_eq!(hits.len(), 2);
        assert!(hits[0].table() == "sides" && hits[0].path.len() == 2);
        // two sides that don't match
        assert_ne!(hits[0].value() == 20, hits[1].value() == 20);
        let hits = follow(&tables, vec![("rooms".into(), 20)], &mut Vec::new(), &mut rng);
        assert!(hits.len() == 2 && hits.iter().all(|h| h.value() < 20));
    }

    #[test]
    fn a_table_with_more_dice() {
        let mut t = table("mine", false, vec![row(2, 40, None, 1)]);
        t.d20s = 2;
        let mut rng = Rng::new(4);
        let rolls: Vec<u32> = (0..300).map(|_| roll(&[t.clone()], "mine", &mut Vec::new(), &mut rng)[0].value()).collect();
        assert!(rolls.iter().all(|v| (2..=40).contains(v)) && rolls.iter().any(|v| *v > 30));
    }

    #[test]
    fn the_deck_runs_out() {
        let tables = [table("deck", true, vec![row(1, 52, None, 1)])];
        let (mut out, mut rng) = (vec![7], Rng::new(5));
        for _ in 0..51 {
            assert_eq!(roll(&tables, "deck", &mut out, &mut rng).len(), 1);
        }
        assert!(roll(&tables, "deck", &mut out, &mut rng).is_empty());
        out.sort_unstable();
        assert_eq!(out, (1..=52).collect::<Vec<u32>>());
        assert_eq!((card_name(1), card_name(26), card_name(50)), ("ace of clubs".into(), "king of hearts".into(), "jack of diamonds".into()));
    }

    #[test]
    fn counts_are_read() {
        let mut rng = Rng::new(9);
        let mut read = |t: &str| HowMany::read(t, 4, &mut rng);
        assert_eq!(read("5"), Some(HowMany::Book(5)));
        assert_eq!(read("pcs+1"), Some(HowMany::Book(5)));
        assert_eq!(read("3xpcs"), Some(HowMany::Book(12)));
        assert_eq!(read("~3"), Some(HowMany::Ours(3)));
        assert_eq!(read("~fit"), Some(HowMany::Fit));
        assert_eq!(read("some"), None);
        for _ in 0..50 {
            assert!(matches!(read("1+1d3"), Some(HowMany::Book(2..=4))));
            assert!(matches!(read("3+3CD"), Some(HowMany::Book(3..=9))));
        }
    }

    #[test]
    fn difficulty_reads_well() {
        assert_eq!(
            difficulty_text(392, (5, 7)),
            "392 XP: an average fight for 5 characters at level 7 (average 400 to 450, hard up to 650)"
        );
        assert!(difficulty_text(900, (1, 2)).starts_with("900 XP: beyond a hard fight for 1 character"));
    }

    #[test]
    fn budgets_follow_the_books_table() {
        // five 7th-level characters: 400 (Winter of Atom's example)
        assert_eq!(xp_budget(7, 5), 400);
        assert_eq!(xp_budget(21, 4), 880);
        assert_eq!(party_level(&[3, 3, 4]), 4);
        assert_eq!(difficulty(392, 7, 5), "average");
        assert_eq!(difficulty(300, 7, 5), "simple");
        assert_eq!(difficulty(651, 7, 5), "beyond hard");
        assert_eq!(fit(&[17], 80, 8), vec![4]);
        assert_eq!(fit(&[67, 10], 120, 8), vec![1, 5]);
        // one, even when that's too much already
        assert_eq!(fit(&[102], 40, 8), vec![1]);
    }
}
