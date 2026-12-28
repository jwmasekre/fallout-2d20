//! Places to scavenge, run by the GM from a browser (8.13.0). The rules are the
//! desktop app's (`fallout_db::scavenge`), and either side can make, change and
//! delete them.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::Json;
use fallout_core::dice_pool::{combat_dice, combat_total, d20s, Test};
use fallout_core::encounter_tables::difficulty_text;
use fallout_core::hazards::HAZARDS as LISTED;
use fallout_core::scavenging::{category, time_text, CATEGORIES, COMPLICATIONS, DEGREES, SCALES, WEAPONS};
use fallout_core::Rng;
use fallout_db::casting::{kind_key, kind_of};
use fallout_db::finds::{finds_from, finds_json, Haul};
use fallout_db::scavenge::{self, difficulty_of, minutes_of, survival, HAZARDS, OBSTACLES, RESIDENTS};
use fallout_db::{outer_first, Db, Location, NpcKind, NpcSummary, PlaceKind, Problem, Resident};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::fights::{named, party_name, set_up, Person, SetUp};
use crate::finds::{self, gm_book, takers, Find, FindAct, GmBook, Taker};
use crate::places::{forget, no, people, rng, sound, write, Answered, Did, Roll};
use crate::rolls::{levels, Who};
use crate::session::{Gm, User};
use crate::sheet::{remember, remembered, Known};
use crate::{bad, not_found, secrets, Answer, App, Shared};

/// Problems, lines, people in one place.
const MOST: usize = 60;
const TEXT: usize = 5_000;

// ------------------------------------------------------------------ the list

#[derive(Serialize)]
pub struct Line {
    id: String,
    name: String,
    text: String,
    /// "3 of 12 found", or that it's searched out.
    found: String,
    /// Problems left.
    news: String,
    /// How deep it's inside others.
    depth: usize,
}

#[derive(Serialize)]
pub struct Choice {
    key: String,
    name: String,
}

