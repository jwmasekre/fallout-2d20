//! The sheet for playing with (8.1.0): the page gets a character with
//! everything worked out, and sends back what was done, not a whole
//! character. The rules are the app's own (`fallout_db::play`).

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::Json;
use fallout_core::settlement::REPUTATION;
use fallout_core::store::Goods;
use fallout_core::{CharacterRecord, LevelChange, Rng};
use fallout_db::company::{vehicle_sheet, CompanionSheet, VehicleSheet};
use fallout_db::play::{Change, Played, Rulebook, Sheet};
use fallout_db::items::{Catalog, Fits};
use fallout_db::level::Levelling;
use fallout_db::{sync_text, Db, FactionRecord, ModKind, NIL_ID};
use fallout_net::{faction_view, settlement_views, SettlementView};
use rand::RngCore;
use serde::{Deserialize, Serialize};

use crate::characters::{note_version, open};
use crate::session::User;
use crate::{bad, secrets, Answer, App, Shared};

/// A page sends what was tapped in a moment, not more.
pub const AT_ONCE: usize = 50;

/// The game data as sheets need it; read again when the GM's app has sent
/// something else.
pub async fn rulebook(app: &App, db: &Db) -> Answer<Arc<Rulebook>> {
    let rev = format!("{}-{}", db.version().await?, db.game_data_rev().await?);
    let mut kept = app.rulebook.lock().await;
    if let Some((of, book)) = &*kept {
        if *of == rev {
            return Ok(book.clone());
        }
    }
    let book = Arc::new(db.load_rulebook().await?);
    *kept = Some((rev, book.clone()));
    Ok(book)
}

#[derive(Serialize)]
pub struct Shown {
    /// Of all this: ask with it, and the answer is `null` until it's another.
    rev: String,
    sheet: Sheet,
    /// Their companion and allies, and the party's vehicles (8.8.0).
    companions: Vec<CompanionSheet>,
    vehicles: Vec<VehicleSheet>,
    /// How the party's settlements do, and who knows them (8.9.0).
    settlements: Vec<SettlementView>,
    factions: Vec<Reputation>,
    /// The party's action points, and the most they can have (8.10.0).
    ap: Option<(i64, i64)>,
}

#[derive(Serialize)]
struct Rank {
    rank: i32,
    /// "friendly"
    word: &'static str,
    meaning: String,
}

fn ranked(rank: i32, meaning: &str) -> Rank {
    let rank = rank.clamp(0, 5);
    Rank { rank, word: REPUTATION[rank as usize], meaning: meaning.into() }
}

/// Where the party stands with a faction or place, and this character when
/// they have a rank of their own.
#[derive(Serialize)]
struct Reputation {
    name: String,
    about: String,
    party: Rank,
    own: Option<Rank>,
}

fn reputation(f: &FactionRecord, r: &CharacterRecord) -> Reputation {
    let party = faction_view(f);
    let own = f.state.has_own(&r.id).then(|| f.state.standing(Some(&r.id)).rank.clamp(0, 5));
    Reputation { party: ranked(party.rank, &party.meaning), own: own.map(|rank| ranked(rank, f.state.meaning(rank))), name: party.name, about: party.about }
}

/// The party's vehicles that players see, without the GM's notes.
async fn vehicles(db: &Db, party: &str, goods: &Goods) -> Answer<Vec<VehicleSheet>> {
    let mut out = Vec::new();
    let members = db.party_members(party).await?;
    for mut c in db.party_vehicles(party).await?.into_iter().filter(|v| v.visible) {
        c.state.notes.clear();
        let car = db.car(&c.id).await?;
        let mut trunk: Vec<String> = car.trunk.stock.iter().filter(|s| s.quantity > 0).map(|s| format!("{} x{}", goods.stock_name(s), s.quantity)).collect();
        trunk.sort_by_key(|t| t.to_lowercase());
        let owner = members.iter().find(|m| Some(&m.id) == c.owner_id.as_ref()).map(|m| m.name.as_str());
        out.push(vehicle_sheet(&c.id, &c.name, owner, &c.state, &trunk));
    }
    Ok(out)
}

async fn shown(app: &App, db: &Db, book: &Rulebook, r: &CharacterRecord) -> Answer<Shown> {
    let effects = db.load_effects(&r.id).await?;
    let player = db.load_players().await?.into_iter().find(|p| p.id == r.player_id && p.id != NIL_ID).map(|p| p.username);
    let party = db.load_parties().await?.into_iter().find(|p| p.id == r.party_id && p.id != NIL_ID).map(|p| p.name);
    let sheet = book.sheet(r, &effects, &player.unwrap_or_default(), &party.unwrap_or_default())?;
    let in_party = r.party_id != NIL_ID;
    let mut now = Shown {
        rev: String::new(),
        sheet,
        companions: db.companions(r).await?,
        vehicles: if in_party { vehicles(db, &r.party_id, &book.goods).await? } else { Vec::new() },
        // (from what's here, so also while the GM's app is off: 8.12.0)
        factions: if in_party { db.factions(&r.party_id).await?.iter().filter(|f| f.visible).map(|f| reputation(f, r)).collect() } else { Vec::new() },
        settlements: if in_party { settlement_views(db, &r.party_id, &book.goods).await? } else { Vec::new() },
        ap: if r.party_id == NIL_ID { None } else { Some((db.load_party_ap(&r.party_id).await?.0, db.party_ap_max(&r.party_id).await?)) },
    };
    now.rev = secrets::hash(&serde_json::to_string(&now).map_err(crate::broken)?)[..22].to_string();
    Ok(now)
}

