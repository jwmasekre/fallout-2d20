//! Perks: tolerant parsing of the db's requirement / limit strings, rank and
//! level rules, eligibility checks (with human-readable reasons) and
//! description rendering.

use std::collections::HashSet;
use std::fmt;

use crate::attribute::Attribute;
use crate::facts::CharacterFacts;
use crate::ids;

/// A raw `perks` row, exactly as the db layer reads it.
#[derive(Debug, Clone, Default)]
pub struct PerkRow {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub ranks: i64,
    pub rank_range: i64,
    pub level_req: i64,
    pub reqs: String,
    pub limits: String,
    pub sourcebook_id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Requirement {
    /// Minimum attribute value, e.g. `"endurance: 7"`.
    Attribute(Attribute, i32),
    /// The perk's book must have been read (stored as the bare word `Book`).
    Book,
    /// The magazine must have been read since the last level (stored as
    /// `Magazine`).
    Magazine,
    /// Anything we could not understand; kept so nothing is silently lost.
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Limit {
    NotRobot,
    NotGhoul,
    /// Not available to anything immune to radiation (robots, ghouls, mutants).
    NotRadImmune,
    NoCompanion,
    /// Mutually exclusive with the named perk.
    ExcludedByPerk(String),
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Perk {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub ranks: u32,
    pub rank_range: u32,
    pub level_req: u32,
    pub requirements: Vec<Requirement>,
    pub limits: Vec<Limit>,
    pub sourcebook_id: i64,
}

/// Parses `["a","b"]`, `[]`, `{}` and the malformed `[Book]` that appears in
/// the db. Quoted items win; otherwise the contents are split on commas.
pub fn parse_string_list(raw: &str) -> Vec<String> {
    let s = raw.trim();
    if s.is_empty() || s == "[]" || s == "{}" {
        return Vec::new();
    }
    let mut quoted = Vec::new();
    let mut in_quote = false;
    let mut current = String::new();
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quote && ch == '\\' && chars.peek() == Some(&'"') {
            // one written inside the text
            current.extend(chars.next());
        } else if ch == '"' {
            if in_quote {
                quoted.push(current.trim().to_string());
                current.clear();
            }
            in_quote = !in_quote;
        } else if in_quote {
            current.push(ch);
        }
    }
    if !quoted.is_empty() {
        return quoted.into_iter().filter(|x| !x.is_empty()).collect();
    }
    s.trim_matches(|c: char| matches!(c, '[' | ']' | '{' | '}'))
        .split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

fn parse_requirement(text: &str) -> Requirement {
    let t = text.trim();
    if t.eq_ignore_ascii_case("book") {
        return Requirement::Book;
    }
    if t.eq_ignore_ascii_case("magazine") {
        return Requirement::Magazine;
    }
    if let Some((name, value)) = t.split_once(':') {
        if let (Some(attribute), Ok(n)) = (Attribute::parse(name), value.trim().parse::<i32>()) {
            return Requirement::Attribute(attribute, n);
        }
    }
    Requirement::Other(t.to_string())
}

fn parse_limit(text: &str) -> Vec<Limit> {
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    match lower.as_str() {
        "robot" | "not a robot" => vec![Limit::NotRobot],
        "ghoul" | "not a ghoul" => vec![Limit::NotGhoul],
        "not a ghoul or robot" | "not a robot or ghoul" => vec![Limit::NotGhoul, Limit::NotRobot],
        "rads" | "not immune to rads" => vec![Limit::NotRadImmune],
        "companion" | "no companion" => vec![Limit::NoCompanion],
        _ => {
            if lower.starts_with("no ") && lower.ends_with(" perk") && t.len() > 8 {
                let name = t[3..t.len() - 5].trim();
                vec![Limit::ExcludedByPerk(name.to_string())]
            } else {
                vec![Limit::Other(t.to_string())]
            }
        }
    }
}

impl Perk {
    pub fn from_row(row: PerkRow) -> Perk {
        let requirements = parse_string_list(&row.reqs)
            .iter()
            .map(|s| parse_requirement(s))
            .collect();
        let limits = parse_string_list(&row.limits)
            .iter()
            .flat_map(|s| parse_limit(s))
            .collect();
        Perk {
            id: row.id,
            name: row.name,
            description: row.description,
            ranks: row.ranks.max(1) as u32,
            rank_range: row.rank_range.max(0) as u32,
            level_req: row.level_req.max(1) as u32,
            requirements,
            limits,
            sourcebook_id: row.sourcebook_id,
        }
    }

    /// Level needed for a given rank (1-based): the first rank needs
    /// `level_req`, each later rank adds `rank_range`.
    pub fn level_for_rank(&self, rank: u32) -> u32 {
        self.level_req + rank.saturating_sub(1) * self.rank_range
    }

    /// Attributes this perk has a minimum for. Empty means the `X` filter.
    pub fn required_attributes(&self) -> Vec<Attribute> {
        self.requirements
            .iter()
            .filter_map(|r| match r {
                Requirement::Attribute(a, _) => Some(*a),
                _ => None,
            })
            .collect()
    }

    pub fn needs_book(&self) -> bool {
        self.requirements.contains(&Requirement::Book)
    }

    /// Learned from a magazine: it's forgotten when it isn't taken at the next
    /// level up (core rulebook p. 172).
    pub fn from_magazine(&self) -> bool {
        self.requirements.contains(&Requirement::Magazine)
    }

    /// Something has to be read before it can be taken.
    pub fn is_read(&self) -> bool {
        self.needs_book() || self.from_magazine()
    }

    /// Perks that need the player to make a decision when taken or dropped.
    pub fn needs_choice(&self) -> bool {
        perk_kind(self.id) != PerkKind::Plain
    }

    /// The character level each rank becomes available at.
    pub fn rank_levels(&self) -> Vec<u32> {
        (1..=self.ranks).map(|r| self.level_for_rank(r)).collect()
    }
}

/// How a perk is resolved when taken or dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerkKind {
    /// Nothing to decide.
    Plain,
    /// Each rank raises an attribute that is not at its maximum.
    IntenseTraining,
    /// Each rank adds +2 to one skill or +1 to two skills.
    Skilled,
    /// Adds a tag skill.
    Tag,
    /// Pick one of two named options (stored as the option's text).
    Either(&'static str, &'static str),
}

pub fn perk_kind(perk_id: i64) -> PerkKind {
    match perk_id {
        ids::perk::INTENSE_TRAINING => PerkKind::IntenseTraining,
        ids::perk::SKILLED => PerkKind::Skilled,
        ids::perk::TAG => PerkKind::Tag,
        ids::perk::BLACK_WIDOW_LADY_KILLER => PerkKind::Either("Black Widow", "Lady Killer"),
        ids::perk::MECHANICAL_MENACE_CLASS_FREAK => PerkKind::Either("Mechanical Menace", "Class Freak"),
        _ => PerkKind::Plain,
    }
}

/// Why a perk cannot be taken (or ranked up) right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocker {
    MaxRanks,
    LevelTooLow { needed: u32, have: u32 },
    AttributeTooLow { attribute: Attribute, needed: i32, have: i32 },
    BookNotRead,
    MagazineNotRead,
    NotForRobots,
    NotForGhouls,
    NotForRadImmune,
    HasCompanion,
    ExcludedByPerk(String),
    SourcebookDisabled(i64),
    Useless(&'static str),
}

impl fmt::Display for Blocker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Blocker::MaxRanks => write!(f, "all ranks already taken"),
            Blocker::LevelTooLow { needed, have } => {
                write!(f, "needs level {needed} (character is level {have})")
            }
            Blocker::AttributeTooLow { attribute, needed, have } => {
                write!(f, "needs {} {needed} (has {have})", attribute.name())
            }
            Blocker::BookNotRead => write!(f, "requires its book to have been read"),
            Blocker::MagazineNotRead => write!(f, "requires its magazine to have been read since the last level up"),
            Blocker::NotForRobots => write!(f, "not available to robots"),
            Blocker::NotForGhouls => write!(f, "not available to ghouls"),
            Blocker::NotForRadImmune => write!(f, "not available to characters immune to radiation"),
            Blocker::HasCompanion => write!(f, "not available to characters with a companion"),
            Blocker::ExcludedByPerk(name) => write!(f, "cannot be taken with {name}"),
            Blocker::SourcebookDisabled(_) => write!(f, "its sourcebook is disabled for this party"),
            Blocker::Useless(why) => write!(f, "{why}"),
        }
    }
}

