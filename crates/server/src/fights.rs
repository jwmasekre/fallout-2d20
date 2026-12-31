//! A party's fights, run by the GM from a browser (8.11.0). The rules are the
//! desktop app's (`fallout_db::fight`), and the fight itself is a document both
//! sides change (`fallout_db::Fight`). Characters and companions keep their own
//! HP, Luck and injuries, so those are changed as on their sheets.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::Json;
use fallout_core::combat::{dying_test, injury_effect, special_injury, HitTable, RangeBand};
use fallout_core::dice_pool::{combat_dice, d20s, Test};
use fallout_core::encounter_tables::{difficulty_text, party_level};
use fallout_core::{combat_face_label, derive, effective_facts, ApparelPiece, Attribute, CharacterFacts, CharacterRecord, Rng, SkillPlan};
use fallout_db::fight::{self, Arm, Blow, DAMAGE_TYPES, GROUP};
use fallout_db::play::{Change, Rulebook, Told};
use fallout_db::rows::INJURY_SLOT_NAMES;
use fallout_db::{company, fight_from_text, fight_text, ties, turn_order, CodexNpc, Combatant, Db, Encounter, Fight, NpcKind, NpcRole, PartyNpc, RangeMode, Source, Zone, NIL_ID};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::party::members;
use crate::session::{Gm, User};
use crate::sheet::{change, remember, remembered, rulebook, Known, AT_ONCE};
use crate::{bad, not_found, secrets, Answer, App, Shared};

/// More than anyone runs at a table.
const MOST_IN: usize = 100;
const MOST_ZONES: usize = 20;
const NAME: usize = 100;
const NOTES: usize = 20_000;

// ------------------------------------------------------------ where they are

/// A fight as it's kept; empty when it was deleted here.
pub async fn stored(app: &App, id: &str) -> Answer<Option<String>> {
    Ok(sqlx::query_scalar("SELECT fight FROM fights WHERE id = ?1").bind(id).fetch_optional(&app.accounts).await?)
}

pub async fn store(app: &App, f: &Fight) -> Answer<()> {
    sqlx::query("INSERT INTO fights (id, party_id, fight) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET party_id = ?2, fight = ?3")
        .bind(&f.enc.id)
        .bind(&f.enc.party_id)
        .bind(fight_text(f))
        .execute(&app.accounts)
        .await?;
    Ok(())
}

async fn load(app: &App, id: &str) -> Answer<Fight> {
    let text = stored(app, id).await?.filter(|t| !t.is_empty()).ok_or_else(not_found)?;
    let mut f = fight_from_text(&text)?;
    // (the condition of the party's own is the vehicle's)
    let db = app.game().await?;
    for c in &mut f.combatants {
        db.refresh_owned(c).await?;
    }
    Ok(f)
}

pub async fn party_name(db: &Db, id: &str) -> Answer<String> {
    db.load_parties().await?.into_iter().find(|p| p.id == id && id != NIL_ID).map(|p| p.name).ok_or_else(not_found)
}

fn state(e: &Encounter) -> String {
    if e.ended {
        "ended".into()
    } else if !e.started() {
        "not started".into()
    } else if e.round == 0 {
        "the first turn, of whoever started it".into()
    } else {
        format!("round {}", e.round)
    }
}

#[derive(Serialize)]
pub struct Line {
    id: String,
    name: String,
    state: String,
    ended: bool,
    created: String,
}

pub async fn list(State(app): State<Shared>, _: Gm, Path(party): Path<String>) -> Answer<Json<Vec<Line>>> {
    party_name(&app.game().await?, &party).await?;
    let texts: Vec<String> = sqlx::query_scalar("SELECT fight FROM fights WHERE party_id = ?1 AND fight <> ''").bind(&party).fetch_all(&app.accounts).await?;
    let mut out = Vec::new();
    for t in texts {
        let e = fight_from_text(&t)?.enc;
        out.push(Line { state: state(&e), id: e.id, name: e.name, ended: e.ended, created: e.created });
    }
    // the ones going on first, then the newest
    out.sort_by(|a, b| a.ended.cmp(&b.ended).then(b.created.cmp(&a.created)).then(b.id.cmp(&a.id)));
    Ok(Json(out))
}

pub fn named(text: &str, else_: String) -> Answer<String> {
    let name = text.trim();
    if name.chars().count() > NAME {
        return Err(bad("that name is too long"));
    }
    Ok(if name.is_empty() { else_ } else { name.to_string() })
}

#[derive(Deserialize)]
pub struct New {
    name: String,
}

/// A new one that nobody's in yet.
async fn empty(app: &App, party: String, name: String, notes: String) -> Answer<Fight> {
    let created: String = sqlx::query_scalar("SELECT datetime('now')").fetch_one(&app.accounts).await?;
    let enc = Encounter {
        id: fallout_db::new_id(),
        party_id: party,
        name,
        round: 0,
        current: None,
        initiator: None,
        range_mode: RangeMode::Zones,
        ended: false,
        notes,
        created,
        variable_initiative: false,
        advantage: None,
        haul: Value::Null,
    };
    Ok(Fight { enc, combatants: Vec::new(), zones: Vec::new(), ranges: Default::default() })
}

/// A fight to set up from another page.
pub struct SetUp<'a> {
    pub party: &'a str,
    /// One that's there already.
    pub into: Option<&'a str>,
    pub name: String,
    pub notes: String,
    pub with_party: bool,
    /// (kind, id in the codex, what it's called, how many)
    pub npcs: Vec<(NpcKind, String, String, i64)>,
}

/// Those of a party that haven't ended: (id, name).
pub async fn going(app: &App, party: &str) -> Answer<Vec<(String, String)>> {
    let texts: Vec<String> = sqlx::query_scalar("SELECT fight FROM fights WHERE party_id = ?1 AND fight <> '' ORDER BY id").bind(party).fetch_all(&app.accounts).await?;
    let mut out = Vec::new();
    for t in texts {
        let e = fight_from_text(&t)?.enc;
        if !e.ended {
            out.push((e.id, e.name));
        }
    }
    Ok(out)
}