pub fn finished(r: &CharacterRecord) -> Answer<()> {
    if r.accepted { Ok(()) } else { Err(bad("this character isn't finished yet: go on making it first")) }
}

#[derive(Deserialize)]
pub struct Known {
    #[serde(default)]
    pub rev: String,
}

pub async fn read(State(app): State<Shared>, user: User, Path(id): Path<String>, Query(known): Query<Known>) -> Answer<Json<Option<Shown>>> {
    let (db, r) = open(&app, &user, &id).await?;
    finished(&r)?;
    let now = shown(&app, &db, &*rulebook(&app, &db).await?, &r).await?;
    Ok(Json((now.rev != known.rev).then_some(now)))
}

/// Who something is chosen for: some things are in one campaign only (8.17.0).
#[derive(Deserialize)]
pub struct For {
    character: Option<String>,
    party: Option<String>,
}

impl For {
    async fn party(self, app: &App, user: &User) -> Answer<String> {
        Ok(match self.character {
            Some(id) => open(app, user, &id).await?.1.party_id,
            None => self.party.unwrap_or_else(|| NIL_ID.into()),
        })
    }
}

/// What there is to add: the books' and the GM's own things.
pub async fn items(State(app): State<Shared>, user: User, Query(whose): Query<For>) -> Answer<Json<Catalog>> {
    let db = app.game().await?;
    let party = whose.party(&app, &user).await?;
    Ok(Json(rulebook(&app, &db).await?.catalog(user.gm, &party)))
}

/// The mods and legendary effects that go on a weapon or a piece of apparel.
pub async fn fits(State(app): State<Shared>, user: User, Path((kind, id)): Path<(ModKind, i64)>, Query(whose): Query<For>) -> Answer<Json<Fits>> {
    let db = app.game().await?;
    let party = whose.party(&app, &user).await?;
    rulebook(&app, &db).await?.fits(kind, id, &party).map(Json).ok_or_else(crate::not_found)
}

/// Levelling up: what there is to choose after what's chosen. Changes nothing.
pub async fn level(State(app): State<Shared>, user: User, Path(id): Path<String>, Json(change): Json<LevelChange>) -> Answer<Json<Levelling>> {
    let (db, r) = open(&app, &user, &id).await?;
    finished(&r)?;
    let books = db.perk_books(&r.party_id).await?;
    rulebook(&app, &db).await?.levelling(&r, &books, &change).map(Json).map_err(|why| bad(&why))
}

#[derive(Deserialize)]
pub struct Play {
    changes: Vec<Change>,
    /// The page's own name for this. When the answer gets lost it sends the
    /// same again, and that mustn't count twice.
    #[serde(default)]
    once: String,
}

/// Whose it was, and the answer.
pub type Remembered = (String, serde_json::Value, Option<String>);

/// How many of those are remembered.
const REMEMBERED: usize = 1000;

#[derive(Serialize)]
pub struct Answered {
    #[serde(flatten)]
    shown: Shown,
    /// What came of each change; it stops at one that can't be made.
    played: serde_json::Value,
    /// Why it stopped.
    problem: Option<String>,
}

pub async fn remembered(app: &App, once: &str) -> Option<Remembered> {
    app.played.lock().await.iter().find(|(o, ..)| o == once).cloned()
}

pub async fn remember(app: &App, done: Remembered) {
    let mut kept = app.played.lock().await;
    kept.push_back(done);
    if kept.len() > REMEMBERED {
        kept.pop_front();
    }
}

/// Makes changes to a character, up to one that can't be made, with a version
/// before and after for its history. Hold `app.writing`.
pub async fn change(app: &App, db: &Db, book: &Rulebook, user: &User, before: &CharacterRecord, changes: &[Change]) -> Answer<(Vec<Played>, Option<String>)> {
    let id = &before.id;
    // whatever changed it without a note, such as an update of the server
    note_version(app, id, &sync_text(before), "the server", true).await?;
    let mut rng = Rng::new(rand::thread_rng().next_u64());
    let (mut played, mut problem) = (Vec::new(), None);
    for change in changes {
        match db.play(id, &book.rules(), &mut rng, change).await {
            Ok(done) => played.push(done),
            // (the ones before it are made, so there's still a sheet to show)
            Err(e) => {
                problem = Some(crate::Error::from(e).1);
                break;
            }
        }
    }
    note_version(app, id, &sync_text(&db.load_character(id).await?), &user.signature(), user.gm).await?;
    Ok((played, problem))
}

pub async fn play(State(app): State<Shared>, user: User, Path(id): Path<String>, Json(p): Json<Play>) -> Answer<Json<Answered>> {
    if p.changes.len() > AT_ONCE {
        return Err(bad("that's too much at once"));
    }
    if p.once.len() > 64 {
        return Err(bad("that isn't a name for a change"));
    }
    let _writing = app.writing.lock().await;
    let (db, before) = open(&app, &user, &id).await?;
    finished(&before)?;
    let book = rulebook(&app, &db).await?;
    let once = format!("{} {id} {}", user.id, p.once);
    if !p.once.is_empty() {
        if let Some((_, played, problem)) = remembered(&app, &once).await {
            return Ok(Json(Answered { shown: shown(&app, &db, &book, &before).await?, played, problem }));
        }
    }
    let (played, problem) = change(&app, &db, &book, &user, &before, &p.changes).await?;
    let played = serde_json::to_value(played).map_err(crate::broken)?;
    if !p.once.is_empty() {
        remember(&app, (once, played.clone(), problem.clone())).await;
    }
    let after = db.load_character(&id).await?;
    Ok(Json(Answered { shown: shown(&app, &db, &book, &after).await?, played, problem }))
}
