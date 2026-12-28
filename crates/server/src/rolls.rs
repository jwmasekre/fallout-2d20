//! Rolling on the loot and encounter tables, for the GM in a browser (8.13.0).
//! What was rolled stays with the party, so another device shows it too; the
//! encounter deck is the one the desktop app draws from.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::Json;
use fallout_core::dice_pool::{combat_dice, combat_total};
use fallout_core::encounter_tables::{difficulty_text, follow, roll, Hit};
use fallout_core::loot::chance;
use fallout_core::Rng;
use fallout_db::casting::{self, Found, CHECKED};
use fallout_db::finds::{finds_from, finds_json, Haul};
use fallout_db::Db;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::fights::{going, party_name, set_up, Person, SetUp};
use crate::finds::{self, gm_book, takers, Find, FindAct, GmBook, Taker, MOST};
use crate::places::{no, people, rng, sound, Answered, Did, Roll};
use crate::session::{Gm, User};
use crate::sheet::{remember, remembered, Known};
use crate::{secrets, Answer, App, Shared};

// ---------------------------------------------------------------- the tables

#[derive(Serialize)]
struct Result_ {
    text: String,
    remark: String,
    /// Another table it leads to.
    target: Option<String>,
}

#[derive(Serialize)]
struct Row {
    /// For an encounter table: to use this result.
    value: u32,
    roll: String,
    chance: String,
    results: Vec<Result_>,
}

#[derive(Serialize)]
struct Table {
    id: String,
    name: String,
    category: String,
    d20s: u32,
    deck: bool,
    /// Starts with a combat die, to see if anything happens.
    check: bool,
    note: String,
    rows: Vec<Row>,
}

#[derive(Serialize)]
pub struct Tables {
    loot: Vec<Table>,
    encounters: Vec<Table>,
}

fn percent(p: f64) -> String {
    let p = p * 100.0;
    if p >= 10.0 {
        format!("{p:.0}%")
    } else if p >= 1.0 {
        format!("{p:.1}%")
    } else {
        format!("{p:.2}%")
    }
}

fn heading(category: &str) -> String {
    match category {
        "custom" => "your own",
        "publications" => "books and magazines",
        "legendary" => "legendary properties",
        "travel" => "on the road",
        "camp" => "camps and strangers",
        "complications" => "journeys",
        other => other,
    }
    .into()
}

fn between(low: u32, high: u32) -> String {
    if low == high { low.to_string() } else { format!("{low}-{high}") }
}

pub async fn tables(State(app): State<Shared>, _: Gm) -> Answer<Json<Tables>> {
    let book = gm_book(&app, &app.game().await?).await?;
    let loot = book.tables.iter().map(|t| {
        let mut rows: Vec<Row> = Vec::new();
        let mut last = None;
        for r in &t.rows {
            if last != Some((r.low, r.high)) {
                last = Some((r.low, r.high));
                let (roll, chance) = if t.d20s > 0 { (between(r.low, r.high), percent(chance(t.d20s, r.low, r.high))) } else { Default::default() };
                rows.push(Row { value: r.low, roll, chance, results: Vec::new() });
            }
            let pieces = t.rows.iter().filter(|x| x.one_of && (x.low, x.high) == (r.low, r.high)).count();
            let first = t.rows.iter().find(|x| x.one_of && (x.low, x.high) == (r.low, r.high));
            // pieces of the same armor are one line
            if r.one_of && !first.is_some_and(|f| std::ptr::eq(f, r)) {
                continue;
            }
            let (text, mut remark) = book.loot.describe(r);
            if r.one_of && pieces > 1 {
                remark = [format!("one of {pieces} pieces"), remark].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("; ");
            }
            if let Some(row) = rows.last_mut() {
                row.results.push(Result_ { text, remark, target: r.target.clone() });
            }
        }
        Table { id: t.id.clone(), name: t.name.clone(), category: heading(&t.category), d20s: t.d20s, deck: false, check: false, note: t.note.clone(), rows }
    });
    let encounters = book.encounters.iter().map(|t| {
        let row = |r: &fallout_core::encounter_tables::EncounterRow| Row {
            value: r.low,
            roll: if t.deck { t.value_name(r.low) } else { between(r.low, r.high) },
            chance: if t.deck { String::new() } else { percent(chance(t.d20s.max(1), r.low, r.high)) },
            results: vec![Result_ {
                text: r.title.clone(),
                remark: [r.text.clone(), casting::who_text(&book.codex, r)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" - "),
                target: r.target.clone().filter(|x| *x != t.id),
            }],
        };
        Table {
            id: t.id.clone(),
            name: t.name.clone(),
            category: heading(&t.category),
            d20s: if t.deck { 0 } else { t.d20s.max(1) },
            deck: t.deck,
            check: t.id == CHECKED,
            note: t.note.clone(),
            rows: t.rows.iter().map(row).collect(),
        }
    });
    Ok(Json(Tables { loot: loot.collect(), encounters: encounters.collect() }))
}

