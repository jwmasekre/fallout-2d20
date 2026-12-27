//! A party's standing with factions and places, run by the GM from a browser
//! (8.12.0). The rules are in `fallout_core::faction`; see `places.rs` for how
//! it's kept the same as in the desktop app.

use axum::extract::{Path, Query, State};
use axum::Json;
use fallout_core::dice_pool::{d20s, Test};
use fallout_core::faction::{known, Deed, Faction, RepTest, RATINGS};
use fallout_core::settlement::REPUTATION;
use fallout_core::{Rng, Skill};
use fallout_db::{Db, FactionRecord, PlaceKind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::fights::{named, party_name, Person};
use crate::places::{charisma, forget, no, people, rank_name, rng, skill, sound, write, Answered, Did, Roll};
use crate::session::Gm;
use crate::sheet::{remember, remembered, rulebook, Known};
use crate::{bad, secrets, Answer, App, Shared};

const DEEDS: usize = 100;

#[derive(Deserialize)]
pub struct New {
    /// One of the books' (`Known::key`), or "" for the GM's own.
    key: String,
    name: String,
    place: bool,
}

pub async fn create(State(app): State<Shared>, _: Gm, Path(party): Path<String>, Json(n): Json<New>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    party_name(&db, &party).await?;
    let f = if n.key.is_empty() {
        if n.name.trim().is_empty() {
            return Err(bad("it needs a name"));
        }
        FactionRecord::new(&party, &named(&n.name, String::new())?, Faction::custom(n.place))
    } else {
        let k = known(&n.key).ok_or_else(|| bad("the books don't have that one"))?;
        if db.factions(&party).await?.iter().any(|f| f.state.key == n.key) {
            return Err(bad("that one is there already"));
        }
        FactionRecord::new(&party, k.name, Faction::of(k))
    };
    db.save_faction(&f).await?;
    Ok(Json(json!({ "id": f.id })))
}

pub async fn remove(State(app): State<Shared>, _: Gm, Path(id): Path<String>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let f = db.faction(&id).await?;
    db.delete_faction(&id).await?;
    forget(&app, PlaceKind::Faction, &id, &f.party_id).await
}

struct Stage {
    db: Db,
    f: FactionRecord,
    people: Vec<Person>,
    rng: Rng,
}

/// The party (`who`: None), or a character with a rank of their own.
#[derive(Serialize)]
struct Side {
    who: Option<String>,
    name: String,
    rank: i32,
    meaning: &'static str,
    /// Got help at a cost: pays a rank instead of the next test.
    owes: bool,
    /// The test: "3d20, TN 9, difficulty 2", or why there's none.
    test: String,
    can_roll: bool,
}

#[derive(Serialize)]
struct One {
    id: String,
    name: String,
    own: bool,
}

#[derive(Serialize)]
struct Done {
    good: bool,
    what: String,
    who: String,
}

#[derive(Serialize)]
struct Rating {
    name: &'static str,
    rank: i32,
    text: String,
}

#[derive(Serialize)]
pub struct Shown {
    rev: String,
    id: String,
    party_id: String,
    party: String,
    name: String,
    visible: bool,
    place: bool,
    about: String,
    notes: String,
    /// The books' note on it.
    note: &'static str,
    ranks: Vec<&'static str>,
    sides: Vec<Side>,
    characters: Vec<One>,
    /// What to ask: for them, against them.
    good: Vec<&'static str>,
    bad: Vec<&'static str>,
    deeds: Vec<Done>,
    /// Outlook, defenses and water, for a place that keeps track.
    ratings: Option<Vec<Rating>>,
    log: Vec<String>,
}

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Act {
    Name { name: String },
    Visible { on: bool },
    About { was: String, text: String },
    Notes { was: String, text: String },
    Rank { who: Option<String>, to: i32 },
    /// A rank of their own, apart from the party's.
    Own { who: String, on: bool },
    Deed { good: bool, what: String, who: Option<String> },
    /// `what` should be at that place in the list.
    Undo { at: usize, what: String },
    Clear,
    Track { on: bool },
    Rate { which: usize, by: i32 },
    /// Rolls a reputation test; `Settle` makes it count.
    Test { who: Option<String>, harder: u32 },
    Settle { who: Option<String>, to: i32 },
    /// What they owe for help: a rank, or not.
    Pay { who: Option<String> },
    LetGo { who: Option<String> },
    /// Rolls to ask for help or supplies.
    Ask { who: String, supplies: bool, offers: bool, by_rank: bool, dice: u32 },
    /// They get it anyway, and pay with a rank later.
    AtCost { who: String },
    /// They turned the faction down: -1 rank.
    Refuse { who: String },
}

impl Stage {
    async fn set(app: &App, id: &str) -> Answer<Stage> {
        let db = app.game().await?;
        let f = db.faction(id).await?;
        let people = people(&db, &*rulebook(app, &db).await?, &f.party_id).await?;
        Ok(Stage { db, f, people, rng: rng() })
    }

    fn name_of(&self, who: Option<&str>) -> String {
        match who {
            None => "the party".into(),
            Some(id) => self.people.iter().find(|p| p.r.id == id).map_or_else(|| "someone who left".into(), |p| p.r.name.clone()),
        }
    }

    /// CHA for a test: their own, or the best of the party's.
    fn cha(&self, who: Option<&str>) -> i32 {
        self.people.iter().filter(|p| who.is_none_or(|w| p.r.id == w)).map(charisma).max().unwrap_or(0) as i32
    }

    fn side(&self, who: Option<&str>) -> Side {
        let f = &self.f.state;
        let s = f.standing(who);
        let t = RepTest::new(f, who, self.cha(who), 0);
        let best = if who.is_none() { " (the best)" } else { "" };
        let test = if t.good + t.bad == 0 {
            "nothing to weigh yet".into()
        } else if t.dice() == 0 {
            "nothing done for them means no dice: lower the rank yourself if it's fair".into()
        } else {
            format!("{}d20, CHA {}{best} + rank {}: TN {}, difficulty {}", t.dice(), self.cha(who), t.rank, t.target, t.difficulty)
        };
        Side {
            who: who.map(String::from),
            name: self.name_of(who),
            rank: t.rank,
            meaning: f.meaning(t.rank),
            owes: s.owes,
            can_roll: !s.owes && t.good + t.bad > 0 && t.dice() > 0,
            test,
        }
    }

    async fn shown(&self) -> Answer<Shown> {
        let f = &self.f.state;
        let (good, bad) = f.questions();
        let own = self.people.iter().filter(|p| f.has_own(&p.r.id)).map(|p| self.side(Some(&p.r.id)));
        let ratings = f.ratings.filter(|_| f.place).map(|now| {
            let one = |((name, words, zero), n): (&(&'static str, [&'static str; 6], &'static str), i32)| {
                let rank = n.clamp(0, 5);
                Rating { name, rank, text: if rank == 0 { format!("{}: {zero}", words[0]) } else { words[rank as usize].into() } }
            };
            RATINGS.iter().zip(now).map(one).collect()
        });
        let mut now = Shown {
            rev: String::new(),
            id: self.f.id.clone(),
            party: party_name(&self.db, &self.f.party_id).await?,
            party_id: self.f.party_id.clone(),
            name: self.f.name.clone(),
            visible: self.f.visible,
            place: f.place,
            about: f.about.clone(),
            notes: f.notes.clone(),
            note: f.known().map_or("", |k| k.note),
            ranks: REPUTATION.to_vec(),
            sides: std::iter::once(self.side(None)).chain(own).collect(),
            characters: self.people.iter().map(|p| One { id: p.r.id.clone(), name: p.r.name.clone(), own: f.has_own(&p.r.id) }).collect(),
            good: good.to_vec(),
            bad: bad.to_vec(),
            deeds: f.deeds.iter().map(|d| Done { good: d.good, what: d.what.clone(), who: self.name_of(d.who.as_deref()) }).collect(),
            ratings,
            log: f.log.clone(),
        };
        now.rev = secrets::hash(&serde_json::to_string(&now).map_err(crate::broken)?)[..22].to_string();
        Ok(now)
    }

    /// Somebody's standing: theirs, or the party's. `None`: nobody here.
    fn known(&self, who: Option<&str>) -> bool {
        who.is_none_or(|w| self.people.iter().any(|p| p.r.id == w))
    }

    /// Whose rank changes with this character's.
    fn whose(&self, who: &str) -> String {
        self.name_of(Some(who).filter(|w| self.f.state.has_own(w)))
    }

    fn act(&mut self, act: &Act) -> Answer<Did> {
        let mut did = Did::default();
        let who = match act {
            Act::Rank { who, .. } | Act::Deed { who, .. } | Act::Test { who, .. } | Act::Settle { who, .. } | Act::Pay { who } | Act::LetGo { who } => who.as_deref(),
            Act::Own { who, .. } | Act::Ask { who, .. } | Act::AtCost { who } | Act::Refuse { who } => Some(who.as_str()),
            _ => None,
        };
        if !self.known(who) {
            return no("they aren't in the party any more");
        }
        let name = who.map_or_else(|| self.name_of(None), |w| self.whose(w));
        let cha = self.cha(who);
        let f = &mut self.f.state;
        let rank = f.standing(who).rank.clamp(0, 5);
        match act {
            Act::Name { name } => self.f.name = named(name, self.f.name.clone())?,
            Act::Visible { on } => self.f.visible = *on,
            Act::About { was, text } => did.refused = write(&mut f.about, was, text),
            Act::Notes { was, text } => did.refused = write(&mut f.notes, was, text),
            Act::Rank { to, .. } => f.set_rank(who, &name, *to, "the GM's call"),
            Act::Own { who, on } => f.set_own(who, *on),
            Act::Deed { good, what, who } => {
                let what = named(what, String::new())?;
                if what.is_empty() || f.deeds.len() >= DEEDS {
                    return no("write what they did");
                }
                f.deeds.push(Deed { good: *good, what, who: who.clone() });
            }
            Act::Undo { at, what } => {
                if f.deeds.get(*at).is_none_or(|d| d.what != *what) {
                    return no("that isn't there any more");
                }
                f.deeds.remove(*at);
            }
            Act::Clear => f.deeds.clear(),
            Act::Track { on } => f.ratings = on.then(|| f.ratings.or(f.known().and_then(|k| k.ratings)).unwrap_or([3; 3])),
            Act::Rate { which, by } => {
                let Some(now) = f.ratings.and_then(|r| r.get(*which).copied()) else { return no("that isn't kept track of") };
                f.rate(*which, now.clamp(0, 5) + (*by).clamp(-5, 5));
            }
            Act::Test { harder, .. } => {
                let test = RepTest::new(f, who, cha, (*harder).min(9));
                if f.standing(who).owes || test.good + test.bad == 0 || test.dice() == 0 {
                    return no("there's nothing to roll");
                }
                let dice = d20s(&mut self.rng, test.dice());
                let o = test.outcome(&dice);
                let to = (test.rank + o.change).clamp(0, 5);
                let mut text = format!("{} with {} (difficulty {})", if o.passed { "passed" } else { "failed" }, o.successes, test.difficulty);
                if o.complications > 0 {
                    text.push_str(&format!(", {} complication{}", o.complications, if o.complications == 1 { "" } else { "s" }));
                }
                if o.gm_ap > 0 {
                    text.push_str(&format!(", +{} AP for you", o.gm_ap));
                }
                text.push_str(&if to == test.rank { ". The rank stays".into() } else { format!(". That makes it {}", rank_name(to)) });
                did.roll = Some(Roll { dice, text, passed: o.passed, to: (to != test.rank).then_some(to) });
            }
            Act::Settle { to, .. } => {
                f.set_rank(who, &name, *to, "a reputation test");
                f.standing_mut(who).owes = false;
            }
            Act::Pay { .. } => {
                if !f.standing(who).owes {
                    return no("they don't owe a rank any more");
                }
                f.set_rank(who, &name, rank - 1, "paid for help");
                f.standing_mut(who).owes = false;
            }
            Act::LetGo { .. } => f.standing_mut(who).owes = false,
            Act::Ask { who, supplies, offers, by_rank, dice } => {
                let Some(p) = self.people.iter().find(|p| p.r.id == *who) else { return no("they aren't in the party any more") };
                let (ranks, tagged) = skill(p, if *supplies { Skill::Barter } else { Skill::Speech });
                let difficulty = f.asking(rank, *offers, !supplies);
                if difficulty == 0 {
                    did.roll = Some(Roll { dice: Vec::new(), text: "difficulty 0: they just get it".into(), passed: true, to: None });
                    return Ok(did);
                }
                let plus = if *by_rank { i64::from(rank) } else { ranks };
                let critical = if tagged && !by_rank { ranks.max(1) as u32 } else { 1 };
                let test = Test { target: (i64::from(cha) + plus).max(0) as u32, critical, complication: 20, difficulty };
                let dice = d20s(&mut self.rng, (*dice).clamp(1, 5));
                let passed = test.result(&dice).passed;
                let end = if passed { "they agree" } else { "they say no" };
                did.roll = Some(Roll { text: format!("TN {}: {} (difficulty {difficulty}). {end}", test.target, test.verdict(&dice)), dice, passed, to: None });
            }
            Act::AtCost { .. } => {
                f.standing_mut(who).owes = true;
                did.notes.push(format!("they get it; {name} will pay a rank after this quest"));
            }
            Act::Refuse { .. } => f.set_rank(who, &name, rank - 1, "refused to help"),
        }
        Ok(did)
    }
}

pub async fn read(State(app): State<Shared>, _: Gm, Path(id): Path<String>, Query(k): Query<Known>) -> Answer<Json<Option<Shown>>> {
    let now = Stage::set(&app, &id).await?.shown().await?;
    Ok(Json((now.rev != k.rev).then_some(now)))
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
    let once = format!("{} faction {id} {}", user.id, p.once);
    if !p.once.is_empty() {
        if let Some((_, played, problem)) = remembered(&app, &once).await {
            return Ok(Json(Answered { shown: stage.shown().await?, played, problem }));
        }
    }
    let (mut played, mut problem) = (Vec::new(), None);
    for a in &p.changes {
        match stage.act(a) {
            Ok(did) => played.push(did),
            Err(e) => {
                problem = Some(e.1);
                break;
            }
        }
    }
    stage.db.save_faction(&stage.f).await?;
    let played = serde_json::to_value(played).map_err(crate::broken)?;
    if !p.once.is_empty() {
        remember(&app, (once, played.clone(), problem.clone())).await;
    }
    Ok(Json(Answered { shown: stage.shown().await?, played, problem }))
}