#[derive(Serialize)]
pub struct Places {
    places: Vec<Line>,
    books: Vec<Choice>,
    kinds: Vec<Choice>,
    scales: Vec<String>,
    degrees: [&'static str; 4],
}

fn kinds() -> Vec<Choice> {
    CATEGORIES.iter().map(|c| Choice { key: c.key.into(), name: format!("{} ({})", c.name, c.example) }).collect()
}

fn scales() -> Vec<String> {
    SCALES.iter().map(|s| format!("{} ({})", s.name, s.example)).collect()
}

fn line(l: &Location, depth: usize) -> Line {
    let (taken, max): (u32, u32) = (l.lines.iter().map(|x| x.taken).sum(), l.lines.iter().map(|x| x.max).sum());
    let found = if l.empty() {
        "searched out".into()
    } else if l.searches > 0 || taken > 0 {
        format!("{taken} of {max} found")
    } else {
        String::new()
    };
    let news = l.problems.iter().filter(|p| !p.done).map(|p| p.title.to_lowercase()).collect::<Vec<_>>().join(", ");
    Line { id: l.id.clone(), name: l.name.clone(), text: scavenge::summary(l), found, news, depth }
}

/// Those inside `outer`, each with what's inside it after it.
fn below(all: &[Location], outer: Option<&str>, depth: usize, out: &mut Vec<Line>) {
    let here = |l: &&Location| match outer {
        Some(id) => l.parent.as_deref() == Some(id),
        None => !all.iter().any(|o| Some(&o.id) == l.parent.as_ref()),
    };
    for l in all.iter().filter(here) {
        out.push(line(l, depth));
        if depth < 10 {
            below(all, Some(&l.id), depth + 1, out);
        }
    }
}

pub async fn list(State(app): State<Shared>, _: Gm, Path(party): Path<String>) -> Answer<Json<Places>> {
    let db = app.game().await?;
    party_name(&db, &party).await?;
    let book = gm_book(&app, &db).await?;
    let mut places = Vec::new();
    below(&db.locations(&party).await?, None, 0, &mut places);
    let books = book.places.iter().filter(|b| b.parent.is_none()).map(|b| {
        let inside = book.places.iter().filter(|c| c.parent.as_ref() == Some(&b.id)).count();
        let level = if b.level == 0 { "the party's level".to_string() } else { format!("level {}", b.level) };
        Choice { key: b.id.clone(), name: format!("{} ({level}{})", b.name, if inside > 0 { format!(", {inside} inside") } else { String::new() }) }
    });
    Ok(Json(Places { places, books: books.collect(), kinds: kinds(), scales: scales(), degrees: DEGREES }))
}

/// A new place: by its kind, or one of these three.
#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
pub struct New {
    name: String,
    kind: String,
    scale: usize,
    degree: usize,
    problems: bool,
    /// From the books, by its id there.
    book: Option<String>,
    /// Inside this one.
    inside: Option<String>,
    /// Another like this one.
    copy: Option<String>,
}

pub async fn create(State(app): State<Shared>, _: Gm, Path(party): Path<String>, Json(n): Json<New>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    party_name(&db, &party).await?;
    let book = gm_book(&app, &db).await?;
    let size = levels(&people(&db, &book.book, &party).await?);
    let all = db.locations(&party).await?;
    let mut rng = rng();
    let new = if let Some(id) = &n.book {
        scavenge::from_book(&book.places, id, &party, size, &mut rng)
    } else if let Some(id) = &n.copy {
        scavenge::copied(&all, id, &party)
    } else if let Some(id) = &n.inside {
        let outer = all.iter().find(|l| l.id == *id).ok_or_else(not_found)?;
        if outer.scale == 0 {
            return Err(bad("nothing fits inside that"));
        }
        vec![scavenge::inside(outer, &mut rng)]
    } else {
        if n.scale > 3 || n.degree > 3 || !CATEGORIES.iter().any(|c| c.key == n.kind) {
            return Err(bad("there's no such place"));
        }
        vec![scavenge::made(&party, &named(&n.name, String::new())?, &n.kind, n.scale, n.degree, n.problems, size, &book.npcs, &mut rng)]
    };
    let first = new.first().ok_or_else(not_found)?.id.clone();
    for l in &new {
        db.save_location(l).await?;
    }
    Ok(Json(json!({ "id": first })))
}

/// With what's inside it, the innermost first (see `web_sync`'s `Run`).
pub async fn remove(State(app): State<Shared>, _: Gm, Path(id): Path<String>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    remove_all(&app, &db, &id).await
}

/// One, and what's inside it.
pub async fn remove_all(app: &App, db: &Db, id: &str) -> Answer<Json<Value>> {
    let party = db.location(id).await?.party_id.unwrap_or_default();
    let mut gone = vec![id.to_string()];
    for l in outer_first(db.locations(&party).await?) {
        if l.parent.as_ref().is_some_and(|p| gone.contains(p)) {
            gone.push(l.id);
        }
    }
    db.delete_location(id).await?;
    for id in gone.iter().rev() {
        let _ = forget(app, PlaceKind::Location, id, &party).await?;
    }
    Ok(Json(json!({})))
}

// ----------------------------------------------------------------- the place

struct Stage<'a> {
    app: &'a App,
    db: Db,
    book: Arc<GmBook>,
    party: String,
    l: Location,
    finds: Vec<Haul>,
    people: Vec<Person>,
    rng: Rng,
}

#[derive(Serialize)]
struct Trouble {
    kind: String,
    title: String,
    text: String,
    done: bool,
    dice: u32,
    every: u32,
    /// The combat dice when it strikes, or during a search.
    strike: u32,
    who: Vec<Who>,
    worth: String,
}

#[derive(Serialize)]
struct Kept {
    table: String,
    name: String,
    text: String,
    min: u32,
    max: u32,
    taken: u32,
}

#[derive(Serialize)]
struct Searcher {
    id: String,
    name: String,
    target: u32,
}

