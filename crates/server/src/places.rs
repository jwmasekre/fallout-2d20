//! A party's settlements, run by the GM from a browser (8.12.0). The rules are
//! the desktop app's (`fallout_db::settle`), and either side can make, change
//! and delete them (`fallout_db::Town`).

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::Json;
use fallout_core::dice_pool::d20s;
use fallout_core::faction::KNOWN;
use fallout_core::settlement::{missing, object, Group, Resident, Settlement, ACTIONS, COMMUNITY_ORGANIZER, CONTRACTOR, OBJECTS, REPUTATION, RUINS, SPECIALTIES, TASKS};
use fallout_core::store::{add_stock, StoreKind};
use fallout_core::trade::sellables;
use fallout_core::{effective_facts, Attribute, Rng, Skill};
use fallout_db::play::{Change, Rulebook, Told};
use fallout_db::settle::{self, plural, Plan, Trading};
use fallout_db::{Db, Deal, PlaceKind, Town};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::fights::{named, npcs, party_name, set_up, Person, SetUp};
use crate::party::members;
use crate::session::{Gm, User};
use crate::sheet::{change, remember, remembered, rulebook, Known, AT_ONCE};
use crate::{bad, not_found, secrets, shops, Answer, App, Shared};

const NOTES: usize = 20_000;
const LABEL: usize = 100;
/// Projects, things built, people who live there.
const MOST: usize = 200;

// ------------------------------------------------------------------ the list

#[derive(Serialize)]
struct Line {
    id: String,
    name: String,
    text: String,
    /// What needs looking at.
    news: String,
    visible: bool,
    /// For factions: a place of their own.
    place: bool,
}

#[derive(Serialize)]
struct Start {
    key: String,
    name: &'static str,
    place: bool,
    text: String,
}

#[derive(Serialize)]
pub struct Places {
    party: String,
    settlements: Vec<Line>,
    factions: Vec<Line>,
    /// What a new settlement can begin as: `RUINS`, from 1.
    ruins: Vec<&'static str>,
    /// The books' factions that aren't there yet.
    known: Vec<Start>,
}

pub fn rank_name(rank: i32) -> String {
    let rank = rank.clamp(0, 5);
    format!("{rank} {}", REPUTATION[rank as usize])
}

pub async fn list(State(app): State<Shared>, _: Gm, Path(party): Path<String>) -> Answer<Json<Places>> {
    let db = app.game().await?;
    let name = party_name(&db, &party).await?;
    let settlements = db.settlements(&party).await?.into_iter().map(|s| Line {
        text: format!("day {}, {}, happiness {}, {}", s.state.day, plural(s.state.people, "settler"), s.state.happiness, REPUTATION[s.state.reputation.clamp(0, 5) as usize]),
        news: s.state.attack_in.map(|d| format!("an attack in {}", plural(d, "day"))).unwrap_or_default(),
        id: s.id,
        name: s.name,
        visible: s.visible,
        place: true,
    });
    let factions = db.factions(&party).await?;
    let known = KNOWN.iter().filter(|k| !factions.iter().any(|f| f.state.key == k.key));
    let known = known.map(|k| Start { key: k.key.into(), name: k.name, place: k.place, text: format!("starts at {}", rank_name(k.start)) }).collect();
    let lines = factions.into_iter().map(|f| Line {
        text: rank_name(f.state.party.rank),
        news: if f.state.deeds.is_empty() { String::new() } else { format!("{} to settle", f.state.deeds.len()) },
        id: f.id,
        name: f.name,
        visible: f.visible,
        place: f.state.place,
    });
    Ok(Json(Places { party: name, settlements: settlements.collect(), factions: lines.collect(), ruins: RUINS.iter().map(|r| r.name).collect(), known }))
}

#[derive(Deserialize)]
pub struct New {
    name: String,
    /// 0: from scratch, then `RUINS`.
    start: usize,
}

pub async fn create(State(app): State<Shared>, _: Gm, Path(party): Path<String>, Json(n): Json<New>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    party_name(&db, &party).await?;
    let ruin = n.start.checked_sub(1).map(|i| RUINS.get(i).ok_or_else(|| bad("there's no such place"))).transpose()?;
    let name = named(&n.name, ruin.map_or("new settlement", |r| r.name).into())?;
    let made = db.create_settlement(&party, &name, &ruin.map_or_else(Settlement::default, |r| (r.make)())).await?;
    Ok(Json(json!({ "id": made.id })))
}

