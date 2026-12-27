//! Making a character on the web (8.5.0): the page sends what's chosen and gets
//! what there is to choose next. The rules are `fallout_db::making`.

use axum::extract::{Path, State};
use axum::Json;
use fallout_core::{CharacterRecord, Rng};
use fallout_db::making::{Basis, Draft, Making, Step};
use fallout_db::{sync_text, Db};
use rand::RngCore;
use serde::{Deserialize, Serialize};

use crate::characters::{in_party, may_touch, new_id, note_version, open, owner_of, room_for, some_player, write};
use crate::session::User;
use crate::sheet::{finished, rulebook};
use crate::{bad, not_found, Answer, App, Shared};

/// An unfinished character to go on with, or a finished one to make again.
#[derive(Serialize)]
pub struct Begun {
    name: String,
    player_id: String,
    party_id: String,
    draft: Draft,
}

fn unfinished(r: &CharacterRecord) -> Answer<()> {
    if r.accepted { Err(bad("this character is finished already")) } else { Ok(()) }
}

pub async fn read(State(app): State<Shared>, user: User, Path(id): Path<String>) -> Answer<Json<Begun>> {
    let (db, r) = open(&app, &user, &id).await?;
    unfinished(&r)?;
    Ok(Json(Begun { draft: rulebook(&app, &db).await?.draft_of(&r), name: r.name, player_id: r.player_id, party_id: r.party_id }))
}

/// The start of a new version of a finished character (8.6.0).
pub async fn again(State(app): State<Shared>, user: User, Path(id): Path<String>) -> Answer<Json<Begun>> {
    let (db, r) = open(&app, &user, &id).await?;
    finished(&r)?;
    Ok(Json(Begun { draft: rulebook(&app, &db).await?.draft_again(&r), name: r.name, player_id: r.player_id, party_id: r.party_id }))
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    /// Only an answer.
    #[default]
    Nothing,
    /// The steps that are done, to go on later.
    Unfinished,
    Finished,
}

#[derive(Deserialize)]
pub struct GoOn {
    party_id: String,
    draft: Draft,
    step: Step,
    /// The background's rolls to make, or make again.
    #[serde(default)]
    roll: Vec<usize>,
    #[serde(default)]
    keep: Keep,
    /// The finished character this is a new version of. Nothing is saved
    /// before the end then, as in the app.
    #[serde(default)]
    from: Option<String>,
    /// Whose it is: only a GM chooses that.
    #[serde(default)]
    player_id: Option<String>,
}

/// The answer, and whether it was saved.
#[derive(Serialize)]
pub struct Went {
    #[serde(flatten)]
    making: Making,
    saved: bool,
}

/// The character, if there is one with this id already.
async fn begun(app: &App, user: &User, db: &Db, id: &str) -> Answer<Option<CharacterRecord>> {
    match db.load_character(id).await {
        Ok(r) if !may_touch(user, &r.player_id) => Err(not_found()),
        Ok(r) => unfinished(&r).map(|_| Some(r)),
        Err(fallout_db::DbError::NotFound(_)) => {
            room_for(app, user, &db.list_characters().await?, id, &owner_of(user)?).await?;
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

pub async fn go_on(State(app): State<Shared>, user: User, Path(id): Path<String>, Json(g): Json<GoOn>) -> Answer<Json<Went>> {
    let id = new_id(&id)?;
    let _writing = if g.keep == Keep::Nothing { None } else { Some(app.writing.lock().await) };
    let db = app.game().await?;
    let old = begun(&app, &user, &db, &id).await?;
    let source = match &g.from {
        Some(_) if old.is_some() => return Err(bad("that id is an unfinished character's")),
        Some(from) => Some(open(&app, &user, from).await?.1),
        None => None,
    };
    source.as_ref().map(finished).transpose()?;
    let owner = match (&g.player_id, old.as_ref().or(source.as_ref())) {
        (Some(_), _) if !user.gm => return Err(bad("only a GM chooses whose character it is")),
        (Some(p), _) => {
            some_player(&db, p).await?;
            p.clone()
        }
        (None, Some(r)) => r.player_id.clone(),
        (None, None) => owner_of(&user)?,
    };
    if old.as_ref().is_none_or(|r| r.party_id != g.party_id) {
        in_party(&app, &user, &g.party_id).await?;
    }
    let book = rulebook(&app, &db).await?;
    let books = db.perk_books(&g.party_id).await?;
    let basis = match (&source, &old) {
        (Some(r), _) => Basis::Again(r),
        (None, Some(r)) => Basis::Unfinished(r),
        (None, None) => Basis::New,
    };
    let mut rng = Rng::new(rand::thread_rng().next_u64());
    let settled = book.settle(&db, g.draft, &books, basis, &g.roll, &mut rng).await?;
    // (without an origin there's nothing to save yet)
    let saved = g.keep == Keep::Finished || (g.keep == Keep::Unfinished && source.is_none() && settled.may_be_saved());
    if saved {
        let record = settled.record(&id, &owner, &g.party_id, g.keep == Keep::Finished)?;
        write(db.replace_character(&record).await)?;
        let after = db.load_character(&id).await?;
        note_version(&app, &id, &sync_text(&after), &user.signature(), user.gm).await?;
    }
    Ok(Json(Went { making: settled.view(g.step)?, saved }))
}