#[derive(Serialize)]
pub struct Shown {
    rev: String,
    id: String,
    party_id: String,
    party: String,
    name: String,
    text: String,
    about: String,
    kind: String,
    scale: usize,
    degree: usize,
    level: i64,
    difficulty: u32,
    complication: u32,
    minutes: u32,
    time: String,
    searches: u32,
    closed: bool,
    empty: bool,
    /// Rolls a good search is worth now.
    left: u32,
    problems: Vec<Trouble>,
    lines: Vec<Kept>,
    outer: Option<(String, String)>,
    inside: Vec<Line>,
    finds: Vec<Find>,
    takers: Vec<Taker>,
    searchers: Vec<Searcher>,
    // to choose from
    kinds: Vec<Choice>,
    scales: Vec<String>,
    degrees: [&'static str; 4],
    tables: Vec<Choice>,
    residents: Vec<&'static str>,
    obstacles: Vec<&'static str>,
    hazards: Vec<&'static str>,
    listed: Vec<&'static str>,
}

impl<'a> Stage<'a> {
    async fn set(app: &'a App, id: &str) -> Answer<Stage<'a>> {
        let db = app.game().await?;
        let l = db.location(id).await?;
        let book = gm_book(app, &db).await?;
        let party = l.party_id.clone().unwrap_or_default();
        let people = people(&db, &book.book, &party).await?;
        Ok(Stage { app, party, finds: finds_from(&l.haul), l, people, rng: rng(), db, book })
    }

    fn npc(&self, r: &Resident, i: usize) -> Option<&NpcSummary> {
        let (kind, id) = r.npcs.get(i)?;
        self.book.codex.get(&(kind_of(kind), id.clone()))
    }

    fn trouble(&self, p: &Problem) -> Trouble {
        let one = |n: &NpcSummary| format!("{} (level {}, {} XP)", n.name, n.level, n.xp);
        let who = |r: &Resident| {
            let npc = self.npc(r, 0);
            Who {
                name: npc.map_or("somebody who's not in the codex".into(), |n| n.name.clone()),
                text: npc.map_or(String::new(), |n| format!("level {}, {} XP", n.level, n.xp)),
                n: r.n.unwrap_or(1),
                on: true,
                choices: if r.npcs.len() > 1 { (0..r.npcs.len()).map(|i| self.npc(r, i).map_or("?".into(), one)).collect() } else { Vec::new() },
                pick: 0,
                remark: if r.friendly { "not looking for a fight".into() } else { String::new() },
            }
        };
        let xp: i64 = p.who.iter().filter(|r| !r.friendly).filter_map(|r| Some(self.npc(r, 0)?.xp * i64::from(r.n.unwrap_or(1)))).sum();
        Trouble {
            kind: p.kind.clone(),
            title: p.title.clone(),
            text: p.text.clone(),
            done: p.done,
            dice: p.dice,
            every: p.every,
            strike: scavenge::strike(p, minutes_of(&self.l)),
            who: p.who.iter().map(who).collect(),
            worth: if xp > 0 { difficulty_text(xp, levels(&self.people)) } else { String::new() },
        }
    }

    fn table_name(&self, id: &str) -> String {
        if id == WEAPONS { "Weapons (any)".into() } else { self.book.loot.table_name(id).into() }
    }

    async fn shown(&self) -> Answer<Shown> {
        let l = &self.l;
        let all = self.db.locations(&self.party).await?;
        let mut inside = Vec::new();
        below(&all, Some(&l.id), 0, &mut inside);
        let kept = |x: &fallout_db::LootLine| Kept {
            name: self.table_name(&x.table),
            table: x.table.clone(),
            text: [if x.items.is_empty() { x.quantity.clone() } else { x.items.iter().map(|i| self.book.loot.lying_name(i)).collect::<Vec<_>>().join(", ") }, x.label.clone()]
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join("; "),
            min: x.min,
            max: x.max,
            taken: x.taken,
        };
        let mut searchers: Vec<Searcher> = self.people.iter().map(|p| Searcher { id: p.r.id.clone(), name: p.r.name.clone(), target: survival(&p.r, &p.facts).0 }).collect();
        // the best at it first: who leads, unless the GM says otherwise
        searchers.sort_by_key(|s| std::cmp::Reverse(s.target));
        let own = self.book.tables.iter().filter(|t| t.sourcebook_id == fallout_core::custom_tables::CUSTOM).map(|t| t.id.as_str());
        let mut now = Shown {
            rev: String::new(),
            id: l.id.clone(),
            party: party_name(&self.db, &self.party).await?,
            party_id: self.party.clone(),
            name: l.name.clone(),
            text: scavenge::summary(l),
            about: l.about.clone(),
            kind: category(&l.category).key.into(),
            scale: l.scale,
            degree: l.degree,
            level: l.level,
            difficulty: difficulty_of(l),
            complication: l.complication,
            minutes: minutes_of(l),
            time: time_text(minutes_of(l)),
            searches: l.searches,
            closed: l.closed,
            empty: l.empty(),
            left: scavenge::left(l),
            problems: l.problems.iter().map(|p| self.trouble(p)).collect(),
            lines: l.lines.iter().map(kept).collect(),
            outer: all.iter().find(|o| Some(&o.id) == l.parent.as_ref()).map(|o| (o.id.clone(), o.name.clone())),
            inside,
            finds: finds::shown(&self.book.loot, &self.finds),
            takers: takers(&self.book, &self.people),
            searchers,
            kinds: kinds(),
            scales: scales(),
            degrees: DEGREES,
            tables: own.chain(scavenge::TABLES).map(|t| Choice { key: t.into(), name: self.table_name(t) }).collect(),
            residents: if scavenge::livable(l) { RESIDENTS.iter().map(|r| r.0).collect() } else { Vec::new() },
            obstacles: OBSTACLES.iter().map(|o| o.0).collect(),
            hazards: HAZARDS.iter().map(|h| h.0).collect(),
            listed: LISTED.iter().map(|h| h.name).collect(),
        };
        now.rev = secrets::hash(&serde_json::to_string(&now).map_err(crate::broken)?)[..22].to_string();
        Ok(now)
    }

    async fn save(&mut self) -> Answer<()> {
        self.l.haul = finds_json(&self.finds);
        if self.db.location(&self.l.id).await? != self.l {
            self.db.save_location(&self.l).await?;
        }
        Ok(())
    }
}

/// One thing done with a place. `at` is a place in a list, and `title` or
/// `table` what should be there.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Act {
    Name { name: String },
    /// `was`: what it looked like when the writing began.
    About { was: String, text: String },
    /// What it's like; only what's there changes.
    Is { kind: Option<String>, scale: Option<usize>, degree: Option<usize>, difficulty: Option<u32>, complication: Option<u32>, minutes: Option<u32> },
    Level { by: i64 },
    RollLevel,
    /// Rolls again what's there.
    Restock,
    /// "residents", "obstacles", "hazards" or "listed", and which.
    Problem { from: String, which: usize },
    Solved { at: usize, title: String, on: bool },
    Reword { at: usize, title: String, to: String, text: String },
    Danger { at: usize, title: String, dice: u32, every: u32 },
    TakeOut { at: usize, title: String },
    /// It strikes: rolls its damage.
    Strike { at: usize, title: String },
    Who { at: usize, title: String, who: usize, n: Option<u32>, pick: Option<usize> },
    Leaves { at: usize, title: String, who: usize },
    Joins { at: usize, title: String, kind: NpcKind, id: String },
    Fight { at: usize, title: String },
    Line { at: usize, table: String, min: u32, max: u32 },
    AddLine { table: String },
    DropLine { at: usize, table: String },
    /// Rolls PER + Survival. Dice that are there stay as they fell.
    Search { leader: String, dice: Vec<Option<u32>>, help: Vec<(String, Option<u32>)> },
    /// What a good search finds. `searches`: how many there were, so that two
    /// devices don't take it twice.
    Take { searches: u32 },
    /// One more roll on a line.
    More { at: usize, table: String },
    Closed { on: bool },
    Fresh,
    Finds { act: FindAct },
}

/// The dice of a search, for the page to show and roll one again.
#[derive(Serialize)]
struct Searched {
    dice: Vec<u32>,
    /// (id, name, die, successes)
    help: Vec<(String, String, u32, u32)>,
    text: String,
    passed: bool,
    ap: u32,
    /// For each complication, one of these.
    complications: u32,
    trouble: Vec<&'static str>,
}

#[derive(Serialize)]
struct Done {
    #[serde(flatten)]
    did: Did,
    search: Option<Searched>,
}

impl From<Did> for Done {
    fn from(did: Did) -> Done {
        Done { did, search: None }
    }
}

fn sound_dice(dice: impl Iterator<Item = Option<u32>>) -> bool {
    dice.flatten().all(|d| (1..=20).contains(&d))
}

impl Stage<'_> {
    async fn act(&mut self, user: &User, act: &Act) -> Answer<Done> {
        let mut did = Did::default();
        let book = self.book.clone();
        let gone = || Ok(no("that isn't there any more")?.into());
        let refuse = |why: &str| Ok(no(why)?.into());
        // the problem that's meant
        if let Act::Solved { at, title, .. }
        | Act::Reword { at, title, .. }
        | Act::Danger { at, title, .. }
        | Act::TakeOut { at, title }
        | Act::Strike { at, title }
        | Act::Who { at, title, .. }
        | Act::Leaves { at, title, .. }
        | Act::Joins { at, title, .. }
        | Act::Fight { at, title } = act
        {
            if self.l.problems.get(*at).is_none_or(|p| p.title != *title) {
                return gone();
            }
        }
        if let Act::Line { at, table, .. } | Act::DropLine { at, table } | Act::More { at, table } = act {
            if self.l.lines.get(*at).is_none_or(|x| x.table != *table) {
                return gone();
            }
        }
        let l = &mut self.l;
        match act {
            Act::Name { name } => l.name = named(name, l.name.clone())?,
            Act::About { was, text } => did.refused = write(&mut l.about, was, text),
            Act::Is { kind, scale, degree, difficulty, complication, minutes } => {
                if let Some(k) = kind.as_ref().filter(|k| CATEGORIES.iter().any(|c| c.key == **k)) {
                    l.category = k.clone();
                }
                if let Some(s) = scale {
                    l.scale = (*s).min(3);
                }
                if let Some(d) = degree {
                    l.degree = (*d).min(3);
                }
                if let Some(d) = difficulty {
                    l.difficulty = Some((*d).min(5)).filter(|d| *d != l.degree as u32);
                }
                if let Some(c) = complication {
                    l.complication = (*c).clamp(10, 20);
                }
                if let Some(m) = minutes {
                    l.minutes = Some((*m).clamp(1, 1440)).filter(|m| *m != SCALES[l.scale].minutes);
                }
            }
            Act::Level { by } => l.level = l.level.saturating_add(*by).clamp(0, 40),
            Act::RollLevel => l.level = scavenge::rolled_level(l, levels(&self.people).1, &mut self.rng),
            Act::Restock => l.lines = scavenge::stocked(l, &mut self.rng),
            Act::Problem { from, which } => {
                if l.problems.len() >= MOST {
                    return refuse("that's enough trouble for one place");
                }
                let there = |n: usize| *which < n;
                let p = match from.as_str() {
                    "residents" if there(RESIDENTS.len()) && scavenge::livable(l) => scavenge::residents(&book.npcs, *which, l, levels(&self.people).0),
                    "obstacles" if there(OBSTACLES.len()) => scavenge::obstacle(*which, l.level),
                    "hazards" if there(HAZARDS.len()) => scavenge::hazard(*which, l.level),
                    "listed" if there(LISTED.len()) => scavenge::listed(*which),
                    _ => return refuse("that can't be here"),
                };
                l.problems.push(p);
            }
            Act::Solved { at, on, .. } => l.problems[*at].done = *on,
            Act::Reword { at, to, text, .. } => {
                if text.chars().count() > TEXT {
                    return refuse("that's too long");
                }
                let p = &mut l.problems[*at];
                (p.title, p.text) = (named(to, p.title.clone())?, text.clone());
            }
            Act::Danger { at, dice, every, .. } => {
                let p = &mut l.problems[*at];
                p.dice = (*dice).min(20);
                // (one that's always there, or one that strikes now and then: it stays that)
                if p.every > 0 {
                    p.every = (*every).clamp(1, 120);
                }
            }
            Act::TakeOut { at, .. } => {
                l.problems.remove(*at);
            }
            Act::Strike { at, .. } => {
                let faces = combat_dice(&mut self.rng, scavenge::strike(&l.problems[*at], minutes_of(l)).min(200));
                let (total, effects) = combat_total(&faces);
                let text = format!("{total} damage, {effects} Effect{}", if effects == 1 { "" } else { "s" });
                did.roll = Some(Roll { dice: Vec::new(), text, passed: true, to: None });
            }
            Act::Who { at, who, n, pick, .. } => {
                let Some(r) = l.problems[*at].who.get_mut(*who) else { return gone() };
                if let Some(n) = n {
                    r.n = Some((*n).min(60));
                }
                if let Some(p) = pick.filter(|p| *p < r.npcs.len()) {
                    r.npcs.swap(0, p);
                }
            }
            Act::Leaves { at, who, .. } => {
                if *who >= l.problems[*at].who.len() {
                    return gone();
                }
                l.problems[*at].who.remove(*who);
            }
            Act::Joins { at, kind, id, .. } => {
                if !book.codex.contains_key(&(*kind, id.clone())) {
                    return refuse("that NPC isn't in the codex any more");
                }
                let who = &mut l.problems[*at].who;
                if who.len() >= MOST {
                    return refuse("that's too many");
                }
                who.push(Resident { npcs: vec![(kind_key(*kind).into(), id.clone())], count: "1".into(), n: Some(1), friendly: false });
            }
            Act::Fight { at, .. } => {
                let p = self.l.problems[*at].clone();
                let going = p.who.iter().filter(|r| r.n != Some(0));
                let npcs = going.filter_map(|r| self.npc(r, 0).map(|n| (n.kind, n.id.clone(), n.name.clone(), i64::from(r.n.unwrap_or(1))))).collect();
                let name = format!("{}: {}", self.l.name, p.title.to_lowercase());
                did.fight = Some(set_up(self.app, user, SetUp { party: &self.party, into: None, name, notes: format!("{}: {}", p.title, p.text), with_party: true, npcs }).await?);
            }
            Act::Line { at, min, max, .. } => {
                let x = &mut l.lines[*at];
                x.max = (*max).clamp(1, 99);
                x.min = (*min).min(x.max);
            }
            Act::AddLine { table } => {
                if l.lines.len() >= MOST || !(table == WEAPONS || book.loot.tables.tables.contains_key(table)) {
                    return refuse("that can't be here");
                }
                l.lines.push(scavenge::new_line(table, 0, 1));
            }
            Act::DropLine { at, .. } => {
                l.lines.remove(*at);
            }
            Act::Search { leader, dice, help } => return Ok(self.search(leader, dice, help)?),
            Act::Take { searches } => {
                if l.searches != *searches {
                    return refuse("somebody searched here just now: look again");
                }
                if l.empty() {
                    return refuse("there's nothing more to find here");
                }
                let mut found = scavenge::take(l, &book.loot, &mut self.rng);
                found.append(&mut self.finds);
                self.finds = found;
                self.finds.truncate(finds::MOST);
            }
            Act::More { at, .. } => {
                let x = &mut l.lines[*at];
                if x.taken >= x.max {
                    return refuse("there's no more of that here");
                }
                let haul = scavenge::find(x, &book.loot, &mut self.rng);
                self.finds.insert(0, haul);
            }
            Act::Closed { on } => l.closed = *on,
            Act::Fresh => scavenge::fresh(l),
            Act::Finds { act } => return Ok(finds::act(self.app, &self.db, user, &book.loot, &self.people, &mut self.finds, &mut self.rng, act).await?.into()),
        }
        Ok(did.into())
    }

