//! Places to scavenge: making them up by the Toolkit's rules, what's in the way,
//! and searching them. For the desktop app's page and the web (8.13.0).

use fallout_core::dice_pool::Test;
use fallout_core::encounter_tables::HowMany;
use fallout_core::scavenging::{category, hazard_dice, hazard_every, level, level_dice, loot_lines, obstacle_difficulty, time_text, DEGREES, SCALES, WEAPONS, WEAPON_TABLES};
use fallout_core::{effective_facts, Attribute, CharacterFacts, CharacterRecord, Rng, Skill};

use crate::casting::kind_key;
use crate::finds::{Haul, Loot};
use crate::{copy_location, Location, LootLine, NpcSummary, Problem, Resident, CUSTOM_BOOK};

/// Who might live somewhere (core p. 198), by codex name; the closest to
/// the place's level is put there first.
pub const RESIDENTS: [(&str, &str, &[&str]); 6] = [
    (
        "animals",
        "They've nested here, and defend it from anything that isn't them.",
        &["Radroach", "Mole Rat", "Bloatfly", "Gecko", "Mongrel Dog", "Radrat", "Bloodbug", "Stingwing", "Mirelurk", "Radscorpion", "Cazador", "Deathclaw", "Yao Guai"],
    ),
    ("feral ghouls", "Many lie still, like corpses, until someone comes close.", &["Feral Ghoul", "Feral Ghoul Roamer", "Feral Ghoul Stalker", "Glowing One"]),
    ("raiders", "It's their base: more loot, and people quick to shoot.", &["Raider", "Raider Scavver", "Raider Psycho", "Raider Veteran", "Raider Boss"]),
    ("super mutants", "Gore and bags of meat outside give them away. They keep hounds.", &["Mutant Hound", "Super Mutant", "Super Mutant Suicider", "Super Mutant Brute", "Super Mutant Master"]),
    ("robots", "Old military or security robots, still on duty.", &["Eyebot", "Protectron", "Mister Gutsy", "Assaultron", "Sentry Bot"]),
    ("scavengers", "Here first, and they'd like to keep it that way.", &["Scavenger", "Wastelander", "Mercenary", "Gunner"]),
];

pub const OBSTACLES: [(&str, &str); 4] = [
    ("Lock", "PER + Lockpick, or the key. A bad old lock has more complications."),
    ("Electronic lock", "INT + Science at its terminal, or the password."),
    ("Collapsed", "PER + Survival for a way around, or STR or AGI + Athletics to get through."),
    ("Barricade", "STR + Athletics to clear it."),
];

/// (name, text, whether it's always there)
pub const HAZARDS: [(&str, &str, bool); 6] = [
    ("Radiation", "Radiation damage.", true),
    ("Toxic air", "Poison damage; a gas mask may help.", true),
    ("Extreme heat or cold", "Energy damage.", true),
    ("Unstable building", "Physical damage when something comes down: on a failed search or a complication.", false),
    ("Gas and sparks", "Energy damage when it goes up: on a failed search or a complication.", false),
    ("Trap", "Physical damage. Once seen it's an obstacle: AGI + Small Guns, Survival or Explosives, difficulty 2, disarms it; failing sets it off.", false),
];

/// What can be found in a place, besides the GM's own tables.
pub const TABLES: [&str; 17] = [
    WEAPONS, "core_ranged", "core_melee", "core_thrown", "core_ammo", "core_armor", "core_clothing", "core_food", "core_beverages", "core_chems", "core_oddities", "core_junk",
    "core_nuka_cola", "atom_winter_wasteland", "atom_boston_sewers", "atom_glowing_sea", "atom_whately",
];

/// PER + Survival: (target, critical up to).
pub fn survival(r: &CharacterRecord, facts: &CharacterFacts) -> (u32, u32) {
    let per = effective_facts(facts).special[Attribute::Perception];
    let rank = r.skill_ranks.as_ref().map(|s| s[Skill::Survival]).unwrap_or(0);
    let tagged = r.tags.iter().any(|(s, _)| *s == Skill::Survival);
    ((i64::from(per) + i64::from(rank)).max(0) as u32, if tagged { (rank as u32).max(1) } else { 1 })
}

pub fn difficulty_of(l: &Location) -> u32 {
    l.difficulty.unwrap_or(l.degree as u32)
}

pub fn minutes_of(l: &Location) -> u32 {
    l.minutes.unwrap_or(SCALES[l.scale].minutes)
}