// ------------------------------------------------------------ what's on hand

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    finds: Value,
    scene: Vec<Found>,
}

struct Stage<'a> {
    app: &'a App,
    db: Db,
    book: Arc<GmBook>,
    party: String,
    people: Vec<Person>,
    finds: Vec<Haul>,
    scene: Vec<Found>,
    out: Vec<u32>,
    rng: Rng,
}

#[derive(Serialize)]
pub struct Who {
    pub name: String,
    pub text: String,
    pub n: u32,
    pub on: bool,
    /// Others it could be.
    pub choices: Vec<String>,
    pub pick: usize,
    /// About the number, or that they're friendly.
    pub remark: String,
}

#[derive(Serialize)]
struct Scene {
    /// From the end.
    at: usize,
    title: String,
    text: String,
    /// "something out there 12 > raiders 4"
    path: String,
    /// A card that's out of the deck.
    card: Option<u32>,
    who: Vec<Who>,
}

#[derive(Serialize)]
pub struct Shown {
    rev: String,
    party: String,
    finds: Vec<Find>,
    takers: Vec<Taker>,
    scene: Vec<Scene>,
    /// How hard a fight it would be.
    worth: String,
    fighting: bool,
    out: Vec<u32>,
    /// Fights it could be added to.
    fights: Vec<(String, String)>,
}

pub fn levels(people: &[Person]) -> (i64, i64) {
    casting::party_size(&people.iter().map(|p| i64::from(p.r.level)).collect::<Vec<_>>())
}