    fn search(&mut self, leader: &str, dice: &[Option<u32>], help: &[(String, Option<u32>)]) -> Answer<Done> {
        let enough = (2..=5).contains(&dice.len()) && help.len() <= MOST;
        if !enough || !sound_dice(dice.iter().copied()) || !sound_dice(help.iter().map(|h| h.1)) {
            return Err(bad("those aren't dice for a search"));
        }
        let test = |p: &Person, difficulty| {
            let (target, critical) = survival(&p.r, &p.facts);
            Test { target, critical, complication: self.l.complication, difficulty }
        };
        let find = |id: &str| self.people.iter().find(|p| p.r.id == id);
        let Some(lead) = find(leader).map(|p| test(p, difficulty_of(&self.l))) else { return Ok(no("they aren't in the party any more")?.into()) };
        let helpers: Vec<(&Person, Test, Option<u32>)> = help.iter().filter(|(id, _)| id != leader).filter_map(|(id, die)| find(id).map(|p| (p, test(p, 0), *die))).collect();
        let mut rng = self.rng.clone();
        let mut roll = |die: Option<u32>| die.unwrap_or_else(|| d20s(&mut rng, 1)[0]);
        let dice: Vec<u32> = dice.iter().map(|d| roll(*d)).collect();
        let helped: Vec<(Test, u32)> = helpers.iter().map(|(_, t, d)| (*t, roll(*d))).collect();
        let (successes, complications, ap) = scavenge::outcome(&lead, &dice, &helped);
        let passed = successes >= lead.difficulty;
        let end = if passed { format!("they find something, {ap} AP over") } else { "they find nothing this time".into() };
        let done = Searched {
            help: helpers.iter().zip(&helped).map(|((p, ..), (t, d))| (p.r.id.clone(), p.r.name.clone(), *d, t.result(&[*d]).successes)).collect(),
            text: format!("TN {}, {successes} success{} against difficulty {}: {end}", lead.target, if successes == 1 { "" } else { "es" }, lead.difficulty),
            dice,
            passed,
            ap,
            complications,
            trouble: if complications > 0 { COMPLICATIONS.to_vec() } else { Vec::new() },
        };
        self.rng = rng;
        Ok(Done { did: Did::default(), search: Some(done) })
    }
}