/// Deletes one here, and notes it for the GM's app.
pub async fn forget(app: &App, kind: PlaceKind, id: &str, party: &str) -> Answer<Json<Value>> {
    sqlx::query("INSERT OR REPLACE INTO deleted_places (id, party_id, kind) VALUES (?1, ?2, ?3)").bind(id).bind(party).bind(kind.key()).execute(&app.accounts).await?;
    Ok(Json(json!({})))
}

pub async fn remove(State(app): State<Shared>, _: Gm, Path(id): Path<String>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let s = db.settlement(&id).await?;
    db.delete_settlement(&id).await?;
    forget(&app, PlaceKind::Settlement, &id, &s.party_id).await
}

// ----------------------------------------------------------------- the place

struct Stage<'a> {
    app: &'a App,
    db: Db,
    book: Arc<Rulebook>,
    town: Town,
    people: Vec<Person>,
    organizer: i32,
    contractor: bool,
    rng: Rng,
}

pub fn charisma(p: &Person) -> i64 {
    i64::from(effective_facts(&p.facts).special[Attribute::Charisma])
}

/// Their ranks of a skill, and whether it's tagged.
pub fn skill(p: &Person, skill: Skill) -> (i64, bool) {
    (p.r.skill_ranks.as_ref().map_or(0, |s| i64::from(s[skill])), p.r.tags.iter().any(|(s, _)| *s == skill))
}

pub async fn people(db: &Db, book: &Rulebook, party: &str) -> Answer<Vec<Person>> {
    Ok(members(db, party).await?.into_iter().filter_map(|r| Person::of(book, r)).collect())
}

pub fn rng() -> Rng {
    Rng::new(rand::thread_rng().next_u64())
}

impl<'a> Stage<'a> {
    async fn set(app: &'a App, id: &str) -> Answer<Stage<'a>> {
        let db = app.game().await?;
        let town = db.town(id).await?;
        let book = rulebook(app, &db).await?;
        let people = people(&db, &book, &town.s.party_id).await?;
        let organizer = db.party_perk_rank(&town.s.party_id, COMMUNITY_ORGANIZER).await?;
        let contractor = db.party_perk_rank(&town.s.party_id, CONTRACTOR).await? > 0;
        Ok(Stage { app, db, book, town, people, organizer, contractor, rng: rng() })
    }

    fn name_of(&self, id: &str) -> String {
        self.people.iter().find(|p| p.r.id == id).map_or_else(|| "someone who left".into(), |p| p.r.name.clone())
    }
}

/// A number the GM can change by hand.
fn number<'s>(s: &'s mut Settlement, what: &str) -> Option<(&'s mut i32, i32, i32)> {
    let e = &mut s.extra;
    Some(match what {
        "people" => (&mut s.people, 0, 999),
        "guests" => (&mut s.guests, 0, 999),
        "brahmin" => (&mut s.brahmin, 0, 999),
        "happiness" => (&mut s.happiness, 1, 20),
        "income" => (&mut s.income, 0, 999),
        "more people" => (&mut s.more_people, 0, 999),
        "leader's CHA" => (&mut s.leader_cha, 1, 15),
        "crops with fertilizer" => (&mut s.fertilized, 0, 999),
        "Food" => (&mut e.food, -99, 999),
        "Water" => (&mut e.water, -99, 999),
        "Power" => (&mut e.power, -99, 999),
        "Defense" => (&mut e.defense, -99, 999),
        "beds" => (&mut e.beds, -99, 999),
        "rooms" => (&mut e.rooms, -99, 999),
        "lbs" => (&mut e.storage, -99, 9999),
        _ => return None,
    })
}

/// The people's, then what the place itself gives.
const NUMBERS: [&str; 15] =
    ["people", "guests", "brahmin", "happiness", "income", "more people", "leader's CHA", "crops with fertilizer", "Food", "Water", "Power", "Defense", "beds", "rooms", "lbs"];

fn tick<'s>(s: &'s mut Settlement, what: &str) -> Option<&'s mut bool> {
    Some(match what {
        "mayor's office" => &mut s.mayors_office,
        "trade office" => &mut s.trade_office,
        "good tools" => &mut s.good_tools,
        "coveted" => &mut s.coveted,
        _ => return None,
    })
}

