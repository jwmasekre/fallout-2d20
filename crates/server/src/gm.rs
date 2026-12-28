//! What a GM does with accounts: invites, resets, keys for their desktop app,
//! and bringing back deleted characters.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use fallout_db::{record_from_sync, NIL_ID};
use fallout_net::web::Named;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::Row;

use crate::accounts::taken;
use crate::characters::some_player;
use crate::session::Gm;
use crate::store::now;
use crate::{bad, not_found, secrets, Answer, App, Error, Shared};

const DAY: i64 = 24 * 60 * 60;

/// A link that works once. The secret is after the `#`, which browsers don't
/// send, so it stays out of logs.
pub async fn make_link(app: &App, kind: &str, role: &str, player: Option<&str>, party: Option<&str>, user: Option<&str>) -> Answer<String> {
    let token = secrets::token();
    let days = if kind == "invite" && role == "player" { 14 } else { 2 };
    sqlx::query("DELETE FROM invites WHERE expires < ?1").bind(now()).execute(&app.accounts).await?;
    sqlx::query(
        "INSERT INTO invites (id, token_hash, kind, role, player_id, party_id, user_id, created, expires) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )
    .bind(fallout_db::new_id())
    .bind(secrets::hash(&token))
    .bind(kind)
    .bind(role)
    .bind(player)
    .bind(party)
    .bind(user)
    .bind(now())
    .bind(now() + days * DAY)
    .execute(&app.accounts)
    .await?;
    Ok(format!("{}/invite#{token}", app.config.origin()))
}

#[derive(Serialize)]
pub struct AccountLine {
    id: String,
    name: String,
    gm: bool,
    disabled: bool,
    google: bool,
    password: bool,
    player_id: Option<String>,
    /// May open the sourcebook PDFs.
    books: bool,
    parties: Vec<String>,
}

#[derive(Serialize)]
pub struct InviteLine {
    id: String,
    reset: bool,
    gm: bool,
    player_id: Option<String>,
    user_id: Option<String>,
    expires: i64,
}

#[derive(Serialize)]
pub struct KeyLine {
    id: String,
    name: String,
    created: i64,
    last_used: Option<i64>,
}

#[derive(Serialize)]
pub struct Overview {
    accounts: Vec<AccountLine>,
    invites: Vec<InviteLine>,
    keys: Vec<KeyLine>,
    players: Vec<Named>,
    parties: Vec<Named>,
}

pub async fn accounts(State(app): State<Shared>, _: Gm) -> Answer<Json<Overview>> {
    let mut accounts = Vec::new();
    for r in sqlx::query("SELECT * FROM users ORDER BY role, username COLLATE NOCASE").fetch_all(&app.accounts).await? {
        let id: String = r.try_get("id")?;
        let email: Option<String> = r.try_get("google_email")?;
        accounts.push(AccountLine {
            name: r.try_get::<Option<String>, _>("username")?.or(email).unwrap_or_default(),
            gm: r.try_get::<String, _>("role")? == "gm",
            disabled: r.try_get("disabled")?,
            books: r.try_get("books")?,
            google: r.try_get::<Option<String>, _>("google_sub")?.is_some(),
            password: r.try_get::<Option<String>, _>("password_hash")?.is_some(),
            player_id: r.try_get("player_id")?,
            parties: sqlx::query_scalar("SELECT party_id FROM user_parties WHERE user_id = ?1").bind(&id).fetch_all(&app.accounts).await?,
            id,
        });
    }
    let mut invites = Vec::new();
    for r in sqlx::query("SELECT * FROM invites WHERE expires > ?1 ORDER BY created").bind(now()).fetch_all(&app.accounts).await? {
        invites.push(InviteLine {
            id: r.try_get("id")?,
            reset: r.try_get::<String, _>("kind")? == "reset",
            gm: r.try_get::<String, _>("role")? == "gm",
            player_id: r.try_get("player_id")?,
            user_id: r.try_get("user_id")?,
            expires: r.try_get("expires")?,
        });
    }
    let mut keys = Vec::new();
    for r in sqlx::query("SELECT * FROM sync_keys ORDER BY created").fetch_all(&app.accounts).await? {
        keys.push(KeyLine { id: r.try_get("id")?, name: r.try_get("name")?, created: r.try_get("created")?, last_used: r.try_get("last_used")? });
    }
    // before the first connection there are none yet
    let (mut players, mut parties) = (Vec::new(), Vec::new());
    if let Ok(db) = app.game().await {
        players = db.load_players().await?.into_iter().filter(|p| p.id != NIL_ID).map(|p| Named { id: p.id, name: p.username }).collect();
        parties = db.load_parties().await?.into_iter().filter(|p| p.id != NIL_ID).map(|p| Named { id: p.id, name: p.name }).collect();
    }
    // (a party that went offline can't be saved with the account again)
    for a in &mut accounts {
        a.parties.retain(|id| parties.iter().any(|p| p.id == *id));
    }
    Ok(Json(Overview { accounts, invites, keys, players, parties }))
}

/// Whose a character can be, "no player" too.
pub async fn players(State(app): State<Shared>, _: Gm) -> Answer<Json<Vec<Named>>> {
    let all = app.game().await?.load_players().await?;
    Ok(Json(all.into_iter().map(|p| Named { id: p.id, name: p.username }).collect()))
}

#[derive(Deserialize)]
pub struct Place {
    player_id: String,
    party_id: String,
}

/// Another player or party for a character (8.6.0). The GM's desktop app takes
/// it over (`fallout_net::web_sync`).
pub async fn place(State(app): State<Shared>, _: Gm, Path(id): Path<String>, Json(p): Json<Place>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    some_player(&db, &p.player_id).await?;
    check_party(&app, &p.party_id).await?;
    db.set_character_owner(&id, &p.player_id, &p.party_id).await?;
    Ok(Json(json!({})))
}

/// What a character has from sourcebooks that a party doesn't use.
pub async fn outside(State(app): State<Shared>, _: Gm, Path((id, party)): Path<(String, String)>) -> Answer<Json<Vec<String>>> {
    let db = app.game().await?;
    check_party(&app, &party).await?;
    Ok(Json(db.outside_books(&db.load_character(&id).await?, &party).await?))
}

/// The player exists, and "no player" isn't one.
async fn check_player(app: &App, id: &str) -> Answer<()> {
    let known = id != NIL_ID && app.game().await?.load_players().await?.iter().any(|p| p.id == id);
    known.then_some(()).ok_or_else(|| bad("there is no such player"))
}

async fn check_party(app: &App, id: &str) -> Answer<()> {
    let known = app.game().await?.load_parties().await?.iter().any(|p| p.id == id);
    known.then_some(()).ok_or_else(|| bad("there is no such party"))
}

#[derive(Deserialize)]
pub struct NewInvite {
    #[serde(default)]
    gm: bool,
    player_id: Option<String>,
    party_id: Option<String>,
}

pub async fn invite(State(app): State<Shared>, _: Gm, Json(i): Json<NewInvite>) -> Answer<Json<Value>> {
    if let Some(player) = &i.player_id {
        check_player(&app, player).await?;
        let has: Option<String> = sqlx::query_scalar("SELECT id FROM users WHERE player_id = ?1").bind(player).fetch_optional(&app.accounts).await?;
        if has.is_some() {
            return Err(Error(StatusCode::CONFLICT, "that player already has an account".into()));
        }
    } else if !i.gm {
        return Err(bad("choose which player it's for"));
    }
    if let Some(party) = &i.party_id {
        check_party(&app, party).await?;
    }
    let role = if i.gm { "gm" } else { "player" };
    let url = make_link(&app, "invite", role, i.player_id.as_deref(), i.party_id.as_deref(), None).await?;
    Ok(Json(json!({ "url": url })))
}

pub async fn cancel_invite(State(app): State<Shared>, _: Gm, Path(id): Path<String>) -> Answer<Json<Value>> {
    sqlx::query("DELETE FROM invites WHERE id = ?1").bind(id).execute(&app.accounts).await?;
    Ok(Json(json!({})))
}

pub async fn reset_link(State(app): State<Shared>, _: Gm, Path(id): Path<String>) -> Answer<Json<Value>> {
    let role: String =
        sqlx::query_scalar("SELECT role FROM users WHERE id = ?1").bind(&id).fetch_optional(&app.accounts).await?.ok_or_else(not_found)?;
    sqlx::query("DELETE FROM invites WHERE user_id = ?1").bind(&id).execute(&app.accounts).await?;
    Ok(Json(json!({ "url": make_link(&app, "reset", &role, None, None, Some(&id)).await? })))
}

#[derive(Deserialize)]
pub struct Change {
    gm: bool,
    disabled: bool,
    player_id: Option<String>,
    /// As it is, when it isn't said.
    books: Option<bool>,
    parties: Vec<String>,
}

/// Never without a GM who can sign in. Inside the change, so two at once can't
/// each remove the other.
async fn keep_a_gm(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>) -> Answer<()> {
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'gm' AND disabled = 0").fetch_one(&mut **tx).await?;
    if left == 0 { Err(bad("there has to be a GM left")) } else { Ok(()) }
}

pub async fn change_account(State(app): State<Shared>, _: Gm, Path(id): Path<String>, Json(c): Json<Change>) -> Answer<Json<Value>> {
    if let Some(player) = &c.player_id {
        check_player(&app, player).await?;
    }
    for party in &c.parties {
        check_party(&app, party).await?;
    }
    let mut tx = app.accounts.begin().await?;
    let done = sqlx::query("UPDATE users SET role = ?1, disabled = ?2, player_id = ?3, books = COALESCE(?5, books) WHERE id = ?4")
        .bind(if c.gm { "gm" } else { "player" })
        .bind(c.disabled)
        .bind(&c.player_id)
        .bind(&id)
        .bind(c.books)
        .execute(&mut *tx)
        .await
        .map_err(taken)?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    keep_a_gm(&mut tx).await?;
    if c.disabled {
        sqlx::query("DELETE FROM sessions WHERE user_id = ?1").bind(&id).execute(&mut *tx).await?;
    }
    sqlx::query("DELETE FROM user_parties WHERE user_id = ?1").bind(&id).execute(&mut *tx).await?;
    for party in &c.parties {
        sqlx::query("INSERT OR IGNORE INTO user_parties (user_id, party_id) VALUES (?1, ?2)").bind(&id).bind(party).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({})))
}