/// "average residential, partly searched, level 5"
pub fn summary(l: &Location) -> String {
    format!("{} {}, {}, level {}", SCALES[l.scale].name, category(&l.category).name, DEGREES[l.degree], l.level)
}

pub fn new_line(table: &str, min: u32, max: u32) -> LootLine {
    LootLine { table: table.into(), min, max, ..Default::default() }
}

/// What's there, by its kind, scale and degree.
pub fn stocked(l: &Location, rng: &mut Rng) -> Vec<LootLine> {
    loot_lines(category(&l.category), l.scale, l.degree, rng).into_iter().map(|(t, min, max)| new_line(t, min, max)).collect()
}

/// Settles what a book leaves to the party: its level and numbers.
pub fn settle(l: &mut Location, (pcs, party_level): (i64, i64), rng: &mut Rng) {
    if l.level == 0 {
        l.level = party_level;
    }
    for r in l.problems.iter_mut().flat_map(|p| p.who.iter_mut()).filter(|r| r.n.is_none()) {
        r.n = Some(match HowMany::read(&r.count, pcs as u32, rng) {
            Some(HowMany::Book(n) | HowMany::Ours(n)) => n,
            _ => 1,
        });
    }
}

/// The combat dice when a hazard strikes, or for the time of a search.
pub fn strike(p: &Problem, minutes: u32) -> u32 {
    if p.every > 0 {
        p.dice.saturating_mul(minutes.div_ceil(p.every))
    } else {
        p.dice
    }
}

pub fn obstacle(which: usize, level: i64) -> Problem {
    let difficulty = obstacle_difficulty(level);
    let (title, text) = OBSTACLES[which];
    Problem { kind: "obstacle".into(), title: title.into(), text: format!("{text} Difficulty {difficulty}, {}.", time_text(difficulty as u32 * 10)), ..Default::default() }
}

pub fn hazard(which: usize, level: i64) -> Problem {
    let (title, text, always) = HAZARDS[which];
    let (dice, every) = if always { (1, hazard_every(level)) } else { (hazard_dice(level), 0) };
    Problem { kind: "hazard".into(), title: title.into(), text: text.into(), dice, every, ..Default::default() }
}

/// One of the books' traps and hazards.
pub fn listed(which: usize) -> Problem {
    let h = &fallout_core::hazards::HAZARDS[which];
    Problem { kind: "hazard".into(), title: h.name.into(), text: h.summary(), dice: h.dice as u32, ..Default::default() }
}

pub fn residents(npcs: &[NpcSummary], which: usize, l: &Location, pcs: i64) -> Problem {
    let (title, text, names) = RESIDENTS[which];
    let mut found: Vec<&NpcSummary> = names.iter().filter_map(|n| npcs.iter().filter(|x| x.name == *n && x.sourcebook_id != CUSTOM_BOOK).min_by_key(|x| x.sourcebook_id)).collect();
    found.sort_by_key(|n| n.level);
    // the toughest that isn't above the place's level
    let pick = found.iter().rposition(|n| n.level <= l.level).unwrap_or(0);
    let mut npcs: Vec<(String, String)> = found.iter().map(|n| (kind_key(n.kind).to_string(), n.id.clone())).collect();
    if !npcs.is_empty() {
        let first = npcs.remove(pick);
        npcs.insert(0, first);
    }
    let (low, high) = SCALES[l.scale].inhabitants;
    let n = (pcs as u32).clamp(low, high);
    Problem {
        kind: "inhabitants".into(),
        title: title[..1].to_uppercase() + &title[1..],
        text: format!("{text} {} {} place has {low} to {high}.", if SCALES[l.scale].name.starts_with('a') { "An" } else { "A" }, SCALES[l.scale].name),
        who: vec![Resident { npcs, count: n.to_string(), n: Some(n), friendly: false }],
        ..Default::default()
    }
}

/// Somebody can live there.
pub fn livable(l: &Location) -> bool {
    l.scale > 0 && l.level > 0
}