const TICKS: [(&str, &str); 4] = [
    ("mayor's office", "one person gets two actions a day; it needs an office"),
    ("trade office", "re-roll up to 3 CD of a trade; it needs an office"),
    ("good tools", "one person tends 12 crops"),
    ("coveted", "always roll for an attack"),
];

// -------------------------------------------------------------- what's shown

#[derive(Serialize)]
struct Work {
    key: &'static str,
    name: &'static str,
    what: &'static str,
    people: i32,
    who: Vec<String>,
}

#[derive(Serialize)]
struct Site {
    object: String,
    name: String,
    people: i32,
    who: Vec<String>,
    text: String,
}

#[derive(Serialize)]
struct Hand {
    id: String,
    name: String,
    /// "guard", "build: guard post", or nothing.
    does: Option<String>,
}

#[derive(Serialize)]
struct Standing {
    /// Its place in the list.
    at: usize,
    object: String,
    name: String,
    group: &'static str,
    effect: String,
    on: bool,
    /// Not enough power.
    dark: bool,
    /// A store, and whether it has an office of its own.
    office: Option<bool>,
}

#[derive(Serialize)]
struct Thing {
    key: String,
    name: String,
    quantity: u32,
}

#[derive(Serialize)]
struct Buildable {
    key: &'static str,
    name: &'static str,
    group: &'static str,
    /// What kind of store: `SPECIALTIES`.
    store: bool,
}