/// The caller holds `writing`. All of it, or nothing.
pub async fn set_up(app: &App, user: &User, new: SetUp<'_>) -> Answer<String> {
    let mut f = match new.into {
        Some(id) => load(app, id).await?,
        None => empty(app, new.party.into(), new.name.chars().take(NAME).collect(), String::new()).await?,
    };
    if f.enc.party_id != new.party || f.enc.ended {
        return Err(bad("that fight is over"));
    }
    let coming: i64 = new.npcs.iter().map(|n| n.3).sum();
    if f.combatants.len() as i64 + coming > MOST_IN as i64 {
        return Err(bad("that's too many for one fight"));
    }
    if !f.enc.notes.trim().is_empty() {
        f.enc.notes.push('\n');
    }
    f.enc.notes = (f.enc.notes + &new.notes).chars().take(NOTES).collect();
    let mut stage = Stage::of(app, f).await?;
    if new.with_party {
        let who = stage.people.iter().map(|p| p.r.id.clone()).collect();
        stage.act(user, &Act::AddCharacters { who, followers: true }).await?;
    }
    let codex = npcs(app).await?;
    for (kind, id, called, n) in &new.npcs {
        let Some(npc) = codex.iter().find(|x| x.kind == *kind && x.id == *id) else { continue };
        for name in fight::names_for(&stage.fight.combatants, called, *n) {
            let draft = fallout_db::NpcDraft { name: name.clone(), ..npc.draft.clone() };
            stage.join(Combatant::for_npc(&stage.fight.enc.id.clone(), draft, &name));
        }
    }
    stage.newcomers();
    stage.keep().await?;
    Ok(stage.fight.enc.id)
}

pub async fn create(State(app): State<Shared>, _: Gm, Path(party): Path<String>, Json(n): Json<New>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    party_name(&app.game().await?, &party).await?;
    let there: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM fights WHERE party_id = ?1 AND fight <> ''").bind(&party).fetch_one(&app.accounts).await?;
    let f = empty(&app, party, named(&n.name, format!("encounter {}", there + 1))?, String::new()).await?;
    store(&app, &f).await?;
    let id = f.enc.id;
    Ok(Json(json!({ "id": id })))
}

pub async fn remove(State(app): State<Shared>, _: Gm, Path(id): Path<String>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    load(&app, &id).await?;
    sqlx::query("UPDATE fights SET fight = '' WHERE id = ?1").bind(&id).execute(&app.accounts).await?;
    Ok(Json(json!({})))
}

pub async fn npcs(app: &App) -> Answer<Vec<CodexNpc>> {
    let text: Option<String> = sqlx::query_scalar("SELECT npcs FROM codex").fetch_optional(&app.accounts).await?;
    text.map_or(Ok(Vec::new()), |t| serde_json::from_str(&t).map_err(crate::broken))
}

#[derive(Serialize)]
pub struct CodexLine {
    kind: NpcKind,
    id: String,
    name: String,
    /// "level 3 Normal Creature, 24 XP, Core Rulebook"
    text: String,
    /// To look for, besides the name.
    words: String,
}

pub async fn codex(State(app): State<Shared>, _: Gm) -> Answer<Json<Vec<CodexLine>>> {
    let line = |n: CodexNpc| CodexLine {
        text: format!("level {} {}, {} XP, {}", n.draft.level, n.draft.rank_label(), n.draft.xp.unwrap_or(0), n.book),
        words: n.draft.keywords.iter().chain(&n.draft.family).cloned().collect::<Vec<_>>().join(" "),
        kind: n.kind,
        id: n.id,
        name: n.draft.name,
    };
    Ok(Json(npcs(&app).await?.into_iter().map(line).collect()))
}

// ------------------------------------------------------------ who's fighting

/// A character of the party, as the rules see them.
pub struct Person {
    pub r: CharacterRecord,
    pub facts: CharacterFacts,
    plan: SkillPlan,
    worn: Vec<ApparelPiece>,
}

impl Person {
    pub fn of(book: &Rulebook, r: CharacterRecord) -> Option<Person> {
        let facts = book.rules().facts(&r).ok().filter(|_| r.accepted)?;
        Some(Person { plan: r.plan()?, worn: book.details.worn_set(&r.apparel), facts, r })
    }
}

/// How somebody is right now.
#[derive(Default)]
struct Live {
    health: i64,
    max_health: i64,
    luck: i64,
    max_luck: Option<i64>,
    rads: Option<i64>,
    injuries: Vec<String>,
    /// Not in the party any more.
    missing: bool,
}

struct Stage<'a> {
    app: &'a App,
    db: Db,
    book: Arc<Rulebook>,
    fight: Fight,
    people: Vec<Person>,
    npcs: Vec<PartyNpc>,
    rng: Rng,
}