/// Everything that stops `facts` from taking the next rank of `perk`.
/// An empty vector means the perk can be taken.
pub fn check_take(perk: &Perk, facts: &CharacterFacts, enabled_sourcebooks: &HashSet<i64>) -> Vec<Blocker> {
    let mut blockers = Vec::new();
    let kind = facts.kind();

    if !enabled_sourcebooks.contains(&perk.sourcebook_id) {
        blockers.push(Blocker::SourcebookDisabled(perk.sourcebook_id));
    }

    let taken = facts.perk_rank(perk.id);
    if taken >= perk.ranks {
        blockers.push(Blocker::MaxRanks);
    } else {
        let needed = perk.level_for_rank(taken + 1);
        if facts.level < needed {
            blockers.push(Blocker::LevelTooLow { needed, have: facts.level });
        }
    }

    for req in &perk.requirements {
        match req {
            Requirement::Attribute(attribute, needed) => {
                let have = facts.special[*attribute];
                if have < *needed {
                    blockers.push(Blocker::AttributeTooLow {
                        attribute: *attribute,
                        needed: *needed,
                        have,
                    });
                }
            }
            Requirement::Book => {
                if !facts.book_perks_unlocked.contains(&perk.id) {
                    blockers.push(Blocker::BookNotRead);
                }
            }
            Requirement::Magazine => {
                if !facts.magazine_perks_unlocked.contains(&perk.id) {
                    blockers.push(Blocker::MagazineNotRead);
                }
            }
            Requirement::Other(_) => {}
        }
    }

    for limit in &perk.limits {
        match limit {
            Limit::NotRobot if kind.is_robot() => blockers.push(Blocker::NotForRobots),
            Limit::NotGhoul if kind.is_ghoul() => blockers.push(Blocker::NotForGhouls),
            Limit::NotRadImmune if kind.is_rad_immune() => blockers.push(Blocker::NotForRadImmune),
            Limit::NoCompanion if facts.has_companion => blockers.push(Blocker::HasCompanion),
            Limit::ExcludedByPerk(name) if facts.has_perk_named(name) => {
                blockers.push(Blocker::ExcludedByPerk(name.clone()))
            }
            _ => {}
        }
    }

    // Adrenaline Rush sets STR to 10, so it does nothing at 10 or more.
    if perk.id == ids::perk::ADRENALINE_RUSH && facts.special[Attribute::Strength] >= 10 {
        blockers.push(Blocker::Useless("useless with 10 or more Strength"));
    }

    blockers
}