#[derive(Serialize)]
pub struct Shown {
    rev: String,
    id: String,
    party_id: String,
    party: String,
    name: String,
    visible: bool,
    about: String,
    notes: String,
    day: i32,
    trader: bool,
    attack_in: Option<i32>,
    /// (name, value, whether it's too little)
    today: Vec<(&'static str, String, bool)>,
    hands: i32,
    busy: i32,
    work: Vec<Work>,
    sites: Vec<Site>,
    characters: Vec<Hand>,
    tasks: Vec<Told>,
    built: Vec<Standing>,
    rooms: (i32, i32),
    trips: Vec<i32>,
    /// Bought and kept: Food, Water.
    kept: (i32, i32),
    /// To sell: all there is, and what they need of it.
    food: i32,
    water: i32,
    need: i32,
    income: i32,
    caravan: bool,
    stock: Vec<Thing>,
    weight: i64,
    storage: i32,
    /// Something to use up: Food, Water, fertilizer.
    use_up: [bool; 3],
    residents: Vec<Resident>,
    leader: String,
    numbers: Vec<(&'static str, i32, i32, i32)>,
    ticks: Vec<(&'static str, &'static str, bool)>,
    reputation: i32,
    ranks: Vec<&'static str>,
    /// How hard it is to cash out; `None` when they won't.
    cashing: Option<i32>,
    log: Vec<(i32, Vec<String>)>,
    contractor: bool,
    buildable: Vec<Buildable>,
    specialties: Vec<(&'static str, &'static str)>,
}

fn specialty(key: &str) -> &'static str {
    StoreKind::from_key(key).map_or("general goods", StoreKind::name)
}

impl Stage<'_> {
    async fn shown(&self) -> Answer<Shown> {
        let s = &self.town.s;
        let (state, stock) = (&s.state, &self.town.stock.stock);
        let t = state.today(self.organizer);
        let names = |ids: &[String]| ids.iter().map(|id| self.name_of(id)).collect::<Vec<_>>();
        let bought = |n: i32| if n > 0 { format!(" ({n} bought)") } else { String::new() };
        let guests = if state.guests > 0 { format!(" + {}", plural(state.guests, "guest")) } else { String::new() };
        let work = ACTIONS.iter().filter(|a| !matches!(a.key, "build" | "caravan")).filter_map(|a| {
            let (people, who) = state.job(a.key).map(|j| (j.people, names(&j.who))).unwrap_or_default();
            (state.offers(a.key) || people > 0 || !who.is_empty()).then_some(Work { key: a.key, name: a.name, what: a.what, people, who })
        });
        let sites = state.projects.iter().map(|p| {
            let hands = p.people + p.who.len() as i32;
            let to_go = if hands > 0 { format!(", {} to go", plural((p.days - p.done + hands - 1) / hands, "day")) } else { String::new() };
            let many = if p.count > 1 { format!(" x{}", p.count) } else { String::new() };
            Site {
                object: p.object.clone(),
                name: format!("{}{many}", object(&p.object).map_or("", |o| o.name)),
                people: p.people,
                who: names(&p.who),
                text: format!("{} of {}{to_go}", p.done, plural(p.days, "day")),
            }
        });
        let mut built: Vec<Standing> = Vec::new();
        for g in Group::ALL {
            for (at, b) in state.built.iter().enumerate() {
                let Some(o) = object(&b.object).filter(|o| o.group == g) else { continue };
                let label = match b.label.as_str() {
                    "" => String::new(),
                    l if g == Group::Store => format!(" ({})", specialty(l)),
                    l => format!(" ({l})"),
                };
                let many = if b.count > 1 { format!(" x{}", b.count) } else { String::new() };
                built.push(Standing {
                    at,
                    object: b.object.clone(),
                    name: format!("{}{label}{many}", o.name),
                    group: g.name(),
                    effect: settle::effect(o),
                    on: !b.off,
                    dark: t.dark.contains(&at),
                    office: (g == Group::Store).then_some(b.office),
                });
            }
        }
        let mut things: Vec<_> = stock.iter().filter(|x| x.quantity > 0).collect();
        things.sort_by_key(|x| (x.kind != "materials", self.book.goods.stock_name(x).to_lowercase()));
        let two = |drink| settle::edible(stock, &self.book.goods, &Default::default(), drink).iter().map(|x| x.1).sum::<u32>() >= 2;
        let mut numbers = state.clone();
        let mut ticks = state.clone();
        let mut now = Shown {
            rev: String::new(),
            id: s.id.clone(),
            party: party_name(&self.db, &s.party_id).await?,
            party_id: s.party_id.clone(),
            name: s.name.clone(),
            visible: s.visible,
            about: state.about.clone(),
            notes: state.notes.clone(),
            day: state.day,
            trader: state.trader_today(),
            attack_in: state.attack_in,
            today: vec![
                ("people", format!("{} of {}{guests}", state.people, t.max_people), state.people > t.max_people),
                ("food", format!("{}{}", t.food, bought(t.food_bought)), t.food < t.people),
                ("water", format!("{}{}", t.water, bought(t.water_bought)), t.water < t.people),
                ("defense", t.defense.to_string(), t.defense < t.people),
                ("beds", t.beds.to_string(), t.beds < t.people),
                ("power", format!("{} of {}", t.power_used, t.power), !t.dark.is_empty()),
                ("happiness", state.happiness.to_string(), state.happiness < state.people),
                ("income", state.income.to_string(), false),
            ],
            hands: t.hands,
            busy: t.busy,
            work: work.collect(),
            sites: sites.collect(),
            characters: self.people.iter().map(|p| Hand { id: p.r.id.clone(), name: p.r.name.clone(), does: settle::doing(state, &p.r.id) }).collect(),
            tasks: if state.reputation >= 3 { TASKS.iter().map(|(name, at, what)| Told { name: format!("{name} ({at})"), text: (*what).into(), of: None }).collect() } else { Vec::new() },
            built,
            rooms: (t.rooms_used, t.rooms),
            trips: state.trips.iter().map(|t| t.days).collect(),
            kept: (state.food_store, state.water_store),
            food: t.food.max(0),
            water: t.water.max(0),
            need: t.people,
            income: state.income,
            caravan: state.offers("caravan"),
            stock: things.into_iter().map(|x| Thing { key: x.key(), name: self.book.goods.stock_name(x), quantity: x.quantity }).collect(),
            weight: settle::stock_weight(stock, &self.book.details),
            storage: t.storage,
            use_up: [two(false), two(true), settle::fertilizer(stock) > 0],
            residents: state.residents.clone(),
            leader: state.leader.clone(),
            numbers: NUMBERS.iter().filter_map(|n| number(&mut numbers, n).map(|(now, low, high)| (*n, *now, low, high))).collect(),
            ticks: TICKS.iter().filter_map(|(n, what)| tick(&mut ticks, n).map(|on| (*n, *what, *on))).collect(),
            reputation: state.reputation.clamp(0, 5),
            ranks: REPUTATION.to_vec(),
            cashing: (state.reputation > 0 && state.income > 0).then_some(6 - state.reputation),
            log: state.log.iter().map(|l| (l.day, l.lines.clone())).collect(),
            contractor: self.contractor,
            buildable: Group::ALL.iter().flat_map(|g| OBJECTS.iter().filter(move |o| o.group == *g)).map(|o| Buildable { key: o.key, name: o.name, group: o.group.name(), store: o.key.starts_with("trading") }).collect(),
            specialties: SPECIALTIES.map(|k| (k, specialty(k))).to_vec(),
        };
        now.rev = secrets::hash(&serde_json::to_string(&now).map_err(crate::broken)?)[..22].to_string();
        Ok(now)
    }
}