impl<'a> Stage<'a> {
    async fn set(app: &'a App, id: &str) -> Answer<Stage<'a>> {
        Stage::of(app, load(app, id).await?).await
    }

    async fn of(app: &'a App, fight: Fight) -> Answer<Stage<'a>> {
        let db = app.game().await?;
        let book = rulebook(app, &db).await?;
        let people = members(&db, &fight.enc.party_id).await?.into_iter().filter_map(|r| Person::of(&book, r)).collect();
        let npcs = db.party_npcs(&fight.enc.party_id).await?;
        Ok(Stage { app, db, book, fight, people, npcs, rng: Rng::new(rand::thread_rng().next_u64()) })
    }

    /// Saves the fight, and what became of the party's vehicles in it.
    async fn keep(&self) -> Answer<()> {
        for c in &self.fight.combatants {
            self.db.store_owned(c).await?;
        }
        store(self.app, &self.fight).await
    }

    fn one(&self, id: &str) -> Option<&Combatant> {
        self.fight.combatants.iter().find(|c| c.id == id)
    }

    fn person(&self, c: &Combatant) -> Option<&Person> {
        self.people.iter().find(|p| c.character() == Some(p.r.id.as_str()))
    }

    fn npc(&self, c: &Combatant) -> Option<&PartyNpc> {
        let Source::PartyNpc(id) = &c.source else { return None };
        self.npcs.iter().find(|n| n.id == *id)
    }

    /// The stat block of an NPC.
    fn draft<'s>(&'s self, c: &'s Combatant) -> Option<&'s fallout_db::NpcDraft> {
        self.npc(c).map(|n| &n.draft).or(c.draft.as_ref())
    }

    fn live(&self, c: &Combatant) -> Live {
        let gone = || Live { missing: true, ..Default::default() };
        match &c.source {
            Source::Character(_) => self.person(c).map_or_else(gone, |p| {
                let s = derive(&effective_facts(&p.facts));
                let hurt = INJURY_SLOT_NAMES.iter().zip(p.r.injuries).flat_map(|(name, n)| std::iter::repeat_n(name.to_string(), n.clamp(0, 99) as usize));
                Live {
                    health: p.r.current_health,
                    max_health: s.max_health.into(),
                    luck: p.r.luck_points,
                    max_luck: Some(s.max_luck_points.into()),
                    rads: Some(p.r.rad_points),
                    injuries: hurt.collect(),
                    missing: false,
                }
            }),
            Source::PartyNpc(_) => self.npc(c).map_or_else(gone, |n| Live {
                health: n.current_health,
                max_health: n.max_health(),
                luck: n.luck_points,
                injuries: n.injuries.clone(),
                ..Default::default()
            }),
            Source::Npc | Source::Vehicle => {
                Live { health: c.current_health, max_health: c.max_health, luck: c.luck_points, injuries: c.injuries.clone(), ..Default::default() }
            }
        }
    }

    /// Dead or defeated.
    fn out(&self, c: &Combatant) -> bool {
        c.dead || (!c.is_character() && self.live(c).health <= 0)
    }

    fn hits(&self, c: &Combatant) -> HitTable {
        let own = c.hit_table.as_deref().and_then(HitTable::named);
        let of = || self.person(c).map(|p| fight::character_hits(&p.facts)).or_else(|| self.draft(c).map(|d| d.hits()));
        own.or_else(of).unwrap_or(HitTable::Human)
    }

    /// Where it can be hit.
    fn places(&self, c: &Combatant) -> Vec<String> {
        match &c.driven {
            Some(d) => d.vehicle.places.iter().map(|p| p.name.clone()).collect(),
            None => self.hits(c).locations().into_iter().map(String::from).collect(),
        }
    }

    fn resistance(&self, c: &Combatant, dtype: &str, place: &str) -> (i64, bool) {
        if let Some(p) = self.person(c) {
            return fight::character_resistance(&p.facts, &p.worn, dtype, place);
        }
        let armor = self.npc(c).map(|n| n.armor_at(place)).unwrap_or_default();
        self.draft(c).map_or((0, false), |d| fight::npc_resistance(d, armor, dtype, place))
    }

    fn defense(&self, c: &Combatant) -> i64 {
        if let Some(d) = &c.driven {
            return d.defense();
        }
        let of = |p: &Person| i64::from(derive(&effective_facts(&p.facts)).defense);
        self.person(c).map(of).or_else(|| self.draft(c)?.defense).unwrap_or(1)
    }

    fn range(&self, a: &Combatant, b: &Combatant) -> Option<RangeBand> {
        let list = &self.fight.combatants;
        let a = fight::vehicle_of(list, &a.id).unwrap_or(a);
        let b = fight::vehicle_of(list, &b.id).unwrap_or(b);
        self.fight.ranges.between(self.fight.enc.range_mode, a, b)
    }

    fn arms(&self, c: &Combatant) -> Vec<Arm> {
        let person = self.person(c);
        let mut out = match person {
            Some(p) => fight::character_arms(&p.r, &p.facts, &p.plan, &self.book.details, &self.book.names),
            None => self.draft(c).map(fight::npc_arms).unwrap_or_default(),
        };
        out.extend(fight::mounted_arm(&self.fight.combatants, &c.id, |skill| match person {
            Some(p) => {
                let rank = i64::from(p.plan.effective(skill));
                let of = i64::from(effective_facts(&p.facts).special[skill.attribute()]);
                (Some(of + rank), if p.plan.is_tagged(skill) { rank } else { 1 })
            }
            None => {
                let (at, d) = ((skill.id() - 1) as usize, self.draft(c));
                let rank = d.filter(|n| !n.is_creature() && n.tags[at]).map_or(1, |n| n.skills[at]);
                (d.and_then(|d| fight::npc_target(d, skill.attribute(), skill)), rank)
            }
        }));
        out
    }

    /// Whoever acts on this one's turn: themselves, and who follows them.
    fn able(&self, id: &str) -> Vec<&Combatant> {
        let follows = |c: &&Combatant| c.follows.as_deref() == Some(id) && !c.is_vehicle() && !c.grouped && !self.out(c);
        self.one(id).into_iter().chain(self.fight.combatants.iter().filter(follows)).collect()
    }
}

// -------------------------------------------------------------- what's shown

#[derive(Serialize)]
struct Hurt {
    place: String,
    effect: &'static str,
}

#[derive(Serialize)]
struct One {
    id: String,
    name: String,
    /// character / party_npc / npc / vehicle
    kind: &'static str,
    /// Whose sheet it is.
    character: Option<String>,
    /// On the party's side.
    ours: bool,
    /// Acts on this one's turn.
    with: Option<String>,
    grouped: bool,
    /// Others like it, to group it with.
    alike: usize,
    now: bool,
    initiative: i64,
    /// The variable initiative roll, which counts instead.
    roll: Option<i64>,
    /// Shares its initiative: could go (earlier, later).
    tie: Option<(bool, bool)>,
    missing: bool,
    health: i64,
    max_health: i64,
    luck: i64,
    max_luck: Option<i64>,
    rads: Option<i64>,
    injuries: Vec<Hurt>,
    /// What the GM plays differently because of them.
    rules: Vec<&'static str>,
    /// Where it can be hit, and where injured.
    places: Vec<String>,
    slots: Vec<String>,
    dying: bool,
    dead: bool,
    out: bool,
    zone: Option<String>,
    /// "in Old Betsy"
    aboard: Option<String>,
    line: String,
    facts: Vec<Told>,
    remarks: Vec<String>,
    attacks: Vec<Told>,
    abilities: Vec<Told>,
}

#[derive(Serialize)]
struct At {
    id: String,
    difficulty: i64,
    why: String,
}

#[derive(Serialize)]
struct Weapon {
    name: String,
    text: String,
    note: Option<String>,
    target: Option<u32>,
    critical: u32,
    /// Extra shots there can be, and the dice each adds.
    most: i64,
    step: i64,
    dice: u32,
    /// "10mm: 12 left", and whether that's enough.
    ammo: Option<(String, bool)>,
    /// Nobody picked, then everyone else.
    difficulty: i64,
    at: Vec<At>,
}

#[derive(Serialize)]
struct Actor {
    id: String,
    name: String,
    weapons: Vec<Weapon>,
}

#[derive(Serialize)]
struct Turn {
    id: String,
    name: String,
    /// When they're dying: the test they make.
    dying: Option<String>,
    /// How many there are of a group, and how it attacks.
    group: Option<(usize, Vec<String>)>,
    actors: Vec<Actor>,
}

#[derive(Serialize)]
struct Free {
    id: String,
    name: String,
    role: &'static str,
}

#[derive(Serialize)]
pub struct Shown {
    /// Of all this, as on a sheet.
    rev: String,
    id: String,
    party_id: String,
    party: String,
    name: String,
    notes: String,
    round: i64,
    started: bool,
    ended: bool,
    state: String,
    variable: bool,
    advantage: Option<String>,
    /// Range by pairs, not zones.
    pairs: bool,
    zones: Vec<(String, String)>,
    /// Each two zones, and how far apart.
    apart: Vec<(String, String, i64)>,
    /// By pairs, those that are set: `BANDS`.
    ranges: Vec<(String, String, i64)>,
    bands: Vec<&'static str>,
    damage_types: Vec<&'static str>,
    /// How hard the NPCs in it are for this party.
    budget: Option<String>,
    who: Vec<One>,
    turn: Option<Turn>,
    /// Of the party, and not in it.
    characters: Vec<Free>,
    npcs: Vec<Free>,
}

fn told(name: &str, text: impl ToString) -> Told {
    Told { name: name.into(), text: text.to_string(), of: None }
}

impl Stage<'_> {
    fn shown_one(&self, c: &Combatant, groups: &[Vec<String>]) -> One {
        let list = &self.fight.combatants;
        let live = self.live(c);
        let current = self.fight.enc.current.as_deref();
        let with = c.follows.clone().filter(|f| *f != c.id && self.one(f).is_some());
        let tie = groups.iter().find_map(|g| g.iter().position(|x| *x == c.id).map(|at| (at > 0, at + 1 < g.len())));
        let mut rules: Vec<&'static str> = live.injuries.iter().filter_map(|i| special_injury(i)).collect();
        rules.dedup();
        let (mut line, mut facts, mut remarks, mut attacks, mut abilities) = Default::default();
        if let Some(p) = self.person(c) {
            let eff = effective_facts(&p.facts);
            let s = derive(&eff);
            line = Attribute::ALL.iter().map(|a| format!("{}:{}", &a.abbreviation()[..1], eff.special[*a])).collect::<Vec<_>>().join(" ");
            facts = vec![told("defense", s.defense), told("initiative", s.initiative)];
            attacks = self.arms(c).iter().map(|a| told(&a.attack.name, a.text())).collect();
        } else if let Some(d) = self.draft(c) {
            let block = self.npc(c).map_or_else(|| d.to_block(""), |n| n.dressed().to_block(""));
            line = block.level_line();
            (facts, remarks) = company::facts_of(&block);
            (attacks, abilities) = company::attacks_of(&block);
            if !d.is_creature() {
                facts.push(told("SPECIAL", d.special.map(|n| n.to_string()).join(" ")));
            } else {
                facts.extend([told("body", d.body), told("mind", d.mind)]);
            }
        } else if let Some(d) = &c.driven {
            line = d.vehicle.name.clone();
            facts = vec![told("defense", d.defense()), told("fuel", format!("{} of {}", d.fuel, d.vehicle.max_fuel))];
            let crew: Vec<&str> = d.crew.iter().filter_map(|a| self.one(&a.id)).map(|c| c.name.as_str()).collect();
            if !crew.is_empty() {
                facts.push(told("aboard", crew.join(", ")));
            }
            if d.melting {
                remarks.push("its reactor is melting down: 1 CD each round, and it explodes on an Effect".into());
            }
        }
        let places = self.places(c);
        One {
            kind: match c.source {
                Source::Character(_) => "character",
                Source::PartyNpc(_) => "party_npc",
                Source::Npc => "npc",
                Source::Vehicle => "vehicle",
            },
            character: c.character().map(String::from),
            ours: fight::party_side(list, c),
            now: current.is_some() && (current == Some(c.id.as_str()) || current == with.as_deref()),
            with,
            grouped: c.grouped,
            alike: if c.follows.is_some() || c.dead || fallout_db::group_of(list, &c.id).len() > 1 { 0 } else { fight::alike(list, c).len().min(GROUP - 1) },
            initiative: c.initiative,
            roll: c.roll,
            tie,
            missing: live.missing,
            health: live.health,
            max_health: live.max_health,
            luck: live.luck,
            max_luck: live.max_luck,
            rads: live.rads,
            injuries: live.injuries.into_iter().map(|place| Hurt { effect: injury_effect(&place), place }).collect(),
            rules,
            slots: if c.is_character() { INJURY_SLOT_NAMES.iter().map(|s| s.to_string()).collect() } else { places.clone() },
            places,
            dying: c.dying,
            dead: c.dead,
            out: self.out(c),
            zone: c.zone.clone(),
            aboard: fight::vehicle_of(list, &c.id).map(|v| format!("in {}", v.name)),
            line,
            facts,
            remarks,
            attacks,
            abilities,
            id: c.id.clone(),
            name: c.name.clone(),
        }
    }

    fn weapon(&self, who: &Combatant, a: &Arm) -> Weapon {
        let w = &a.attack;
        let left = a.ammo.as_ref().map(|(_, _, left)| *left);
        let others = self.fight.combatants.iter().filter(|t| t.id != who.id && !t.dead);
        Weapon {
            name: w.name.clone(),
            text: a.text(),
            note: a.note.clone(),
            target: w.target,
            critical: w.critical,
            most: if w.range.is_some() { w.most_extra(left) } else { 0 },
            step: w.step_dice(),
            dice: w.dice,
            ammo: a.ammo.as_ref().map(|(_, name, left)| (if *name == w.name { format!("{left} left") } else { format!("{name}: {left} left") }, *left >= w.shots())),
            difficulty: a.difficulty(None, None).0,
            at: others
                .map(|t| {
                    let (difficulty, why) = a.difficulty(Some(self.defense(t)), self.range(who, t));
                    At { id: t.id.clone(), difficulty, why: why.join(", ") }
                })
                .collect(),
        }
    }

    fn turn(&self) -> Option<Turn> {
        let c = self.one(self.fight.enc.current.as_deref()?)?;
        let able = if c.dead || c.dying { Vec::new() } else { self.able(&c.id) };
        let group = fallout_db::group_of(&self.fight.combatants, &c.id);
        let standing = group.iter().filter_map(|id| self.one(id)).filter(|c| !self.out(c)).count();
        Some(Turn {
            id: c.id.clone(),
            name: c.name.clone(),
            dying: (c.dying && !c.dead).then(|| {
                let (difficulty, comp) = dying_test(self.live(c).injuries.len() as i64);
                format!("END + Survival, difficulty {difficulty}, complication {comp}-20. Passed: still alive, and still dying. Failed: dies.")
            }),
            group: c.draft.as_ref().filter(|_| group.len() > 1 && standing > 0).map(|d| (standing, if standing > 1 { fight::group_lines(d, standing) } else { Vec::new() })),
            actors: able.into_iter().map(|a| Actor { id: a.id.clone(), name: a.name.clone(), weapons: self.arms(a).iter().map(|w| self.weapon(a, w)).collect() }).collect(),
        })
    }

    async fn shown(&self) -> Answer<Shown> {
        let party = party_name(&self.db, &self.fight.enc.party_id).await?;
        let (e, list) = (&self.fight.enc, &self.fight.combatants);
        let groups = ties(list);
        let xp: i64 = list.iter().filter_map(|c| c.draft.as_ref()?.xp).sum();
        let levels: Vec<i64> = self.people.iter().map(|p| i64::from(p.r.level)).collect();
        let zones = &self.fight.zones;
        let apart = zones.iter().enumerate().flat_map(|(i, a)| zones[i + 1..].iter().map(move |b| (a, b)));
        let mut ranges: Vec<_> = self.fight.ranges.pairs.iter().map(|((a, b), band)| (a.clone(), b.clone(), band.index())).collect();
        ranges.sort();
        let free = |id: &str| !list.iter().any(|c| matches!(&c.source, Source::Character(x) | Source::PartyNpc(x) if x == id));
        let mut now = Shown {
            rev: String::new(),
            id: e.id.clone(),
            party,
            party_id: e.party_id.clone(),
            name: e.name.clone(),
            notes: e.notes.clone(),
            round: e.round,
            started: e.started(),
            ended: e.ended,
            state: state(e),
            variable: e.variable_initiative,
            advantage: e.advantage.clone(),
            pairs: e.range_mode == RangeMode::Pairs,
            zones: zones.iter().map(|z| (z.id.clone(), z.name.clone())).collect(),
            apart: apart.map(|(a, b)| (a.id.clone(), b.id.clone(), self.fight.ranges.zone_distance(&a.id, &b.id))).collect(),
            ranges,
            bands: RangeBand::ALL.map(|b| b.name()).to_vec(),
            damage_types: DAMAGE_TYPES.map(|(_, n)| n).to_vec(),
            budget: (xp > 0).then(|| difficulty_text(xp, ((levels.len() as i64).max(1), party_level(&levels)))),
            who: turn_order(list).iter().filter_map(|id| self.one(id)).map(|c| self.shown_one(c, &groups)).collect(),
            turn: self.turn(),
            characters: self.people.iter().filter(|p| free(&p.r.id)).map(|p| Free { id: p.r.id.clone(), name: p.r.name.clone(), role: "character" }).collect(),
            npcs: self.npcs.iter().filter(|n| free(&n.id)).map(|n| Free { id: n.id.clone(), name: n.title(), role: n.role.label() }).collect(),
        };
        now.rev = secrets::hash(&serde_json::to_string(&now).map_err(crate::broken)?)[..22].to_string();
        Ok(now)
    }
}

pub async fn read(State(app): State<Shared>, _: Gm, Path(id): Path<String>, Query(known): Query<Known>) -> Answer<Json<Option<Shown>>> {
    let now = Stage::set(&app, &id).await?.shown().await?;
    Ok(Json((now.rev != known.rev).then_some(now)))
}

// --------------------------------------------------------------- what's done

/// One thing done in a fight. As on a sheet, amounts are said by how much they
/// change.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Act {
    Name { name: String },
    /// `was`: what they looked like when the writing began.
    Notes { was: String, text: String },
    /// `followers`: with their companions and allies.
    AddCharacters { who: Vec<String>, followers: bool },
    AddPartyNpc { id: String },
    /// From the codex.
    AddNpc { kind: NpcKind, id: String, count: i64, grouped: bool },
    Remove { id: String },
    /// `first`: who began it, and has a turn before the first round.
    Start { first: Option<String> },
    Variable { on: bool, advantage: Option<String> },
    /// `round` and `current` are what was seen, so that two devices don't skip
    /// somebody.
    Next { round: i64, current: Option<String> },
    End,
    Reopen,
    Health { id: String, by: i64 },
    Luck { id: String, by: i64 },
    Injury { id: String, place: String, by: i64 },
    Dying { id: String, on: bool },
    Dead { id: String, on: bool },
    Initiative { id: String, to: i64 },
    Tie { id: String, up: bool },
    /// With others like it.
    Group { id: String },
    Ungroup { id: String },
    AddZone { name: String },
    RemoveZone { id: String },
    Zone { id: String, zone: Option<String> },
    Apart { a: String, b: String, zones: i64 },
    Pairs { on: bool },
    Range { a: String, b: String, band: usize },
    /// Rolls to hit, and takes the shot. Weapons by place and name.
    Hit { who: String, at: usize, weapon: String, target: Option<String>, dice: u32, more: i64, critical: Option<u32>, ammo: bool },
    /// Rolls the damage. `paid`: rounds this attack has used already.
    Damage { who: String, at: usize, weapon: String, target: Option<String>, extra: i64, more: i64, ammo: bool, paid: i64 },
    /// Rolls where it lands.
    Place { target: String },
    /// Somebody takes damage. `kind`: `DAMAGE_TYPES`.
    Strike { target: String, amount: i64, kind: usize, piercing: i64, place: String },
}