/// Taken perks whose current ranks no longer satisfy their requirements or
/// limits (an attribute dropped, the party's sourcebooks changed, ...). Each
/// is checked as if its last rank were being taken now.
pub fn invalid_taken(
    perks: &[Perk],
    facts: &CharacterFacts,
    enabled_sourcebooks: &HashSet<i64>,
) -> Vec<(i64, Vec<Blocker>)> {
    let mut out = Vec::new();
    for perk in perks {
        let rank = facts.perk_rank(perk.id);
        if rank == 0 {
            continue;
        }
        let mut probe = facts.clone();
        probe.perk_ranks.insert(perk.id, rank - 1);
        let blockers: Vec<Blocker> = check_take(perk, &probe, enabled_sourcebooks)
            .into_iter()
            .filter(|b| *b != Blocker::MaxRanks)
            .collect();
        if !blockers.is_empty() {
            out.push((perk.id, blockers));
        }
    }
    out
}

// ------------------------------------------------------------ rendering

/// Finds per-rank markers like `2: text`. Returns
/// (marker start, text start, rank number).
fn rank_markers(desc: &str) -> Vec<(usize, usize, u32)> {
    let bytes = desc.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() && (i == 0 || bytes[i - 1] == b' ') {
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b':' {
                if let Ok(n) = desc[i..j].parse::<u32>() {
                    let mut k = j + 1;
                    while k < bytes.len() && bytes[k] == b' ' {
                        k += 1;
                    }
                    out.push((i, k, n));
                    i = k;
                    continue;
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// Description as it should be shown for a character with `taken_ranks`.
///
/// * per-rank text (`1: ... 2: ...`) shows only unlocked ranks, one per line
/// * `(Rank)` is replaced with the number of ranks taken
///
/// With `taken_ranks == 0` (browsing the perk list) the text is unchanged.
pub fn render_description(desc: &str, taken_ranks: u32) -> String {
    if taken_ranks == 0 {
        return desc.to_string();
    }
    let markers = rank_markers(desc);
    let mut text = if markers.is_empty() {
        desc.to_string()
    } else {
        let mut parts: Vec<String> = Vec::new();
        let preamble = desc[..markers[0].0].trim();
        if !preamble.is_empty() {
            parts.push(preamble.to_string());
        }
        for (idx, (_, text_start, rank)) in markers.iter().enumerate() {
            let end = markers.get(idx + 1).map(|m| m.0).unwrap_or(desc.len());
            if *rank <= taken_ranks {
                parts.push(format!("{}: {}", rank, desc[*text_start..end].trim()));
            }
        }
        // each rank on its own line
        parts.join("\n")
    };
    let n = taken_ranks.to_string();
    text = text.replace("(Rank)", &n).replace("(rank)", &n);
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attribute::Special;

    fn row(id: i64, reqs: &str, limits: &str) -> PerkRow {
        PerkRow {
            id,
            name: format!("Perk {id}"),
            description: String::new(),
            ranks: 1,
            rank_range: 0,
            level_req: 1,
            reqs: reqs.to_string(),
            limits: limits.to_string(),
            sourcebook_id: 1,
        }
    }

    fn enabled() -> HashSet<i64> {
        [1].into_iter().collect()
    }

    fn facts(level: u32, special: [i32; 7]) -> CharacterFacts {
        CharacterFacts {
            level,
            special: Special::new(special),
            ..CharacterFacts::default()
        }
    }

    #[test]
    fn parses_the_formats_found_in_the_db() {
        assert_eq!(parse_string_list("[]"), Vec::<String>::new());
        assert_eq!(parse_string_list("{}"), Vec::<String>::new());
        assert_eq!(parse_string_list("[Book]"), vec!["Book".to_string()]);
        assert_eq!(
            parse_string_list("[\"perception: 6\",\"luck: 7\"]"),
            vec!["perception: 6".to_string(), "luck: 7".to_string()]
        );
    }

    #[test]
    fn parses_requirements_and_limits() {
        let p = Perk::from_row(row(1, "[\"perception: 6\",\"luck: 7\"]", "[\"Not a Ghoul or Robot\"]"));
        assert_eq!(
            p.requirements,
            vec![
                Requirement::Attribute(Attribute::Perception, 6),
                Requirement::Attribute(Attribute::Luck, 7)
            ]
        );
        assert_eq!(p.limits, vec![Limit::NotGhoul, Limit::NotRobot]);
        let book = Perk::from_row(row(2, "[Book]", "[]"));
        assert!(book.needs_book());
        let excl = Perk::from_row(row(3, "[]", "[\"no Daring Nature perk\"]"));
        assert_eq!(excl.limits, vec![Limit::ExcludedByPerk("Daring Nature".to_string())]);
        let junk = Perk::from_row(row(4, "[]", "{}"));
        assert!(junk.limits.is_empty());
    }

    #[test]
    fn rank_levels() {
        // three ranks, level_req 1, rank_range 3 -> levels 1, 4, 7
        let mut r = row(5, "[]", "[]");
        r.ranks = 3;
        r.rank_range = 3;
        let p = Perk::from_row(r);
        assert_eq!(p.level_for_rank(1), 1);
        assert_eq!(p.level_for_rank(2), 4);
        assert_eq!(p.level_for_rank(3), 7);
    }

    #[test]
    fn attribute_and_level_blockers() {
        let mut r = row(6, "[\"strength: 7\"]", "[]");
        r.level_req = 4;
        let p = Perk::from_row(r);
        let b = check_take(&p, &facts(1, [5, 5, 5, 5, 5, 5, 5]), &enabled());
        assert!(b.contains(&Blocker::LevelTooLow { needed: 4, have: 1 }));
        assert!(b.contains(&Blocker::AttributeTooLow {
            attribute: Attribute::Strength,
            needed: 7,
            have: 5
        }));
        let ok = check_take(&p, &facts(4, [7, 5, 5, 5, 5, 5, 5]), &enabled());
        assert!(ok.is_empty());
    }

    #[test]
    fn max_ranks_and_disabled_sourcebook() {
        let p = Perk::from_row(row(7, "[]", "[]"));
        let mut f = facts(5, [5; 7]);
        f.perk_ranks.insert(7, 1);
        assert_eq!(check_take(&p, &f, &enabled()), vec![Blocker::MaxRanks]);
        let none: HashSet<i64> = HashSet::new();
        assert!(check_take(&p, &facts(5, [5; 7]), &none).contains(&Blocker::SourcebookDisabled(1)));
    }

    #[test]
    fn limits_block_by_origin_and_perks() {
        let p = Perk::from_row(row(8, "[]", "[\"Not a Robot\"]"));
        let mut f = facts(5, [5; 7]);
        f.origin_id = 4; // mister handy
        assert_eq!(check_take(&p, &f, &enabled()), vec![Blocker::NotForRobots]);

        let rads = Perk::from_row(row(9, "[]", "[\"Not Immune to Rads\"]"));
        f.origin_id = 3; // super mutant
        assert_eq!(check_take(&rads, &f, &enabled()), vec![Blocker::NotForRadImmune]);

        let cautious = Perk::from_row(row(18, "[]", "[\"no Daring Nature perk\"]"));
        let mut g = facts(5, [5; 7]);
        g.taken_perk_names.insert("Daring Nature".to_string());
        assert_eq!(
            check_take(&cautious, &g, &enabled()),
            vec![Blocker::ExcludedByPerk("Daring Nature".to_string())]
        );
    }

    #[test]
    fn adrenaline_rush_is_disabled_at_ten_strength() {
        let p = Perk::from_row(row(ids::perk::ADRENALINE_RUSH, "[]", "[]"));
        let b = check_take(&p, &facts(5, [10, 5, 5, 5, 5, 5, 5]), &enabled());
        assert!(b.iter().any(|x| matches!(x, Blocker::Useless(_))));
        assert!(check_take(&p, &facts(5, [9, 5, 5, 5, 5, 5, 5]), &enabled()).is_empty());
    }

    #[test]
    fn book_perks_need_the_book() {
        let p = Perk::from_row(row(177, "[Book]", "[]"));
        let mut f = facts(5, [5; 7]);
        assert_eq!(check_take(&p, &f, &enabled()), vec![Blocker::BookNotRead]);
        f.book_perks_unlocked.insert(177);
        assert!(check_take(&p, &f, &enabled()).is_empty());
        // a magazine read long ago doesn't count
        let p = Perk::from_row(row(205, "[\"Magazine\"]", "[]"));
        assert!(p.is_read() && p.from_magazine() && !p.needs_book());
        f.book_perks_unlocked.insert(205);
        assert_eq!(check_take(&p, &f, &enabled()), vec![Blocker::MagazineNotRead]);
        f.magazine_perks_unlocked.insert(205);
        assert!(check_take(&p, &f, &enabled()).is_empty());
    }

    #[test]
    fn rank_levels_follow_the_increment() {
        let mut r = row(5, "[]", "[]");
        r.ranks = 3;
        r.rank_range = 3;
        assert_eq!(Perk::from_row(r).rank_levels(), vec![1, 4, 7]);
        assert_eq!(Perk::from_row(row(6, "[]", "[]")).rank_levels(), vec![1]);
    }

    #[test]
    fn special_perks_are_recognized() {
        assert_eq!(perk_kind(ids::perk::INTENSE_TRAINING), PerkKind::IntenseTraining);
        assert_eq!(perk_kind(ids::perk::SKILLED), PerkKind::Skilled);
        assert_eq!(perk_kind(ids::perk::TAG), PerkKind::Tag);
        assert_eq!(
            perk_kind(ids::perk::BLACK_WIDOW_LADY_KILLER),
            PerkKind::Either("Black Widow", "Lady Killer")
        );
        assert_eq!(perk_kind(1), PerkKind::Plain);
        assert!(Perk::from_row(row(ids::perk::SKILLED, "[]", "[]")).needs_choice());
        assert!(!Perk::from_row(row(1, "[]", "[]")).needs_choice());
    }

    #[test]
    fn taken_perks_that_stop_qualifying_are_reported() {
        let strong = Perk::from_row(row(30, "[\"strength: 7\"]", "[]"));
        let plain = Perk::from_row(row(31, "[]", "[]"));
        let perks = vec![strong, plain];
        let mut f = facts(5, [7, 5, 5, 5, 5, 5, 5]);
        f.perk_ranks.insert(30, 1);
        f.perk_ranks.insert(31, 1);
        assert!(invalid_taken(&perks, &f, &enabled()).is_empty());
        // strength dropped (say, a trait changed): the perk no longer qualifies
        f.special = Special::new([6, 5, 5, 5, 5, 5, 5]);
        let bad = invalid_taken(&perks, &f, &enabled());
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].0, 30);
        // a sourcebook switched off reports everything taken from it
        let none: HashSet<i64> = HashSet::new();
        assert_eq!(invalid_taken(&perks, &f, &none).len(), 2);
    }

    #[test]
    fn renders_per_rank_text() {
        let d = "1: +1CD unarmed damage. 2: Unarmed gains Vicious.";
        assert_eq!(render_description(d, 0), d);
        assert_eq!(render_description(d, 1), "1: +1CD unarmed damage.");
        assert_eq!(render_description(d, 2), "1: +1CD unarmed damage.\n2: Unarmed gains Vicious.");
    }

    #[test]
    fn renders_rank_placeholders() {
        assert_eq!(render_description("Rad DR +(Rank).", 2), "Rad DR +2.");
        assert_eq!(render_description("Physical DR +(rank).", 3), "Physical DR +3.");
        assert_eq!(render_description("Rad DR +(Rank).", 0), "Rad DR +(Rank).");
    }

    #[test]
    fn plain_descriptions_with_numbers_are_untouched() {
        let d = "Your DR increases like Melee damage (AGI 7-8=+1, 9-10=+2, 11+=+3).";
        assert_eq!(render_description(d, 1), d);
    }
}