impl<'a> Stage<'a> {
    async fn set(app: &'a App, party: &str) -> Answer<Stage<'a>> {
        let db = app.game().await?;
        party_name(&db, party).await?;
        let book = gm_book(app, &db).await?;
        let people = people(&db, &book.book, party).await?;
        let text: Option<String> = sqlx::query_scalar("SELECT rolls FROM rolls WHERE party_id = ?1").bind(party).fetch_optional(&app.accounts).await?;
        let mut kept: Kept = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        // (the GM may have changed a table since)
        kept.scene.retain(|f| casting::row(&book.encounters, &f.hit).is_some());
        let out = db.deck_out(party).await?;
        Ok(Stage { app, party: party.into(), people, finds: finds_from(&kept.finds), scene: kept.scene, out, rng: rng(), db, book })
    }

    async fn shown(&self) -> Answer<Shown> {
        let book = &self.book;
        let who = |c: &casting::Cast| {
            let npc = casting::npc(&book.codex, &c.group, c.pick)?;
            let remark = if c.group.friendly {
                "not looking for a fight"
            } else if c.touched {
                ""
            } else {
                match c.how {
                    fallout_core::encounter_tables::HowMany::Fit => "enough for an average fight",
                    fallout_core::encounter_tables::HowMany::Ours(_) => "the number is ours",
                    fallout_core::encounter_tables::HowMany::Book(_) => "",
                }
            };
            let choices = if c.group.npcs.len() > 1 {
                (0..c.group.npcs.len()).map(|i| casting::npc(&book.codex, &c.group, i).map_or("?".into(), |n| format!("{} (level {}, {} XP)", n.name, n.level, n.xp))).collect()
            } else {
                Vec::new()
            };
            Some(Who { name: npc.name.clone(), text: format!("level {}, {} XP", npc.level, npc.xp), n: c.n, on: c.on, choices, pick: c.pick, remark: remark.into() })
        };
        let scene = self.scene.iter().enumerate().filter_map(|(i, f)| {
            let (t, row) = casting::row(&book.encounters, &f.hit)?;
            let step = |(id, v): &(String, u32)| {
                let t = book.encounters.iter().find(|t| t.id == *id)?;
                Some(format!("{} {}", t.name.to_lowercase(), t.value_name(*v)))
            };
            Some(Scene {
                at: self.scene.len() - 1 - i,
                title: row.title.clone(),
                text: row.text.clone(),
                path: f.hit.path.iter().filter_map(step).collect::<Vec<_>>().join(" > "),
                card: (t.deck && self.out.contains(&f.hit.value())).then(|| f.hit.value()),
                // (one that's gone from the codex keeps its place)
                who: f.cast.iter().map(|c| who(c).unwrap_or(Who { name: "somebody who's not in the codex".into(), text: String::new(), n: c.n, on: false, choices: Vec::new(), pick: 0, remark: String::new() })).collect(),
            })
        });
        let xp = casting::worth(&book.codex, &self.scene);
        let mut now = Shown {
            rev: String::new(),
            party: party_name(&self.db, &self.party).await?,
            finds: finds::shown(&book.loot, &self.finds),
            takers: takers(book, &self.people),
            scene: scene.collect(),
            worth: if xp > 0 { difficulty_text(xp, levels(&self.people)) } else { String::new() },
            fighting: !casting::fighters(&book.codex, &self.scene).is_empty(),
            out: self.out.clone(),
            fights: going(self.app, &self.party).await?,
        };
        now.rev = secrets::hash(&serde_json::to_string(&now).map_err(crate::broken)?)[..22].to_string();
        Ok(now)
    }

    async fn save(&self) -> Answer<()> {
        let kept = Kept { finds: finds_json(&self.finds), scene: self.scene.clone() };
        let text = serde_json::to_string(&kept).map_err(crate::broken)?;
        sqlx::query("INSERT INTO rolls (party_id, rolls) VALUES (?1, ?2) ON CONFLICT (party_id) DO UPDATE SET rolls = ?2").bind(&self.party).bind(text).execute(&self.app.accounts).await?;
        if self.db.deck_out(&self.party).await? != self.out {
            self.db.set_deck_out(&self.party, &self.out).await?;
        }
        Ok(())
    }

    /// Adds results to what's happening; `None` when nothing came up.
    fn add(&mut self, hits: Vec<Hit>) -> Option<()> {
        let party = levels(&self.people);
        let new: Vec<Found> = hits.into_iter().filter_map(|h| casting::found_of(&self.book.encounters, &self.book.codex, h, party, &mut self.rng)).collect();
        let some = !new.is_empty();
        self.scene.extend(new);
        some.then_some(())
    }

    async fn act(&mut self, user: &User, act: &Act) -> Answer<Did> {
        let mut did = Did::default();
        let book = self.book.clone();
        let gone = || no("that isn't there any more");
        match act {
            Act::Loot { table, times } => {
                if !book.loot.tables.tables.contains_key(table) {
                    return no("that table isn't there any more");
                }
                for _ in 0..(*times).clamp(1, 20) {
                    let haul = book.loot.find_on(table, "", &mut self.rng);
                    self.finds.insert(0, haul);
                }
                self.finds.truncate(MOST);
            }
            Act::Finds { act } => return finds::act(self.app, &self.db, user, &book.loot, &self.people, &mut self.finds, &mut self.rng, act).await,
            Act::Encounter { table, keep, check, draws } => {
                let Some(t) = book.encounters.iter().find(|t| t.id == *table) else { return no("that table isn't there any more") };
                if !keep && !t.deck {
                    self.scene.clear();
                }
                if *check {
                    let happens = combat_total(&combat_dice(&mut self.rng, 1)).1 > 0;
                    let text = if happens { "an Effect: something happens" } else { "no Effect: nothing happens" };
                    did.roll = Some(Roll { dice: Vec::new(), text: text.into(), passed: happens, to: None });
                    if !happens {
                        return Ok(did);
                    }
                }
                for _ in 0..if t.deck { (*draws).clamp(1, 5) } else { 1 } {
                    if self.scene.len() >= MOST {
                        return no("that's enough at once: clear some first");
                    }
                    let hits = roll(&book.encounters, table, &mut self.out, &mut self.rng);
                    if self.add(hits).is_none() {
                        return no(if t.deck { "the deck is empty: put some cards back" } else { "nothing on the table for that roll" });
                    }
                }
            }
            Act::Use { table, value } => {
                let Some(t) = book.encounters.iter().find(|t| t.id == *table).filter(|t| t.at(*value).is_some()) else { return gone() };
                if t.deck {
                    if !self.out.contains(value) {
                        self.out.push(*value);
                    }
                    self.scene.retain(|f| (f.hit.table(), f.hit.value()) != (table.as_str(), *value));
                } else {
                    self.scene.clear();
                }
                let hits = follow(&book.encounters, vec![(table.clone(), *value)], &mut self.out, &mut self.rng);
                self.add(hits);
            }
            Act::Card { card, out } => {
                if !(1..=52).contains(card) {
                    return gone();
                }
                self.out.retain(|c| c != card);
                if *out {
                    self.out.push(*card);
                } else {
                    let deck = |id: &str| book.encounters.iter().any(|t| t.deck && t.id == id);
                    self.scene.retain(|f| !(deck(f.hit.table()) && f.hit.value() == *card));
                }
            }
            Act::Shuffle => self.out.clear(),
            Act::Quiet => self.scene.clear(),
            Act::Skip { at, title } => {
                let Some(i) = self.happening(*at, title) else { return gone() };
                self.scene.remove(i);
            }
            Act::Cast { at, title, who, n, on, pick } => {
                let party = levels(&self.people);
                let Some(i) = self.happening(*at, title) else { return gone() };
                let Some(c) = self.scene[i].cast.get_mut(*who) else { return gone() };
                if let Some(n) = n {
                    (c.n, c.touched) = ((*n).min(60), true);
                }
                if let Some(on) = on {
                    c.on = *on;
                }
                if let Some(p) = pick {
                    c.pick = (*p).min(c.group.npcs.len().saturating_sub(1));
                }
                if n.is_some() || pick.is_some() {
                    casting::fill(&book.codex, &mut self.scene[i], party);
                }
            }
            Act::Fight { into, with_party } => {
                let (name, notes) = casting::scene(&book.encounters, &self.scene);
                let npcs = casting::fighters(&book.codex, &self.scene);
                did.fight = Some(set_up(self.app, user, SetUp { party: &self.party, into: into.as_deref(), name, notes, with_party: *with_party, npcs }).await?);
            }
        }
        Ok(did)
    }

    fn happening(&self, at: usize, title: &str) -> Option<usize> {
        let i = self.scene.len().checked_sub(at + 1)?;
        (casting::row(&self.book.encounters, &self.scene[i].hit)?.1.title == title).then_some(i)
    }
}

/// `at` is from the end, and `title` what should be there.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Act {
    Loot { table: String, times: u32 },
    Finds { act: FindAct },
    /// `keep`: with what's there. `check`: only if something happens.
    Encounter { table: String, keep: bool, check: bool, draws: u32 },
    /// The GM picks a result.
    Use { table: String, value: u32 },
    /// In or out of the deck.
    Card { card: u32, out: bool },
    Shuffle,
    /// Nothing happens after all.
    Quiet,
    Skip { at: usize, title: String },
    Cast { at: usize, title: String, who: usize, n: Option<u32>, on: Option<bool>, pick: Option<usize> },
    Fight { into: Option<String>, with_party: bool },
}