pub async fn read(State(app): State<Shared>, _: Gm, Path(id): Path<String>, Query(known): Query<Known>) -> Answer<Json<Option<Shown>>> {
    let now = Stage::set(&app, &id).await?.shown().await?;
    Ok(Json((now.rev != known.rev).then_some(now)))
}

#[derive(Deserialize)]
pub struct Play {
    changes: Vec<Act>,
    #[serde(default)]
    once: String,
}

pub async fn play(State(app): State<Shared>, Gm(user): Gm, Path(id): Path<String>, Json(p): Json<Play>) -> Answer<Json<Answered<Shown>>> {
    sound(p.changes.len(), &p.once)?;
    let _writing = app.writing.lock().await;
    let mut stage = Stage::set(&app, &id).await?;
    let once = format!("{} search {id} {}", user.id, p.once);
    if !p.once.is_empty() {
        if let Some((_, played, problem)) = remembered(&app, &once).await {
            return Ok(Json(Answered { shown: stage.shown().await?, played, problem }));
        }
    }
    let (mut played, mut problem) = (Vec::new(), None);
    for a in &p.changes {
        let done = match stage.act(&user, a).await {
            Ok(done) => stage.save().await.map(|()| done),
            Err(e) => Err(e),
        };
        match done {
            Ok(done) => played.push(done),
            Err(e) => {
                problem = Some(e.1);
                stage = Stage::set(&app, &id).await?;
                break;
            }
        }
    }
    let played = json!(played);
    if !p.once.is_empty() {
        remember(&app, (once, played.clone(), problem.clone())).await;
    }
    Ok(Json(Answered { shown: stage.shown().await?, played, problem }))
}