/// Only the account: their characters stay with their player.
pub async fn delete_account(State(app): State<Shared>, _: Gm, Path(id): Path<String>) -> Answer<Json<Value>> {
    let mut tx = app.accounts.begin().await?;
    let done = sqlx::query("DELETE FROM users WHERE id = ?1").bind(&id).execute(&mut *tx).await?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    keep_a_gm(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
pub struct KeyName {
    name: String,
}

/// The key is shown this once.
pub async fn new_key(State(app): State<Shared>, _: Gm, Json(k): Json<KeyName>) -> Answer<Json<Value>> {
    let name = k.name.trim();
    if name.is_empty() || name.len() > 100 {
        return Err(bad("give the key a name, such as the computer it's for"));
    }
    let key = secrets::token();
    sqlx::query("INSERT INTO sync_keys (id, name, key_hash, created) VALUES (?1, ?2, ?3, ?4)")
        .bind(fallout_db::new_id())
        .bind(name)
        .bind(secrets::hash(&key))
        .bind(now())
        .execute(&app.accounts)
        .await?;
    Ok(Json(json!({ "key": key })))
}

pub async fn delete_key(State(app): State<Shared>, _: Gm, Path(id): Path<String>) -> Answer<Json<Value>> {
    sqlx::query("DELETE FROM sync_keys WHERE id = ?1").bind(id).execute(&app.accounts).await?;
    Ok(Json(json!({})))
}

#[derive(Serialize)]
pub struct Deleted {
    id: String,
    name: String,
    author: String,
    deleted: i64,
}

pub async fn deleted(State(app): State<Shared>, _: Gm) -> Answer<Json<Vec<Deleted>>> {
    let rows = sqlx::query("SELECT * FROM deleted_characters ORDER BY deleted DESC").fetch_all(&app.accounts).await?;
    let mut out = Vec::new();
    for r in rows {
        out.push(Deleted { id: r.try_get("character_id")?, name: r.try_get("name")?, author: r.try_get("author")?, deleted: r.try_get("deleted")? });
    }
    Ok(Json(out))
}

pub async fn restore_deleted(State(app): State<Shared>, _: Gm, Path(id): Path<String>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let gone = sqlx::query("SELECT player_id, party_id FROM deleted_characters WHERE character_id = ?1")
        .bind(&id)
        .fetch_optional(&app.accounts)
        .await?
        .ok_or_else(not_found)?;
    let text: String = sqlx::query_scalar("SELECT text FROM character_revisions WHERE character_id = ?1 ORDER BY id DESC LIMIT 1")
        .bind(&id)
        .fetch_optional(&app.accounts)
        .await?
        .ok_or_else(not_found)?;
    // their player or party may be gone too
    let (mut player, mut party): (String, String) = (gone.try_get("player_id")?, gone.try_get("party_id")?);
    if !db.load_players().await?.iter().any(|p| p.id == player) {
        player = NIL_ID.into();
    }
    if !db.load_parties().await?.iter().any(|p| p.id == party) {
        party = NIL_ID.into();
    }
    db.insert_character(&record_from_sync(&text, &id, &player, &party)?).await?;
    sqlx::query("DELETE FROM deleted_characters WHERE character_id = ?1").bind(&id).execute(&app.accounts).await?;
    Ok(Json(json!({})))
}