pub async fn read(State(app): State<Shared>, _: Gm, Path(id): Path<String>, Query(known): Query<Known>) -> Answer<Json<Option<Shown>>> {
    let now = Stage::set(&app, &id).await?.shown().await?;
    Ok(Json((now.rev != known.rev).then_some(now)))
}

#[derive(Deserialize)]
pub struct Planned {
    object: String,
    count: i32,
    #[serde(default)]
    half: bool,
}

#[derive(Serialize)]
pub struct Needs {
    needs: String,
    short: bool,
    effect: String,
    /// What nobody in the party can do.
    lacks: Vec<String>,
}

/// What something to build takes.
pub async fn plan(State(app): State<Shared>, _: Gm, Path(id): Path<String>, Query(p): Query<Planned>) -> Answer<Json<Needs>> {
    let stage = Stage::set(&app, &id).await?;
    let object = object(&p.object).ok_or_else(|| bad("there's no such thing to build"))?;
    let plan = Plan { object, label: "", count: p.count.clamp(1, 50), half: p.half && stage.contractor };
    let (needs, short) = plan.needs(&stage.town.stock.stock);
    let people: Vec<(Vec<(i64, i32)>, _)> = stage.people.iter().filter_map(|p| Some((p.r.perks.iter().map(|(p, r)| (*p, *r as i32)).collect(), p.r.skill_ranks.as_ref()?))).collect();
    let refs: Vec<_> = people.iter().map(|(p, s)| (p.as_slice(), *s)).collect();
    let lacks = missing(object, &refs, |id| stage.book.perks.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default());
    Ok(Json(Needs { needs, short, effect: settle::effect(object), lacks }))
}

/// What a character could put in the stockpile.
pub async fn bag(State(app): State<Shared>, _: Gm, Path((id, character)): Path<(String, String)>) -> Answer<Json<Value>> {
    let stage = Stage::set(&app, &id).await?;
    let p = stage.people.iter().find(|p| p.r.id == character).ok_or_else(not_found)?;
    let goods = &stage.book.goods;
    let mut list: Vec<Thing> = sellables(&p.r, goods).iter().map(|s| Thing { key: s.key(), name: goods.stock_name(s), quantity: s.quantity }).collect();
    list.sort_by_key(|t| t.name.to_lowercase());
    Ok(Json(json!(list)))
}

// --------------------------------------------------------------- what's done

/// One thing done with a settlement. Amounts are said by how much they change;
/// `object` is what should be at that place in a list.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Act {
    Name { name: String },
    Visible { on: bool },
    /// `was`: what they looked like when the writing began.
    About { was: String, text: String },
    Notes { was: String, text: String },
    /// `day`: the one that was seen, so that two devices don't end two.
    EndDay { day: i32 },
    /// Settlers on an action, or on something under construction.
    Settlers { action: String, by: i32 },
    Builders { at: usize, object: String, by: i32 },
    /// A character's action today.
    Does { who: String, action: Option<String>, project: Option<usize> },
    Build { object: String, label: String, count: i32, half: bool },
    GiveUp { at: usize, object: String },
    TakeDown { at: usize, object: String },
    Working { at: usize, object: String, on: bool },
    Office { at: usize, object: String, on: bool },
    Trade { food: i32, water: i32, for_food: i32, for_water: i32, away: Option<i32> },
    Eat,
    Drink,
    Fertilize,
    /// `NUMBERS`
    Number { what: String, by: i32 },
    /// `TICKS`
    Tick { what: String, on: bool },
    /// `who`: a character, with their CHA.
    Leader { name: String, who: Option<String> },
    /// 0 common, 1 uncommon, 2 rare
    Materials { slot: i64, by: u32 },
    /// Between the stockpile and a character.
    Take { who: String, key: String, n: u32 },
    Put { who: String, key: String, n: u32 },
    Reputation { to: i32 },
    /// At a milestone: rolls, and says what it would be.
    Standing { good: u32, bad: u32 },
    AskCash { who: String, dice: u32 },
    Cash { who: String, income: i32 },
    Resident { at: Option<usize>, was: String, name: String, about: String },
    Leaves { at: usize, name: String },
    /// Sets up the fight when they're attacked.
    Attack,
}