pub async fn read(State(app): State<Shared>, _: Gm, Path(party): Path<String>, Query(known): Query<Known>) -> Answer<Json<Option<Shown>>> {
    let now = Stage::set(&app, &party).await?.shown().await?;
    Ok(Json((now.rev != known.rev).then_some(now)))
}

#[derive(Deserialize)]
pub struct Play {
    changes: Vec<Act>,
    #[serde(default)]
    once: String,
}

pub async fn play(State(app): State<Shared>, Gm(user): Gm, Path(party): Path<String>, Json(p): Json<Play>) -> Answer<Json<Answered<Shown>>> {
    sound(p.changes.len(), &p.once)?;
    let _writing = app.writing.lock().await;
    let mut stage = Stage::set(&app, &party).await?;
    let once = format!("{} rolls {party} {}", user.id, p.once);
    if !p.once.is_empty() {
        if let Some((_, played, problem)) = remembered(&app, &once).await {
            return Ok(Json(Answered { shown: stage.shown().await?, played, problem }));
        }
    }
    let (mut played, mut problem) = (Vec::new(), None);
    for a in &p.changes {
        let done = match stage.act(&user, a).await {
            Ok(did) => stage.save().await.map(|()| did),
            Err(e) => Err(e),
        };
        match done {
            Ok(did) => played.push(did),
            Err(e) => {
                problem = Some(e.1);
                stage = Stage::set(&app, &party).await?;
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