/// A new place: its level and what's in it are rolled.
#[allow(clippy::too_many_arguments)]
pub fn made(party_id: &str, name: &str, kind: &str, scale: usize, degree: usize, problems: bool, party: (i64, i64), npcs: &[NpcSummary], rng: &mut Rng) -> Location {
    let c = category(kind);
    let mut l = Location::new(party_id, if name.trim().is_empty() { c.name } else { name.trim() });
    (l.category, l.scale, l.degree) = (c.key.into(), scale, degree);
    l.level = level(level_dice(party.1, degree), problems, rng);
    l.lines = stocked(&l, rng);
    if problems {
        l.problems.push(match rng.below(3) {
            0 if livable(&l) => residents(npcs, rng.below(RESIDENTS.len() as u32) as usize, &l, party.0),
            1 => hazard(rng.below(HAZARDS.len() as u32) as usize, l.level),
            _ => obstacle(rng.below(OBSTACLES.len() as u32) as usize, l.level),
        });
    }
    l
}

/// A place inside another: smaller, untouched, two levels higher, and locked.
pub fn inside(outer: &Location, rng: &mut Rng) -> Location {
    let safe = outer.scale <= 1;
    let mut l = Location::new(outer.party_id.as_deref().unwrap_or_default(), if safe { "safe" } else { "back room" });
    l.parent = Some(outer.id.clone());
    l.scale = outer.scale.saturating_sub(1);
    l.degree = 0;
    l.category = if safe { "other".into() } else { outer.category.clone() };
    l.level = outer.level + 2;
    l.problems.push(obstacle(0, l.level));
    l.lines = stocked(&l, rng);
    l
}

/// One from the books, with what's inside it.
pub fn from_book(books: &[Location], id: &str, party_id: &str, party: (i64, i64), rng: &mut Rng) -> Vec<Location> {
    let mut copies = copy_location(books, id, party_id);
    copies.iter_mut().for_each(|c| settle(c, party, rng));
    copies
}

/// Another of a party's own, beside it.
pub fn copied(places: &[Location], id: &str, party_id: &str) -> Vec<Location> {
    let mut copies = copy_location(places, id, party_id);
    if let Some(first) = copies.first_mut() {
        first.parent = places.iter().find(|p| p.id == id).and_then(|p| p.parent.clone());
        first.name.push_str(" (copy)");
    }
    copies
}

pub fn rolled_level(l: &Location, party_level: i64, rng: &mut Rng) -> i64 {
    level(level_dice(party_level, l.degree), !l.problems.is_empty(), rng)
}

/// What the dice of a search come to, with everyone's help: (successes,
/// complications, AP).
pub fn outcome(test: &Test, dice: &[u32], help: &[(Test, u32)]) -> (u32, u32, u32) {
    let own = test.result(dice);
    let help: Vec<_> = help.iter().map(|(t, d)| t.result(&[*d])).collect();
    // help only counts when the leader gets somewhere
    let successes = own.successes + if own.successes > 0 { help.iter().map(|r| r.successes).sum() } else { 0 };
    let complications = own.complications + help.iter().map(|r| r.complications).sum::<u32>();
    (successes, complications, successes.saturating_sub(test.difficulty))
}

/// One roll on a line of what's there.
pub fn find(line: &mut LootLine, loot: &Loot, rng: &mut Rng) -> Haul {
    line.taken += 1;
    if line.items.is_empty() {
        let table = if line.table == WEAPONS { WEAPON_TABLES[rng.below(3) as usize] } else { line.table.as_str() };
        return loot.find_on(table, &line.quantity, rng);
    }
    // junk and materials in the order listed: the first is what's plain to see
    let ordered = line.items.iter().all(|i| matches!(i.kind.as_str(), "junk" | "materials"));
    let i = if ordered { 0 } else { rng.below(line.items.len() as u32) as usize };
    let item = line.items.remove(i);
    loot.find_lying(&line.table, &item, rng)
}

/// How many rolls a good search is worth now: the minimum of each line.
pub fn left(l: &Location) -> u32 {
    l.lines.iter().map(|x| x.min.min(x.max.saturating_sub(x.taken))).sum()
}

/// A good search: the minimum of each line, newest first.
pub fn take(l: &mut Location, loot: &Loot, rng: &mut Rng) -> Vec<Haul> {
    l.searches += 1;
    let mut found = Vec::new();
    for line in &mut l.lines {
        for _ in 0..line.min.min(line.max.saturating_sub(line.taken)) {
            found.insert(0, find(line, loot, rng));
        }
    }
    found
}

/// New people moved in, time has passed: what's rolled for can be found again.
pub fn fresh(l: &mut Location) {
    l.closed = false;
    l.searches = 0;
    for line in l.lines.iter_mut() {
        // what still lies there waits; what was all found is rolled for now
        if line.items.is_empty() && line.taken > 0 && !line.table.is_empty() {
            line.taken = 0;
        }
    }
}