/// Dice, and what they come to.
#[derive(Serialize)]
pub struct Roll {
    pub dice: Vec<u32>,
    pub text: String,
    pub passed: bool,
    /// The rank it would be now, when that's another.
    pub to: Option<i32>,
}

#[derive(Default, Serialize)]
pub struct Did {
    pub notes: Vec<String>,
    pub refused: Option<String>,
    pub roll: Option<Roll>,
    /// The fight that was set up.
    pub fight: Option<String>,
}

pub fn no(why: impl Into<String>) -> Answer<Did> {
    Ok(Did { refused: Some(why.into()), ..Default::default() })
}

/// Text that's written over, unless somebody else did meanwhile: why not.
pub fn write(now: &mut String, was: &str, text: &str) -> Option<String> {
    if now != was && now != text {
        return Some("it was changed somewhere else in the meantime".into());
    }
    if text.chars().count() > NOTES {
        return Some("that's too long".into());
    }
    *now = text.into();
    None
}

impl Stage<'_> {
    async fn act(&mut self, user: &User, act: &Act) -> Answer<Did> {
        let mut did = Did::default();
        let gone = || no("that isn't there any more");
        let book = self.book.clone();
        let goods = &book.goods;
        let party = self.town.s.party_id.clone();
        let (s, stock) = (&mut self.town.s, &mut self.town.stock.stock);
        let state = &mut s.state;
        match act {
            Act::Name { name } => s.name = named(name, s.name.clone())?,
            Act::Visible { on } => s.visible = *on,
            Act::About { was, text } => did.refused = write(&mut state.about, was, text),
            Act::Notes { was, text } => did.refused = write(&mut state.notes, was, text),
            Act::EndDay { day } => {
                // (another device was first)
                if state.day == *day {
                    settle::end_day(state, stock, self.organizer, &self.book.tables, goods, &mut self.rng);
                }
            }
            Act::Settlers { action, by } => {
                if !ACTIONS.iter().any(|a| a.key == action) {
                    return gone();
                }
                let j = state.job_mut(action);
                j.people = (j.people + (*by).clamp(-99, 99)).clamp(0, 99);
            }
            Act::Builders { at, object, by } => {
                let Some(p) = state.projects.get_mut(*at).filter(|p| p.object == *object) else { return gone() };
                p.people = (p.people + (*by).clamp(-99, 99)).clamp(0, 99);
            }
            Act::Does { who, action, project } => {
                let known = action.as_deref().is_none_or(|a| !matches!(a, "build" | "caravan") && ACTIONS.iter().any(|x| x.key == a) && state.offers(a));
                if !known || project.is_some_and(|p| p >= state.projects.len()) || !self.people.iter().any(|p| p.r.id == *who) {
                    return no("they can't do that here now");
                }
                settle::does(state, who, action.as_deref(), *project);
            }
            Act::Build { object: key, label, count, half } => {
                let Some(object) = object(key) else { return no("there's no such thing to build") };
                if state.projects.len() >= MOST || state.built.len() >= MOST {
                    return no("that's too much for one place");
                }
                let mut label = named(label, String::new())?;
                if key.starts_with("trading") && !SPECIALTIES.contains(&label.as_str()) {
                    label = "general".into();
                }
                let plan = Plan { object, label: &label, count: (*count).clamp(1, 50), half: *half && self.contractor };
                did.notes.extend(plan.begin(state, stock, goods));
            }
            Act::GiveUp { at, object } => {
                if state.projects.get(*at).is_none_or(|p| p.object != *object) {
                    return gone();
                }
                state.projects.remove(*at);
            }
            Act::TakeDown { at, object } | Act::Working { at, object, .. } | Act::Office { at, object, .. } => {
                let Some(b) = state.built.get_mut(*at).filter(|b| b.object == *object) else { return gone() };
                match act {
                    Act::Working { on, .. } => b.off = !on,
                    Act::Office { on, .. } => b.office = *on,
                    _ => state.remove_built(*at),
                }
            }
            Act::Trade { food, water, for_food, for_water, away } => {
                let t = state.today(self.organizer);
                let sound = [*food, *water, *for_food, *for_water].iter().all(|n| (0..=9999).contains(n));
                if !sound || *food > t.food || *water > t.water || for_food + for_water > state.income {
                    return no("they don't have that much");
                }
                if away.is_some() && !state.offers("caravan") {
                    return no("that takes a caravan post");
                }
                if away.is_none() && food + water + for_food + for_water == 0 {
                    return no("there's nothing to trade");
                }
                let deal = Trading { food: *food, water: *water, for_food: *for_food, for_water: *for_water, away: away.map(|d| d.clamp(1, 60)) };
                did.notes.push(deal.make(state, &mut self.rng));
            }
            Act::Eat | Act::Drink => {
                let irradiated = self.db.irradiated().await?;
                match settle::use_up(state, stock, goods, &irradiated, matches!(act, Act::Drink)) {
                    None => return no("there isn't enough in the stockpile"),
                    Some(true) => did.notes.push("the water was irradiated: happiness -1".into()),
                    Some(false) => {}
                }
            }
            Act::Fertilize => {
                if !settle::fertilize(state, stock) {
                    return no("there's no fertilizer in the stockpile");
                }
            }
            Act::Number { what, by } => {
                let Some((n, low, high)) = number(state, what) else { return gone() };
                *n = n.saturating_add((*by).clamp(-9999, 9999)).clamp(low, high);
            }
            Act::Tick { what, on } => {
                let Some(t) = tick(state, what) else { return gone() };
                *t = *on;
            }
            Act::Leader { name, who } => match who {
                Some(who) => {
                    let Some(p) = self.people.iter().find(|p| p.r.id == *who) else { return no("they aren't in the party any more") };
                    (state.leader, state.leader_cha) = (p.r.name.clone(), charisma(p) as i32);
                }
                None => state.leader = named(name, String::new())?,
            },
            Act::Materials { slot, by } => {
                if !(0..=2).contains(slot) {
                    return gone();
                }
                add_stock(stock, settle::materials(*slot, (*by).min(1000)));
            }
            Act::Take { who, key, n } | Act::Put { who, key, n } => {
                let p = self.people.iter().find(|p| p.r.id == *who);
                let Some(p) = p else { return no("they aren't in the party any more") };
                let id = p.r.id.clone();
                let mut deal = Deal { store_id: s.id.clone(), character_id: id.clone(), ..Default::default() };
                if matches!(act, Act::Take { .. }) { &mut deal.buy } else { &mut deal.sell }.push((key.clone(), (*n).max(1)));
                match shops::make(self.app, &self.db, goods, &deal, &user.signature(), true).await {
                    Ok(()) => {}
                    Err(e) => return no(e.1),
                }
                self.town = self.db.town(&deal.store_id).await?;
                self.again(&id).await?;
            }
            Act::Reputation { to } => state.reputation = (*to).clamp(0, 5),
            Act::Standing { good, bad } => {
                let (good, bad) = ((*good).min(9), (*bad).min(9));
                let rank = state.reputation.clamp(0, 5);
                let cha = self.people.iter().map(charisma).max().unwrap_or(5);
                let dice = d20s(&mut self.rng, 2 + good);
                let successes = Settlement::reputation_successes(&dice, (cha + i64::from(rank)) as u32, rank as u32);
                let by = Settlement::reputation_change(successes, good, bad);
                let to = (rank + by).clamp(0, 5);
                let text = format!("{successes} success{} against difficulty {}: {}", if successes == 1 { "" } else { "es" }, 1 + bad, if to == rank { "no change".into() } else { rank_name(to) });
                did.roll = Some(Roll { dice, text, passed: by > 0, to: (to != rank).then_some(to) });
            }
            Act::AskCash { who, dice } => {
                let Some(p) = self.people.iter().find(|p| p.r.id == *who) else { return no("they aren't in the party any more") };
                if state.reputation <= 0 || state.income <= 0 {
                    return no("there's nothing to cash out");
                }
                let (barter, tagged) = skill(p, Skill::Barter);
                let test = settle::cash_test(state, charisma(p), barter, tagged);
                let dice = d20s(&mut self.rng, (*dice).clamp(1, 5));
                let r = test.result(&dice);
                let passed = r.successes >= test.difficulty;
                let more = if passed { ". 1 Income, and 1 more for each AP they spend" } else { ". They'd rather keep it" };
                did.roll = Some(Roll { text: format!("TN {}: {} (difficulty {}){more}", test.target, test.verdict(&dice), test.difficulty), dice, passed, to: None });
            }
            Act::Cash { who, income } => {
                if !self.people.iter().any(|p| p.r.id == *who) {
                    return no("they aren't in the party any more");
                }
                let n = (*income).clamp(0, state.income);
                if n == 0 {
                    return no("there's nothing to cash out");
                }
                let caps = settle::cash(state, n, &mut self.rng);
                let r = self.db.load_character(who).await?;
                let (played, problem) = change(self.app, &self.db, &self.book, user, &r, &[Change::Caps { by: caps }]).await?;
                if let Some(why) = problem.or_else(|| played.into_iter().find_map(|p| p.refused)) {
                    return no(why);
                }
                self.town.s.state.income -= n;
                did.notes.push(format!("{n} Income comes to {caps} caps for {}", r.name));
            }
            Act::Resident { at, was, name, about } => {
                let new = Resident { name: named(name, String::new())?, about: about.chars().take(LABEL * 5).collect() };
                match at {
                    Some(at) => {
                        let Some(r) = state.residents.get_mut(*at).filter(|r| r.name == *was) else { return gone() };
                        *r = new;
                    }
                    None if state.residents.len() < MOST => state.residents.push(new),
                    None => return no("that's too many"),
                }
            }
            Act::Leaves { at, name } => {
                if state.residents.get(*at).is_none_or(|r| r.name != *name) {
                    return gone();
                }
                state.residents.remove(*at);
            }
            Act::Attack => {
                let (name, notes, turrets) = settle::attack(&s.name, state, self.organizer);
                let codex = npcs(self.app).await?;
                let of = |(npc, called, n): (&str, &str, i64)| codex.iter().find(|x| x.draft.name == npc).map(|x| (x.kind, x.id.clone(), called.to_string(), n));
                let npcs = turrets.into_iter().filter_map(of).collect();
                did.fight = Some(set_up(self.app, user, SetUp { party: &party, into: None, name, notes, with_party: true, npcs }).await?);
            }
        }
        Ok(did)
    }

    async fn again(&mut self, character: &str) -> Answer<()> {
        let now = Person::of(&self.book, self.db.load_character(character).await?);
        if let (Some(slot), Some(now)) = (self.people.iter_mut().find(|p| p.r.id == character), now) {
            *slot = now;
        }
        Ok(())
    }

    async fn save(&mut self) -> Answer<()> {
        if self.db.town(&self.town.s.id).await? != self.town {
            self.db.save_town(&self.town).await?;
            self.town = self.db.town(&self.town.s.id).await?;
        }
        Ok(())
    }
}

