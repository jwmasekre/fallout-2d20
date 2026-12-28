//! Players and parties, made and changed by the GM in a browser (8.24.0). As
//! in `models.rs`: it's in the server's game at once, and in `gm_changes` until
//! the desktop app has done the same.

use std::collections::HashSet;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use fallout_db::{Db, GmStep, PartyCard, NIL_ID};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::models::note;
use crate::session::Gm;
use crate::{bad, not_found, Answer, App, Error, Shared};

/// Longer than any name.
const LONGEST: usize = 100;

#[derive(Serialize)]
struct Player {
    id: String,
    name: String,
    /// Someone signs in as them.
    account: bool,
}

#[derive(Serialize)]
struct Party {
    id: String,
    #[serde(flatten)]
    card: PartyCard,
}

#[derive(Serialize)]
pub struct People {
    players: Vec<Player>,
    parties: Vec<Party>,
    sourcebooks: Vec<Value>,
}

pub async fn list(State(app): State<Shared>, _: Gm) -> Answer<Json<People>> {
    let db = app.game().await?;
    let accounts: HashSet<String> = sqlx::query_scalar("SELECT player_id FROM users WHERE player_id IS NOT NULL").fetch_all(&app.accounts).await?.into_iter().collect();
    let players = db.load_players().await?.into_iter().filter(|p| p.id != NIL_ID);
    let parties = db.load_parties().await?.into_iter().filter(|p| p.id != NIL_ID);
    Ok(Json(People {
        players: players.map(|p| Player { account: accounts.contains(&p.id), id: p.id, name: p.username }).collect(),
        parties: parties.map(|p| Party { id: p.id, card: PartyCard { name: p.name, sourcebooks: p.sourcebook_ids } }).collect(),
        sourcebooks: db.load_sourcebooks().await?.into_iter().map(|b| json!({ "id": b.id, "name": b.name })).collect(),
    }))
}

/// What's missing stays as it is.
#[derive(Deserialize)]
pub struct Wish {
    name: Option<String>,
    sourcebooks: Option<Vec<i64>>,
}

impl Wish {
    fn name(&self) -> Answer<Option<&str>> {
        match self.name.as_deref().map(str::trim) {
            Some(n) if n.chars().count() > LONGEST => Err(bad("that name is too long")),
            n => Ok(n),
        }
    }

    async fn books(&self, db: &Db) -> Answer<Option<Vec<i64>>> {
        let Some(books) = &self.sourcebooks else { return Ok(None) };
        let known: Vec<i64> = db.load_sourcebooks().await?.into_iter().map(|b| b.id).collect();
        if books.iter().any(|b| !known.contains(b)) {
            return Err(bad("there is no such sourcebook"));
        }
        Ok(Some(known.into_iter().filter(|b| books.contains(b)).collect()))
    }
}

fn in_use(why: String) -> Error {
    Error(StatusCode::CONFLICT, why)
}

pub async fn add_player(State(app): State<Shared>, _: Gm, Json(w): Json<Wish>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let id = db.add_player(w.name()?.unwrap_or_default()).await?;
    note(&app, GmStep::Player { now: db.player_name(&id).await?, id: id.clone(), was: None }).await?;
    Ok(Json(json!({ "id": id })))
}

async fn player(db: &Db, id: &str) -> Answer<String> {
    db.player_name(id).await?.filter(|_| id != NIL_ID).ok_or_else(not_found)
}

pub async fn change_player(State(app): State<Shared>, _: Gm, Path(id): Path<String>, Json(w): Json<Wish>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let was = player(&db, &id).await?;
    if let Some(name) = w.name()? {
        db.rename_player(&id, name).await?;
    }
    let now = player(&db, &id).await?;
    if was == now {
        return Ok(Json(json!({})));
    }
    note(&app, GmStep::Player { id, was: Some(was), now: Some(now) }).await
}

pub async fn remove_player(State(app): State<Shared>, _: Gm, Path(id): Path<String>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let was = player(&db, &id).await?;
    if db.characters_of_player(&id).await? > 0 {
        return Err(in_use(format!("{was} still has characters: give them to someone else first")));
    }
    let account: Option<String> = sqlx::query_scalar("SELECT id FROM users WHERE player_id = ?1").bind(&id).fetch_optional(&app.accounts).await?;
    if account.is_some() {
        return Err(in_use(format!("someone signs in as {was}: delete the account first, or give it another player")));
    }
    // (a link that would let someone in as nobody)
    sqlx::query("DELETE FROM invites WHERE player_id = ?1").bind(&id).execute(&app.accounts).await?;
    db.delete_player(&id).await?;
    note(&app, GmStep::Player { id, was: Some(was), now: None }).await
}

pub async fn add_party(State(app): State<Shared>, _: Gm, Json(w): Json<Wish>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let books = w.books(&db).await?.unwrap_or_default();
    let id = db.add_party(w.name()?.unwrap_or_default(), &books).await?;
    note(&app, GmStep::Party { now: db.party_card(&id).await?, id: id.clone(), was: None }).await?;
    Ok(Json(json!({ "id": id })))
}

async fn party(db: &Db, id: &str) -> Answer<PartyCard> {
    db.party_card(id).await?.filter(|_| id != NIL_ID).ok_or_else(not_found)
}

pub async fn change_party(State(app): State<Shared>, _: Gm, Path(id): Path<String>, Json(w): Json<Wish>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let was = party(&db, &id).await?;
    let (name, books) = (w.name()?, w.books(&db).await?);
    // (the name first: it may be refused)
    if let Some(name) = name {
        db.rename_party(&id, name).await?;
    }
    if let Some(books) = books {
        db.set_party_sourcebooks(&id, &books).await?;
    }
    let now = party(&db, &id).await?;
    if was == now {
        return Ok(Json(json!({})));
    }
    note(&app, GmStep::Party { id, was: Some(was), now: Some(now) }).await
}

/// With its fights, stores and so on. Its campaigns stay in the desktop app.
pub async fn remove_party(State(app): State<Shared>, _: Gm, Path(id): Path<String>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let was = party(&db, &id).await?;
    if db.characters_in_party(&id).await? > 0 {
        return Err(in_use(format!("{} still has characters: move them to another party first", was.name)));
    }
    db.delete_party(&id).await?;
    db.drop_campaigns_without_party().await?;
    forget_party(&app, &id).await?;
    note(&app, GmStep::Party { id, was: Some(was), now: None }).await
}

async fn forget_party(app: &App, id: &str) -> Answer<()> {
    sqlx::query("DELETE FROM user_parties WHERE party_id = ?1").bind(id).execute(&app.accounts).await?;
    sqlx::query("UPDATE invites SET party_id = NULL WHERE party_id = ?1").bind(id).execute(&app.accounts).await?;
    Ok(())
}