/// Dice, and what they come to.
#[derive(Serialize)]
struct Roll {
    dice: Vec<String>,
    text: String,
    /// Rounds this attack has used.
    paid: i64,
    /// For the damage form.
    damage: Option<(i64, usize, i64)>,
    place: Option<String>,
}

#[derive(Default, Serialize)]
struct Did {
    notes: Vec<String>,
    refused: Option<String>,
    roll: Option<Roll>,
    /// What a hit did.
    struck: Option<String>,
}

fn no(why: impl Into<String>) -> Answer<Did> {
    Ok(Did { refused: Some(why.into()), ..Default::default() })
}

fn gone() -> Answer<Did> {
    no("they aren't in this fight any more")
}

/// Most of anything in one go.
const BY: i64 = 1000;

impl Stage<'_> {
    /// Changes a character as on their sheet.
    async fn play(&mut self, user: &User, character: &str, changes: &[Change]) -> Answer<Option<String>> {
        let r = self.db.load_character(character).await?;
        let (played, problem) = change(self.app, &self.db, &self.book, user, &r, changes).await?;
        let after = self.db.load_character(character).await?;
        if let (Some(slot), Some(now)) = (self.people.iter_mut().find(|p| p.r.id == character), Person::of(&self.book, after)) {
            *slot = now;
        }
        Ok(problem.or_else(|| played.into_iter().find_map(|p| p.refused)))
    }

    /// HP, or an injury there or treated. At 0 HP a character is dying.
    async fn hurt(&mut self, user: &User, id: &str, health: i64, injuries: &[(&str, i64)]) -> Answer<Option<String>> {
        let Some(c) = self.one(id).cloned() else { return Ok(Some("they aren't in this fight any more".into())) };
        let was = self.live(&c);
        let health = health.clamp(-BY, BY);
        let edit = |list: &mut Vec<String>| {
            for (place, by) in injuries {
                for _ in 0..(*by).min(20) {
                    list.push(place.to_string());
                }
                for _ in 0..(-by).min(20) {
                    if let Some(i) = list.iter().position(|x| x == place) {
                        list.remove(i);
                    }
                }
            }
        };
        let mut refused = None;
        match &c.source {
            Source::Character(of) => {
                let mut changes = Vec::new();
                if health != 0 {
                    changes.push(Change::Health { by: health });
                }
                for (place, by) in injuries {
                    let slot = INJURY_SLOT_NAMES.iter().position(|n| n == place).unwrap_or(3);
                    changes.push(Change::Injury { slot, by: *by });
                }
                refused = self.play(user, of, &changes).await?;
                self.falls(id, was.health);
            }
            Source::PartyNpc(of) => {
                let Some(n) = self.npcs.iter_mut().find(|n| n.id == *of) else { return Ok(Some("they aren't in the party any more".into())) };
                n.current_health = (n.current_health + health).clamp(0, n.max_health());
                edit(&mut n.injuries);
                self.db.put_party_npc(n).await?;
            }
            Source::Npc | Source::Vehicle => fight::update(&mut self.fight.combatants, id, |c| {
                c.current_health = (c.current_health + health).clamp(0, c.max_health);
                edit(&mut c.injuries);
            }),
        }
        Ok(refused)
    }

    /// Whether a character is dying, now that their HP changed.
    fn falls(&mut self, id: &str, was: i64) {
        let Some(health) = self.one(id).map(|c| self.live(c).health) else { return };
        if health != was {
            fight::update(&mut self.fight.combatants, id, |c| c.dying = health == 0 && !c.dead);
        }
    }

    fn join(&mut self, mut c: Combatant) {
        c.sort = self.fight.combatants.iter().map(|c| c.sort + 1).max().unwrap_or(0);
        self.fight.combatants.push(c);
    }

    /// Someone who joins a fight with variable initiative rolls too.
    fn newcomers(&mut self) {
        let e = &self.fight.enc;
        if e.variable_initiative && e.started() {
            fight::roll_initiative(&mut self.fight.combatants, e.advantage.clone().as_deref(), false, &mut self.rng);
        }
    }

    fn pass(&mut self) -> Vec<String> {
        let mut enc = self.fight.enc.clone();
        fight::pass_turn(&mut enc, &self.fight.combatants, &|c| self.out(c));
        let (again, current) = (enc.round > self.fight.enc.round, enc.current.clone());
        self.fight.enc = enc;
        // a vehicle whose pilot is up starts its turn
        let mut said = Vec::new();
        for c in self.fight.combatants.iter_mut().filter(|c| c.is_vehicle() && !c.dead) {
            let mine = c.follows.is_some() && c.follows == current;
            let Some(d) = c.driven.as_mut() else { continue };
            if again && d.melting {
                said.push(format!("{} is melting down: roll 1 CD, and it explodes on an Effect", c.name));
            }
            if mine && d.new_turn(&c.injuries) {
                said.push(format!("{} leaks fuel: {} left", c.name, d.fuel));
            }
        }
        said
    }

    fn leaves(&mut self, id: &str) -> Vec<String> {
        let group = fallout_db::group_of(&self.fight.combatants, id).len() > 1;
        let mut said = Vec::new();
        if !group && self.fight.enc.current.as_deref() == Some(id) {
            said = self.pass();
            // (nobody else can act)
            if self.fight.enc.current.as_deref() == Some(id) {
                self.fight.enc.current = None;
            }
        }
        let f = &mut self.fight;
        for v in f.combatants.iter_mut().filter(|c| c.driven.as_ref().is_some_and(|d| d.aboard(id).is_some())) {
            let Some(d) = v.driven.as_mut() else { continue };
            let pilot = d.pilot() == Some(id);
            d.leave(id);
            if pilot {
                (v.follows, v.initiative, v.roll) = (None, 0, None);
            }
        }
        // the rest of a group goes on under its next member
        let heir = f.combatants.iter().filter(|c| c.grouped && c.follows.as_deref() == Some(id)).min_by_key(|c| c.sort).map(|c| c.id.clone());
        for c in f.combatants.iter_mut().filter(|c| c.follows.as_deref() == Some(id)) {
            c.follows = heir.clone().filter(|h| *h != c.id);
            c.grouped &= c.follows.is_some();
        }
        if f.enc.current.as_deref() == Some(id) {
            f.enc.current = heir;
        }
        if f.enc.initiator.as_deref() == Some(id) {
            f.enc.initiator = None;
        }
        f.combatants.retain(|c| c.id != id);
        f.ranges.pairs.retain(|(a, b), _| a != id && b != id);
        said
    }

    /// The weapon that was picked, unless it's another one by now.
    fn picked(&self, who: &str, at: usize, weapon: &str) -> Option<(Combatant, Arm)> {
        let c = self.one(who)?;
        Some((c.clone(), self.arms(c).into_iter().nth(at).filter(|a| a.attack.name == weapon)?))
    }

    /// Uses up rounds. `Some`: why not.
    async fn shoot(&mut self, user: &User, c: &Combatant, arm: &Arm, rounds: i64) -> Answer<Option<String>> {
        let (Some((ammo, _, left)), Some(of)) = (&arm.ammo, c.character()) else { return Ok(None) };
        if rounds <= 0 {
            return Ok(None);
        }
        if *left < rounds {
            return Ok(Some("not enough ammo".into()));
        }
        self.play(user, of, &[Change::Ammo { id: *ammo, by: -rounds }]).await
    }

    fn place_at(&mut self, c: &Combatant) -> (u32, String) {
        let roll = self.rng.below(20) + 1;
        let place = match &c.driven {
            Some(d) => d.vehicle.place_at(roll).map(|p| p.name.clone()).unwrap_or_default(),
            None => self.hits(c).location(roll).to_string(),
        };
        (roll, place)
    }

    async fn act(&mut self, user: &User, act: &Act) -> Answer<Did> {
        let mut did = Did::default();
        let there = |s: &Self, id: &str| s.one(id).is_some();
        match act {
            Act::Name { name } => self.fight.enc.name = named(name, self.fight.enc.name.clone())?,
            Act::Notes { was, text } => {
                let e = &mut self.fight.enc;
                if e.notes != *was && e.notes != *text {
                    return no("the notes were changed somewhere else in the meantime");
                }
                if text.chars().count() > NOTES {
                    return no("the notes are too long");
                }
                e.notes = text.clone();
            }
            Act::AddCharacters { who, followers } => {
                let enc = self.fight.enc.id.clone();
                for id in who {
                    let Some(p) = self.people.iter().find(|p| p.r.id == *id) else { return no("they aren't in the party any more") };
                    if self.fight.combatants.iter().any(|c| c.character() == Some(id)) {
                        continue;
                    }
                    if self.fight.combatants.len() >= MOST_IN {
                        return no("that's too many for one fight");
                    }
                    let c = Combatant::for_character(&enc, id, &p.r.name, derive(&effective_facts(&p.facts)).initiative.into());
                    self.join(c);
                    let with: Vec<PartyNpc> = self.npcs.iter().filter(|n| *followers && n.role != NpcRole::Npc && n.owner_id.as_ref() == Some(id)).cloned().collect();
                    for n in with {
                        self.enter(&n);
                    }
                }
                self.newcomers();
            }
            Act::AddPartyNpc { id } => {
                let Some(n) = self.npcs.iter().find(|n| n.id == *id).cloned() else { return no("they aren't in the party any more") };
                self.enter(&n);
                self.newcomers();
            }
            Act::AddNpc { kind, id, count, grouped } => {
                let count = (*count).clamp(1, 20);
                if self.fight.combatants.len() + count as usize > MOST_IN {
                    return no("that's too many for one fight");
                }
                let Some(npc) = npcs(self.app).await?.into_iter().find(|n| n.kind == *kind && n.id == *id) else { return no("that NPC isn't in the codex any more") };
                let mut new = Vec::new();
                for name in fight::names_for(&self.fight.combatants, &npc.draft.name, count) {
                    let mut draft = npc.draft.clone();
                    draft.name = name.clone();
                    let c = Combatant::for_npc(&self.fight.enc.id, draft, &name);
                    new.push(c.id.clone());
                    self.join(c);
                }
                self.newcomers();
                if *grouped {
                    for ids in new.chunks(GROUP) {
                        fight::group(&mut self.fight.enc, &mut self.fight.combatants, ids);
                    }
                }
            }
            Act::Remove { id } => {
                if there(self, id) {
                    did.notes = self.leaves(id);
                }
            }
            Act::Start { first } => {
                if self.fight.enc.started() {
                    return no("it has started already");
                }
                if self.fight.combatants.is_empty() || first.as_ref().is_some_and(|f| !there(self, f)) {
                    return gone();
                }
                if self.fight.enc.variable_initiative {
                    fight::roll_initiative(&mut self.fight.combatants, self.fight.enc.advantage.clone().as_deref(), true, &mut self.rng);
                }
                let mut enc = self.fight.enc.clone();
                fight::start(&mut enc, &self.fight.combatants, first.clone(), &|c| self.out(c));
                self.fight.enc = enc;
            }
            Act::Variable { on, advantage } => {
                self.fight.enc.variable_initiative = *on;
                self.fight.enc.advantage = advantage.clone().filter(|a| ["party", "enemies"].contains(&a.as_str()));
            }
            Act::Next { round, current } => {
                let e = &self.fight.enc;
                // (another device was first)
                if (e.round, &e.current) == (*round, current) && e.started() {
                    did.notes = self.pass();
                }
            }
            Act::End => (self.fight.enc.ended, self.fight.enc.current) = (true, None),
            Act::Reopen => self.fight.enc.ended = false,
            Act::Health { id, by } => did.refused = self.hurt(user, id, *by, &[]).await?,
            Act::Injury { id, place, by } => {
                let Some(c) = self.one(id) else { return gone() };
                let known = if c.is_character() { INJURY_SLOT_NAMES.contains(&place.as_str()) } else { self.places(c).contains(place) || self.live(c).injuries.contains(place) };
                if !known {
                    return no("they can't be injured there");
                }
                did.refused = self.hurt(user, id, 0, &[(place, *by)]).await?;
            }
            Act::Luck { id, by } => {
                let Some(c) = self.one(id).cloned() else { return gone() };
                let by = (*by).clamp(-BY, BY);
                match &c.source {
                    Source::Character(of) => did.refused = self.play(user, of, &[Change::Luck { by }]).await?,
                    Source::PartyNpc(of) => {
                        let Some(n) = self.npcs.iter_mut().find(|n| n.id == *of) else { return gone() };
                        n.luck_points = (n.luck_points + by).max(0);
                        self.db.put_party_npc(n).await?;
                    }
                    Source::Npc | Source::Vehicle => fight::update(&mut self.fight.combatants, id, |c| c.luck_points = (c.luck_points + by).max(0)),
                }
            }
            Act::Dying { id, on } => fight::update(&mut self.fight.combatants, id, |c| c.dying = *on && !c.dead),
            Act::Dead { id, on } => fight::update(&mut self.fight.combatants, id, |c| {
                c.dead = *on;
                c.dying &= !*on;
            }),
            Act::Initiative { id, to } => fight::update(&mut self.fight.combatants, id, |c| match &mut c.roll {
                Some(roll) => *roll = (*to).clamp(0, 99),
                None => c.initiative = (*to).clamp(0, 99),
            }),
            Act::Tie { id, up } => fight::untie(&mut self.fight.combatants, id, if *up { -1 } else { 1 }),
            Act::Group { id } => {
                let Some(c) = self.one(id) else { return gone() };
                let ids: Vec<String> = std::iter::once(id.clone()).chain(fight::alike(&self.fight.combatants, c).into_iter().take(GROUP - 1)).collect();
                if ids.len() < 2 || c.follows.is_some() {
                    return no("there's nobody like it to group it with");
                }
                fight::group(&mut self.fight.enc, &mut self.fight.combatants, &ids);
            }
            Act::Ungroup { id } => fight::ungroup(&mut self.fight.combatants, id),
            Act::AddZone { name } => {
                let zones = &mut self.fight.zones;
                if zones.len() >= MOST_ZONES {
                    return no("that's too many zones");
                }
                let sort = zones.iter().map(|z| z.sort + 1).max().unwrap_or(0);
                zones.push(Zone { id: fallout_db::new_id(), name: named(name, format!("zone {}", zones.len() + 1))?, sort });
            }
            Act::RemoveZone { id } => {
                let f = &mut self.fight;
                f.zones.retain(|z| z.id != *id);
                f.ranges.zone_distances.retain(|(a, b), _| a != id && b != id);
                f.combatants.iter_mut().filter(|c| c.zone.as_ref() == Some(id)).for_each(|c| c.zone = None);
            }
            Act::Zone { id, zone } => {
                if zone.as_ref().is_some_and(|z| !self.fight.zones.iter().any(|x| x.id == *z)) {
                    return no("that zone is gone");
                }
                fight::move_to(&mut self.fight.combatants, id, zone.clone());
            }
            Act::Apart { a, b, zones } => {
                if a == b || [a, b].iter().any(|z| !self.fight.zones.iter().any(|x| x.id == **z)) {
                    return no("that zone is gone");
                }
                self.fight.ranges.set_apart(a, b, *zones);
            }
            Act::Pairs { on } => self.fight.enc.range_mode = if *on { RangeMode::Pairs } else { RangeMode::Zones },
            Act::Range { a, b, band } => {
                let Some(band) = RangeBand::ALL.get(*band).filter(|_| a != b && there(self, a) && there(self, b)) else { return gone() };
                self.fight.ranges.set_pair(a, b, *band);
            }
            Act::Hit { who, at, weapon, target, dice, more, critical, ammo } => {
                let Some((c, arm)) = self.picked(who, *at, weapon) else { return no("that weapon isn't there any more: pick again") };
                let Some(tn) = arm.attack.target else { return no("it has no target number: the GM decides") };
                let aimed = target.as_deref().and_then(|t| self.one(t)).map(|t| (self.defense(t), self.range(&c, t)));
                let difficulty = (arm.difficulty(aimed.map(|a| a.0), aimed.and_then(|a| a.1)).0 + (*more).clamp(-20, 20)).max(0);
                let paid = if *ammo && arm.ammo.is_some() { arm.attack.shots() } else { 0 };
                if let Some(why) = self.shoot(user, &c, &arm, paid).await? {
                    return no(why);
                }
                let test = Test { target: tn, critical: critical.unwrap_or(arm.attack.critical).clamp(1, 20), complication: arm.attack.complication(), difficulty: difficulty as u32 };
                let dice = d20s(&mut self.rng, (*dice).clamp(1, 10));
                did.roll = Some(Roll { text: format!("{} (difficulty {difficulty})", test.verdict(&dice)), dice: dice.iter().map(u32::to_string).collect(), paid, damage: None, place: None });
            }
            Act::Damage { who, at, weapon, target, extra, more, ammo, paid } => {
                let Some((c, arm)) = self.picked(who, *at, weapon) else { return no("that weapon isn't there any more: pick again") };
                let w = &arm.attack;
                let paid = (*paid).clamp(0, BY);
                let free = arm.ammo.as_ref().filter(|_| *ammo).map(|(_, _, left)| left + paid);
                let extra = (*extra).clamp(0, if w.range.is_some() { w.most_extra(free) } else { 0 });
                let rounds = if free.is_some() { ((1 + extra) * w.shots() - paid).max(0) } else { 0 };
                let dice = (i64::from(w.dice) + extra * w.step_dice() + (*more).clamp(-50, 50)).clamp(0, 100) as u32;
                if dice == 0 {
                    return no("there are no dice to roll");
                }
                if let Some(why) = self.shoot(user, &c, &arm, rounds).await? {
                    return no(why);
                }
                let faces = combat_dice(&mut self.rng, dice);
                let hurt = w.hurt(&faces);
                let landed = target.as_deref().and_then(|t| self.one(t)).cloned().map(|t| self.place_at(&t));
                let mut text = arm.hurt_text(&hurt);
                if let Some((roll, place)) = &landed {
                    text.push_str(&format!(". Hit location {roll}: {place}"));
                }
                did.roll = Some(Roll {
                    dice: faces.iter().map(|f| combat_face_label((*f as usize).saturating_sub(1)).to_string()).collect(),
                    text,
                    paid: paid + rounds,
                    damage: Some((hurt.damage, arm.first_type(), hurt.piercing)),
                    place: landed.map(|(_, p)| p),
                });
            }
            Act::Place { target } => {
                let Some(t) = self.one(target).cloned() else { return gone() };
                let (roll, place) = self.place_at(&t);
                did.roll = Some(Roll { dice: vec![roll.to_string()], text: format!("rolled {roll}: {place}"), paid: 0, damage: None, place: Some(place) });
            }
            Act::Strike { target, amount, kind, piercing, place } => {
                let Some(c) = self.one(target).cloned() else { return gone() };
                if c.is_vehicle() {
                    return no("vehicles are hit in the desktop app, where the crew and the engine are; or change its health by hand");
                }
                let (Some((dtype, _)), true) = (DAMAGE_TYPES.get(*kind), self.places(&c).contains(place)) else { return no("they can't be hit there") };
                let live = self.live(&c);
                if live.missing {
                    return no("they aren't in the party any more");
                }
                let blow = Blow {
                    name: &c.name,
                    character: c.is_character(),
                    dying: c.dying,
                    health: live.health,
                    amount: (*amount).clamp(0, BY),
                    dtype,
                    piercing: (*piercing).clamp(0, BY),
                    place,
                    resistance: self.resistance(&c, dtype, place),
                    critical: fight::critical_on(self.person(&c).map(|p| &p.facts)),
                };
                let hit = blow.land();
                let mut text = hit.text;
                if let (true, Some(of)) = (hit.rads, c.character()) {
                    did.refused = self.play(user, of, &[Change::Rads { by: hit.damage }]).await?;
                    let now = self.live(&c);
                    text.push_str(&format!(" as rads: {}/{} HP now", now.health, now.max_health));
                    if now.health == 0 && live.health > 0 {
                        text.push_str(". Falls prone and is dying");
                    }
                    self.falls(target, live.health);
                } else {
                    let injuries = [(place.as_str(), hit.injuries)];
                    did.refused = self.hurt(user, target, -hit.damage, if hit.injuries > 0 { &injuries } else { &[] }).await?;
                }
                did.struck = Some(text);
            }
        }
        Ok(did)
    }

    fn enter(&mut self, n: &PartyNpc) {
        let in_it = self.fight.combatants.iter().any(|c| matches!(&c.source, Source::PartyNpc(x) if *x == n.id));
        if !in_it && self.fight.combatants.len() < MOST_IN {
            let c = fight::party_npc_joins(&self.fight.enc.id, &self.fight.combatants, n);
            self.join(c);
        }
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
pub struct Answered {
    #[serde(flatten)]
    shown: Shown,
    played: Value,
    problem: Option<String>,
}

pub async fn play(State(app): State<Shared>, Gm(user): Gm, Path(id): Path<String>, Json(p): Json<Play>) -> Answer<Json<Answered>> {
    if p.changes.len() > AT_ONCE {
        return Err(bad("that's too much at once"));
    }
    if p.once.len() > 64 {
        return Err(bad("that isn't a name for a change"));
    }
    let _writing = app.writing.lock().await;
    let mut stage = Stage::set(&app, &id).await?;
    let once = format!("{} fight {id} {}", user.id, p.once);
    if !p.once.is_empty() {
        if let Some((_, played, problem)) = remembered(&app, &once).await {
            return Ok(Json(Answered { shown: stage.shown().await?, played, problem }));
        }
    }
    let (mut played, mut problem) = (Vec::new(), None);
    for a in &p.changes {
        match stage.act(&user, a).await {
            Ok(did) => played.push(did),
            // (what was done to somebody before it is done, so the fight has to know)
            Err(e) => {
                problem = Some(e.1);
                break;
            }
        }
    }
    stage.keep().await?;
    let played = serde_json::to_value(played).map_err(crate::broken)?;
    if !p.once.is_empty() {
        remember(&app, (once, played.clone(), problem.clone())).await;
    }
    Ok(Json(Answered { shown: stage.shown().await?, played, problem }))
}