#[derive(Deserialize)]
pub struct Play {
    changes: Vec<Act>,
    /// As on a sheet: sent again, it's the same one.
    #[serde(default)]
    once: String,
}

#[derive(Serialize)]
pub struct Answered<T> {
    #[serde(flatten)]
    pub shown: T,
    pub played: Value,
    pub problem: Option<String>,
}

pub fn sound(changes: usize, once: &str) -> Answer<()> {
    if changes > AT_ONCE {
        return Err(bad("that's too much at once"));
    }
    if once.len() > 64 {
        return Err(bad("that isn't a name for a change"));
    }
    Ok(())
}

pub async fn play(State(app): State<Shared>, Gm(user): Gm, Path(id): Path<String>, Json(p): Json<Play>) -> Answer<Json<Answered<Shown>>> {
    sound(p.changes.len(), &p.once)?;
    let _writing = app.writing.lock().await;
    let mut stage = Stage::set(&app, &id).await?;
    let once = format!("{} place {id} {}", user.id, p.once);
    if !p.once.is_empty() {
        if let Some((_, played, problem)) = remembered(&app, &once).await {
            return Ok(Json(Answered { shown: stage.shown().await?, played, problem }));
        }
    }
    let (mut played, mut problem) = (Vec::new(), None);
    for a in &p.changes {
        let done = match stage.act(&user, a).await {
            // (each by itself: a trade with a character is saved right away)
            Ok(did) => stage.save().await.map(|()| did),
            Err(e) => Err(e),
        };
        match done {
            Ok(did) => played.push(did),
            Err(e) => {
                problem = Some(e.1);
                stage = Stage::set(&app, &id).await?;
                break;
            }
        }
    }
    let played = serde_json::to_value(played).map_err(crate::broken)?;
    if !p.once.is_empty() {
        remember(&app, (once, played.clone(), problem.clone())).await;
    }
    Ok(Json(Answered { shown: stage.shown().await?, played, problem }))
}
