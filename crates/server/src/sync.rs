//! The GM's desktop app: it sends the game data, players and parties, and
//! keeps the characters the same on both sides. It signs in with a key, never
//! with a cookie.

use std::collections::HashSet;

use axum::body::Bytes;
use axum::extract::{FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::http::{header, StatusCode};
use axum::Json;
use fallout_db::{campaign_from_text, campaign_text, car_from_text, car_text, trial_from_text, trial_text, trip_from_text, trip_text, deck_from_text, deck_text, location_from_text, location_text, outer_first, faction_from_text, faction_text, fight_from_text, town_from_text, town_text, PlaceKind, record_from_sync, store_from_text, store_rev, store_text, companion_from_text, companion_text, sync_text, Db, DbError, NpcRole, NIL_ID};
use fallout_net::web::{ItemAnswer, CharacterDoc, Owners, Placed, Save, Saved, ServerInfo, SharedAp, SharedDoc, SyncLine, SyncList, DELETED};
use serde_json::{json, Value};
use sqlx::Row;

use crate::store::now;
use crate::{bad, characters, fights, items, merge, npcs, secrets, shops, store, Answer, App, Error, Shared};

/// How the GM's changes from the desktop are signed.
const AUTHOR: &str = "the GM's app";

pub struct Key;

impl FromRequestParts<Shared> for Key {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Key, Error> {
        let sent = parts.headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer "));
        let known = match sent {
            Some(key) => {
                sqlx::query("UPDATE sync_keys SET last_used = ?1 WHERE key_hash = ?2")
                    .bind(now())
                    .bind(secrets::hash(key.trim()))
                    .execute(&app.accounts)
                    .await?
                    .rows_affected()
                    > 0
            }
            None => false,
        };
        known.then_some(Key).ok_or_else(|| Error(StatusCode::UNAUTHORIZED, "the server doesn't know that key".into()))
    }
}

pub async fn info(State(app): State<Shared>, _: Key) -> Answer<Json<ServerInfo>> {
    let game = app.game.read().await.clone();
    let (db_version, game_rev) = match game {
        Some(db) => (db.version().await?, Some(db.game_data_rev().await?)),
        None => (fallout_db::latest_version(), None),
    };
    Ok(Json(ServerInfo { version: env!("CARGO_PKG_VERSION").into(), db_version, game_rev, gm_rev: crate::gm_app::have(&app).await?, item_changes: items::changes(&app).await?, npc_changes: npcs::changes(&app).await?, table_changes: crate::tables::changes(&app).await?, gm_changes: crate::models::changes(&app).await? }))
}

/// The game data, made by `Db::game_data`. The first becomes the server's
/// database.
pub async fn game(State(app): State<Shared>, _: Key, body: Bytes) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let file = app.config.data.join("incoming.db");
    tokio::fs::write(&file, &body).await.map_err(crate::broken)?;
    let done = take(&app, &file).await;
    let _ = tokio::fs::remove_file(&file).await;
    done?;
    items::once_more(&app).await?;
    crate::models::once_more(&app, &app.game().await?).await?;
    items::forget_made(&app).await;
    Ok(Json(json!({})))
}

async fn take(app: &App, file: &std::path::Path) -> Answer<()> {
    let incoming = Db::open(file).await.map_err(|_| bad("that isn't a game database"))?;
    let sound: Result<String, _> = sqlx::query_scalar("PRAGMA quick_check").fetch_one(incoming.pool()).await;
    let version = incoming.version().await.unwrap_or(0);
    // one file again, without a log beside it
    let _ = sqlx::query("PRAGMA journal_mode = DELETE").execute(incoming.pool()).await;
    let characters = incoming.list_characters().await.map(|c| c.len()).unwrap_or(1);
    incoming.close().await;
    if sound.map_err(|_| bad("that isn't a game database"))? != "ok" || characters > 0 {
        return Err(bad("that isn't the game data by itself"));
    }
    if version != fallout_db::latest_version() {
        return Err(bad("your app and the server aren't the same version"));
    }
    let mut game = app.game.write().await;
    match game.as_ref() {
        Some(db) => db.take_game_data(file).await?,
        None => {
            let path = store::game_path(&app.config.data);
            tokio::fs::rename(file, &path).await.map_err(crate::broken)?;
            // (no need to update it: it's the same version)
            *game = Some(Db::open(path).await?);
        }
    }
    Ok(())
}

pub async fn owners(State(app): State<Shared>, _: Key, Json(o): Json<Owners>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let accounts: HashSet<String> = sqlx::query_scalar("SELECT player_id FROM users WHERE player_id IS NOT NULL").fetch_all(&app.accounts).await?.into_iter().collect();
    for p in o.players.iter().filter(|p| p.id != NIL_ID) {
        db.put_player(&p.id, &p.name).await?;
    }
    for p in o.parties.iter().filter(|p| p.id != NIL_ID) {
        db.put_party(&p.id, &p.name, &p.sourcebooks, p.specific_junk, p.parched).await?;
    }
    // (the rules, and players and parties, when the desktop app hasn't heard of them)
    crate::models::once_more(&app, &db).await?;
    let waiting = crate::models::changes(&app).await?;
    let new: HashSet<&str> = waiting.iter().filter_map(|c| c.step.makes()).collect();
    let mut tx = db.pool().begin().await?;
    // the ones that are gone, once nothing uses them
    let used: Vec<(String, String)> = sqlx::query_as("SELECT player_id, party_id FROM characters").fetch_all(&mut *tx).await?;
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM players").fetch_all(&mut *tx).await?;
    for id in ids {
        if id != NIL_ID && !new.contains(id.as_str()) && !o.players.iter().any(|p| p.id == id) && !used.iter().any(|(p, _)| *p == id) && !accounts.contains(&id) {
            sqlx::query("DELETE FROM players WHERE id = ?1").bind(id).execute(&mut *tx).await?;
        }
    }
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM parties").fetch_all(&mut *tx).await?;
    for id in ids {
        if id != NIL_ID && !new.contains(id.as_str()) && !o.parties.iter().any(|p| p.id == id) && !used.iter().any(|(_, p)| *p == id) {
            sqlx::query("DELETE FROM party_sourcebooks WHERE party_id = ?1").bind(&id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM parties WHERE id = ?1").bind(&id).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    // (what was written for a party that's gone; the GM still has it)
    db.drop_campaigns_without_party().await?;
    Ok(Json(json!({})))
}

async fn seen(app: &App, id: &str) -> Answer<()> {
    sqlx::query("INSERT OR IGNORE INTO seen_characters (character_id) VALUES (?1)").bind(id).execute(&app.accounts).await?;
    Ok(())
}

pub async fn list(State(app): State<Shared>, _: Key) -> Answer<Json<SyncList>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let known: HashSet<String> = sqlx::query_scalar("SELECT character_id FROM seen_characters").fetch_all(&app.accounts).await?.into_iter().collect();
    let mut out = SyncList::default();
    for c in db.list_characters().await? {
        // the version on top is what's stored, as long as every change goes
        // through `characters`
        let top: Option<String> = sqlx::query_scalar("SELECT rev FROM character_revisions WHERE character_id = ?1 ORDER BY id DESC LIMIT 1")
            .bind(&c.id)
            .fetch_optional(&app.accounts)
            .await?;
        let rev = match top {
            Some(rev) => rev,
            None => characters::note_version(&app, &c.id, &sync_text(&db.load_character(&c.id).await?), "the server", true).await?,
        };
        out.characters.push(SyncLine { seen: known.contains(&c.id), id: c.id, name: c.name, player_id: c.player_id, party_id: c.party_id, rev });
    }
    for r in sqlx::query("SELECT character_id, author FROM deleted_characters").fetch_all(&app.accounts).await? {
        out.deleted.push((r.try_get("character_id")?, r.try_get("author")?));
    }
    for p in db.load_parties().await? {
        if p.id == NIL_ID {
            stores_and_npcs(&db, &p.id, &mut out).await?;
        }
    }
    run_by_gm(&app, &db, &mut out).await?;
    out.tables = sqlx::query_scalar("SELECT rev FROM gm_tables").fetch_optional(&app.accounts).await?;
    out.codex = sqlx::query_scalar("SELECT rev FROM codex").fetch_optional(&app.accounts).await?;
    out.requests = db.waiting_item_requests().await?;
    out.changes = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM item_changes) OR EXISTS (SELECT 1 FROM npc_changes) OR EXISTS (SELECT 1 FROM table_changes) OR EXISTS (SELECT 1 FROM gm_changes)").fetch_one(&app.accounts).await?;
    out.trades = shops::pending(&app, &db).await?.into_iter().map(|(t, _)| t).collect();
    Ok(Json(out))
}

async fn stores_and_npcs(db: &Db, party: &str, out: &mut SyncList) -> Answer<()> {
    out.stores.extend(db.stores(party).await?.iter().map(|s| (s.id.clone(), party.to_string(), store_rev(&store_text(s)))));
    for n in db.party_npcs(party).await? {
        let text = companion_text(&db.fellow(&n.id).await?);
        out.companions.push((n.id, party.to_string(), store_rev(&text)));
    }
    Ok(())
}

/// Of each party, what the GM runs, and which version: for the desktop app, and
/// for the app in a browser.
pub async fn run_by_gm(app: &App, db: &Db, out: &mut SyncList) -> Answer<()> {
    for p in db.load_parties().await?.iter().filter(|p| p.id != NIL_ID) {
        out.ap.push((p.id.clone(), db.load_party_ap(&p.id).await?));
        stores_and_npcs(db, &p.id, out).await?;
        for v in db.party_vehicles(&p.id).await? {
            let text = car_text(&db.car(&v.id).await?);
            out.vehicles.push((v.id, p.id.clone(), store_rev(&text)));
        }
        for id in db.trip_ids(&p.id).await? {
            let text = trip_text(&db.trip(&id).await?);
            out.travels.push((id, p.id.clone(), store_rev(&text)));
        }
        for id in db.trial_ids(&p.id).await? {
            let text = trial_text(&db.trial(&id).await?);
            out.tests.push((id, p.id.clone(), store_rev(&text)));
        }
        for id in db.campaign_ids(&p.id).await? {
            let text = campaign_text(&db.campaign_outline(&id).await?);
            out.campaigns.push((id, p.id.clone(), store_rev(&text)));
        }
        for s in db.settlements(&p.id).await? {
            let text = town_text(&db.town(&s.id).await?);
            out.settlements.push((s.id, p.id.clone(), store_rev(&text)));
        }
        // (each after the one it's inside)
        out.locations.extend(outer_first(db.locations(&p.id).await?).iter().map(|l| (l.id.clone(), p.id.clone(), store_rev(&location_text(l)))));
        out.decks.extend(db.used_deck(&p.id).await?.map(|d| (p.id.clone(), p.id.clone(), store_rev(&deck_text(&d)))));
        out.factions.extend(db.factions(&p.id).await?.iter().map(|f| (f.id.clone(), p.id.clone(), store_rev(&faction_text(f)))));
    }
    for (id, party, kind) in sqlx::query_as::<_, (String, String, String)>("SELECT id, party_id, kind FROM deleted_places ORDER BY rowid").fetch_all(&app.accounts).await? {
        let list = match kind.as_str() {
            "faction" => &mut out.factions,
            "location" => &mut out.locations,
            "store" => &mut out.stores,
            "companion" => &mut out.companions,
            "vehicle" => &mut out.vehicles,
            "travel" => &mut out.travels,
            "test" => &mut out.tests,
            "campaign" => &mut out.campaigns,
            _ => &mut out.settlements,
        };
        list.push((id, party, DELETED.into()));
    }
    for (id, party, fight) in sqlx::query_as::<_, (String, String, String)>("SELECT id, party_id, fight FROM fights ORDER BY id").fetch_all(&app.accounts).await? {
        out.fights.push((id, party, fight_rev(&fight)));
    }
    Ok(())
}

pub async fn read(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<CharacterDoc>> {
    let r = app.game().await?.load_character(&id).await?;
    let text = sync_text(&r);
    seen(&app, &id).await?;
    Ok(Json(CharacterDoc { id, player_id: r.player_id, party_id: r.party_id, rev: merge::rev(&text), text }))
}

pub async fn save(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(s): Json<Save>) -> Answer<Json<Saved>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let current = db.load_character(&id).await?;
    let saved = characters::store(&app, &db, &current, &s.text, &s.base_rev, AUTHOR, true).await?;
    seen(&app, &id).await?;
    Ok(Json(saved))
}

/// A new character (also one that was deleted here before), or a move.
pub async fn place(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(p): Json<Placed>) -> Answer<Json<Saved>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let there = db.list_characters().await?.into_iter().any(|c| c.id == id);
    match (there, &p.text) {
        (true, None) => db.set_character_owner(&id, &p.player_id, &p.party_id).await?,
        (false, Some(text)) => {
            let record = record_from_sync(text, &id, &p.player_id, &p.party_id)?;
            characters::write(db.insert_character(&record).await)?;
            sqlx::query("DELETE FROM deleted_characters WHERE character_id = ?1").bind(&id).execute(&app.accounts).await?;
        }
        (true, Some(_)) => return Err(Error(StatusCode::CONFLICT, "the server has that character already".into())),
        (false, None) => return Err(crate::not_found()),
    }
    let after = sync_text(&db.load_character(&id).await?);
    let rev = characters::note_version(&app, &id, &after, AUTHOR, true).await?;
    seen(&app, &id).await?;
    Ok(Json(Saved { text: p.text.filter(|t| merge::rev(t) != rev).map(|_| after), rev, kept_theirs: Vec::new() }))
}

pub async fn remove(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let r = db.load_character(&id).await?;
    characters::delete(&app, &db, &r, AUTHOR).await?;
    Ok(Json(json!({})))
}

// ------------------------------------------------------------ stores (8.7.0)

async fn has_party(db: &Db, id: &str) -> Answer<bool> {
    Ok(id != NIL_ID && db.load_parties().await?.iter().any(|p| p.id == id))
}

pub fn changed() -> Error {
    Error(StatusCode::CONFLICT, "it changed in the meantime".into())
}

pub async fn store(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<SharedDoc>> {
    read_place(&app, PlaceKind::Store, &id).await
}

/// The GM's store, unless something was traded here that it doesn't have yet.
pub async fn put_store(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(s): Json<SharedDoc>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let mut new = store_from_text(&s.text)?;
    may_put(&app, &db, PlaceKind::Store, &id, (&new.id, &new.party_id), &s.base_rev).await?;
    // (a stockpile or a trunk goes with what it's of)
    let there = db.store(&id).await.ok();
    if there.is_some() && !db.stores(&new.party_id).await?.iter().any(|t| t.id == id) {
        return Err(bad("that isn't a store"));
    }
    new.rev = there.map_or(0, |t| t.rev);
    db.save_store(&new).await?;
    if !new.visible {
        shops::close(&app, &id).await?;
    }
    Ok(Json(json!({})))
}

pub async fn remove_store(State(app): State<Shared>, _: Key, Path((id, rev)): Path<(String, String)>) -> Answer<Json<Value>> {
    remove_place(&app, PlaceKind::Store, &id, &rev).await
}

/// The GM's answer, from the desktop app.
pub async fn trade(State(app): State<Shared>, _: Key, Path(id): Path<i64>, Json(d): Json<shops::Decision>) -> Answer<Json<Value>> {
    shops::decide(&app, id, &d, AUTHOR).await?;
    Ok(Json(json!({})))
}

/// The GM's answer to an item a player made (8.17.0).
pub async fn item_request(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(a): Json<ItemAnswer>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    app.game().await?.answer_item_request(&id, a.approved.as_ref(), &a.words).await?;
    Ok(Json(json!({})))
}

/// And these to tables (8.21.0).
pub async fn have_tables(State(app): State<Shared>, _: Key, Json(ids): Json<Vec<i64>>) -> Answer<Json<Value>> {
    for id in ids {
        sqlx::query("DELETE FROM table_changes WHERE id = ?1").bind(id).execute(&app.accounts).await?;
    }
    Ok(Json(json!({})))
}

/// And these to vehicle models and the parties' rules (8.22.0).
pub async fn have_gm_changes(State(app): State<Shared>, _: Key, Json(ids): Json<Vec<i64>>) -> Answer<Json<Value>> {
    for id in ids {
        sqlx::query("DELETE FROM gm_changes WHERE id = ?1").bind(id).execute(&app.accounts).await?;
    }
    Ok(Json(json!({})))
}

/// And these to NPCs (8.20.0).
pub async fn have_npcs(State(app): State<Shared>, _: Key, Json(ids): Json<Vec<i64>>) -> Answer<Json<Value>> {
    for id in ids {
        sqlx::query("DELETE FROM npc_changes WHERE id = ?1").bind(id).execute(&app.accounts).await?;
    }
    Ok(Json(json!({})))
}

/// The desktop app has these changes to items now (8.19.0).
pub async fn have_items(State(app): State<Shared>, _: Key, Json(ids): Json<Vec<i64>>) -> Answer<Json<Value>> {
    for id in ids {
        sqlx::query("DELETE FROM item_changes WHERE id = ?1").bind(id).execute(&app.accounts).await?;
    }
    Ok(Json(json!({})))
}

// --------------------------------------------- companions and vehicles (8.8.0)

pub async fn companion(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<SharedDoc>> {
    read_place(&app, PlaceKind::Companion, &id).await
}

/// The GM's companion, unless its player changed something here that the GM's
/// app doesn't have yet.
pub async fn put_companion(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(s): Json<SharedDoc>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let new = companion_from_text(&s.text)?;
    let n = &new.npc;
    let members = db.party_members(&n.party_id).await?;
    let here = |id: &String| members.iter().any(|m| m.id == *id);
    // (one for the GM's fights (8.11.0) follows nobody)
    if if n.role == NpcRole::Npc { n.owner_id.is_some() } else { !n.owner_id.as_ref().is_some_and(here) } {
        return Err(bad("the server doesn't have the character it follows"));
    }
    may_put(&app, &db, PlaceKind::Companion, &id, (&n.id, &n.party_id), &s.base_rev).await?;
    db.put_fellow(&new).await?;
    Ok(Json(json!({})))
}

pub async fn remove_companion(State(app): State<Shared>, _: Key, Path((id, rev)): Path<(String, String)>) -> Answer<Json<Value>> {
    remove_place(&app, PlaceKind::Companion, &id, &rev).await
}

/// The party's action points, unless they changed here just now (8.10.0).
pub async fn put_ap(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(a): Json<SharedAp>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    if id == NIL_ID {
        return Err(bad("the server doesn't have that party"));
    }
    if db.load_party_ap(&id).await? != a.was {
        return Err(changed());
    }
    db.set_party_ap(&id, a.now.0, a.now.1).await?;
    Ok(Json(json!({})))
}

// --------------------------------------------------------------- fights (8.11.0)

pub fn fight_rev(text: &str) -> String {
    if text.is_empty() { DELETED.into() } else { store_rev(text) }
}

pub async fn fight(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<SharedDoc>> {
    let text = fights::stored(&app, &id).await?.filter(|t| !t.is_empty()).ok_or_else(crate::not_found)?;
    Ok(Json(SharedDoc { base_rev: Some(store_rev(&text)), text }))
}

pub async fn put_fight(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(s): Json<SharedDoc>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let new = fight_from_text(&s.text)?;
    if new.enc.id != id {
        return Err(bad("that's another fight"));
    }
    if !has_party(&app.game().await?, &new.enc.party_id).await? {
        return Err(bad("the server doesn't have that party"));
    }
    if fights::stored(&app, &id).await?.map(|t| fight_rev(&t)) != s.base_rev {
        return Err(changed());
    }
    fights::store(&app, &new).await?;
    Ok(Json(json!({})))
}

/// Deleted in the GM's app, or it knows that it was here.
pub async fn remove_fight(State(app): State<Shared>, _: Key, Path((id, rev)): Path<(String, String)>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let there = fights::stored(&app, &id).await?.ok_or_else(crate::not_found)?;
    if fight_rev(&there) != rev {
        return Err(changed());
    }
    sqlx::query("DELETE FROM fights WHERE id = ?1").bind(&id).execute(&app.accounts).await?;
    Ok(Json(json!({})))
}

// ------------------------------------------- settlements and factions (8.12.0)

/// The text of one, if it's there.
async fn place_text(db: &Db, kind: PlaceKind, id: &str) -> Answer<Option<String>> {
    let text = match kind {
        PlaceKind::Settlement => db.town(id).await.map(|t| town_text(&t)),
        PlaceKind::Faction => db.faction(id).await.map(|f| faction_text(&f)),
        PlaceKind::Location => db.location(id).await.map(|l| location_text(&l)),
        PlaceKind::Deck => return Ok(db.used_deck(id).await?.map(|d| deck_text(&d))),
        PlaceKind::Store => db.store(id).await.map(|s| store_text(&s)),
        PlaceKind::Companion => db.fellow(id).await.map(|f| companion_text(&f)),
        PlaceKind::Vehicle => db.car(id).await.map(|c| car_text(&c)),
        PlaceKind::Travel => db.trip(id).await.map(|t| trip_text(&t)),
        PlaceKind::Test => db.trial(id).await.map(|t| trial_text(&t)),
        PlaceKind::Campaign => db.campaign_outline(id).await.map(|o| campaign_text(&o)),
    };
    match text {
        Ok(t) => Ok(Some(t)),
        Err(DbError::NotFound(_)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Which version there is; `DELETED` for one that was deleted here.
pub async fn place_rev(app: &App, db: &Db, kind: PlaceKind, id: &str) -> Answer<Option<String>> {
    if let Some(text) = place_text(db, kind, id).await? {
        return Ok(Some(store_rev(&text)));
    }
    let gone: Option<String> = sqlx::query_scalar("SELECT id FROM deleted_places WHERE id = ?1").bind(id).fetch_optional(&app.accounts).await?;
    Ok(gone.map(|_| DELETED.into()))
}

async fn read_place(app: &App, kind: PlaceKind, id: &str) -> Answer<Json<SharedDoc>> {
    let text = place_text(&app.game().await?, kind, id).await?.ok_or_else(crate::not_found)?;
    Ok(Json(SharedDoc { base_rev: Some(store_rev(&text)), text }))
}

/// Before one is written: the same version still, and a party that's here.
async fn may_put(app: &App, db: &Db, kind: PlaceKind, id: &str, new: (&str, &str), base: &Option<String>) -> Answer<()> {
    if new.0 != id {
        return Err(bad("that's another one"));
    }
    if !has_party(db, new.1).await? {
        return Err(bad("the server doesn't have that party"));
    }
    if place_rev(app, db, kind, id).await? != *base {
        return Err(changed());
    }
    sqlx::query("DELETE FROM deleted_places WHERE id = ?1").bind(id).execute(&app.accounts).await?;
    Ok(())
}

/// Deleted in the GM's app, or it knows that it was here.
async fn remove_place(app: &App, kind: PlaceKind, id: &str, rev: &str) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    if place_rev(app, &db, kind, id).await?.ok_or_else(crate::not_found)? != rev {
        return Err(changed());
    }
    sqlx::query("DELETE FROM deleted_places WHERE id = ?1").bind(id).execute(&app.accounts).await?;
    match kind {
        PlaceKind::Settlement => db.delete_settlement(id).await?,
        PlaceKind::Faction => db.delete_faction(id).await?,
        PlaceKind::Location => db.delete_location_only(id).await?,
        PlaceKind::Deck => db.drop_deck(id).await?,
        PlaceKind::Store => {
            db.delete_store(id).await?;
            shops::close(app, id).await?;
        }
        // (a dog keeps its armor: it may only leave the web)
        PlaceKind::Companion => db.drop_party_npc(id).await?,
        PlaceKind::Vehicle => db.delete_party_vehicle(id).await?,
        PlaceKind::Travel => db.delete_travel(id).await?,
        PlaceKind::Test => db.delete_trial(id).await?,
        PlaceKind::Campaign => db.delete_campaign(id).await?,
    }
    Ok(Json(json!({})))
}

pub async fn settlement(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<SharedDoc>> {
    read_place(&app, PlaceKind::Settlement, &id).await
}

pub async fn put_settlement(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(s): Json<SharedDoc>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let mut new = town_from_text(&s.text)?;
    may_put(&app, &db, PlaceKind::Settlement, &id, (&new.s.id, &new.s.party_id), &s.base_rev).await?;
    new.stock.rev = db.town(&id).await.map_or(0, |t| t.stock.rev);
    db.save_town(&new).await?;
    Ok(Json(json!({})))
}

pub async fn remove_settlement(State(app): State<Shared>, _: Key, Path((id, rev)): Path<(String, String)>) -> Answer<Json<Value>> {
    remove_place(&app, PlaceKind::Settlement, &id, &rev).await
}

pub async fn faction(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<SharedDoc>> {
    read_place(&app, PlaceKind::Faction, &id).await
}

pub async fn put_faction(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(s): Json<SharedDoc>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let new = faction_from_text(&s.text)?;
    may_put(&app, &db, PlaceKind::Faction, &id, (&new.id, &new.party_id), &s.base_rev).await?;
    db.save_faction(&new).await?;
    Ok(Json(json!({})))
}

pub async fn remove_faction(State(app): State<Shared>, _: Key, Path((id, rev)): Path<(String, String)>) -> Answer<Json<Value>> {
    remove_place(&app, PlaceKind::Faction, &id, &rev).await
}

pub async fn location(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<SharedDoc>> {
    read_place(&app, PlaceKind::Location, &id).await
}

pub async fn put_location(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(s): Json<SharedDoc>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let mut new = location_from_text(&s.text)?;
    may_put(&app, &db, PlaceKind::Location, &id, (&new.id, new.party_id.as_deref().unwrap_or_default()), &s.base_rev).await?;
    if let Some(outer) = &new.parent {
        if place_text(&db, PlaceKind::Location, outer).await?.is_none() {
            // deleted here, but not what was inside it: that's by itself now
            if place_rev(&app, &db, PlaceKind::Location, outer).await?.is_none() {
                return Err(bad("the server doesn't have the place it's inside yet"));
            }
            new.parent = None;
        }
    }
    db.save_location(&new).await?;
    Ok(Json(json!({})))
}

pub async fn remove_location(State(app): State<Shared>, _: Key, Path((id, rev)): Path<(String, String)>) -> Answer<Json<Value>> {
    remove_place(&app, PlaceKind::Location, &id, &rev).await
}

/// By the party's id.
pub async fn deck(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<SharedDoc>> {
    read_place(&app, PlaceKind::Deck, &id).await
}

pub async fn put_deck(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(s): Json<SharedDoc>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let new = deck_from_text(&s.text)?;
    may_put(&app, &db, PlaceKind::Deck, &id, (&new.party_id, &new.party_id), &s.base_rev).await?;
    db.set_deck_out(&id, &new.out).await?;
    Ok(Json(json!({})))
}

pub async fn remove_deck(State(app): State<Shared>, _: Key, Path((id, rev)): Path<(String, String)>) -> Answer<Json<Value>> {
    remove_place(&app, PlaceKind::Deck, &id, &rev).await
}

// --------------------------------------------------------- on the road (8.18.0)

pub async fn vehicle(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<SharedDoc>> {
    read_place(&app, PlaceKind::Vehicle, &id).await
}

pub async fn put_vehicle(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(s): Json<SharedDoc>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let mut new = car_from_text(&s.text)?;
    if let Some(owner) = &new.v.owner_id {
        if !db.party_members(&new.v.party_id).await?.iter().any(|m| m.id == *owner) {
            return Err(bad("the server doesn't have the character it belongs to"));
        }
    }
    may_put(&app, &db, PlaceKind::Vehicle, &id, (&new.v.id, &new.v.party_id), &s.base_rev).await?;
    new.trunk.rev = db.car(&id).await.map_or(0, |c| c.trunk.rev);
    db.save_car(&new).await?;
    Ok(Json(json!({})))
}

pub async fn remove_vehicle(State(app): State<Shared>, _: Key, Path((id, rev)): Path<(String, String)>) -> Answer<Json<Value>> {
    remove_place(&app, PlaceKind::Vehicle, &id, &rev).await
}

/// A journey or a camp.
pub async fn travel(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<SharedDoc>> {
    read_place(&app, PlaceKind::Travel, &id).await
}

pub async fn put_travel(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(s): Json<SharedDoc>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let new = trip_from_text(&s.text)?;
    may_put(&app, &db, PlaceKind::Travel, &id, (&new.id, &new.party_id), &s.base_rev).await?;
    db.save_trip(&new).await?;
    Ok(Json(json!({})))
}

pub async fn remove_travel(State(app): State<Shared>, _: Key, Path((id, rev)): Path<(String, String)>) -> Answer<Json<Value>> {
    remove_place(&app, PlaceKind::Travel, &id, &rev).await
}

/// An extended test.
pub async fn test(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<SharedDoc>> {
    read_place(&app, PlaceKind::Test, &id).await
}

pub async fn put_test(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(s): Json<SharedDoc>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let new = trial_from_text(&s.text)?;
    may_put(&app, &db, PlaceKind::Test, &id, (&new.test.uid, &new.test.party_id), &s.base_rev).await?;
    db.save_trial(&new).await?;
    Ok(Json(json!({})))
}

pub async fn remove_test(State(app): State<Shared>, _: Key, Path((id, rev)): Path<(String, String)>) -> Answer<Json<Value>> {
    remove_place(&app, PlaceKind::Test, &id, &rev).await
}

/// What the GM's pages roll on: for those only.
pub async fn tables(State(app): State<Shared>, _: Key, text: String) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    crate::tables::take(&app, text).await?;
    Ok(Json(json!({})))
}

/// The NPCs of the codex, for the GM's pages only.
pub async fn codex(State(app): State<Shared>, _: Key, text: String) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    npcs::take(&app, text).await?;
    Ok(Json(json!({})))
}

// ------------------------------------------------- campaigns being written (8.23.0)

/// Only ever for the GM: players don't hear that there is one.
pub async fn campaign(State(app): State<Shared>, _: Key, Path(id): Path<String>) -> Answer<Json<SharedDoc>> {
    read_place(&app, PlaceKind::Campaign, &id).await
}

pub async fn put_campaign(State(app): State<Shared>, _: Key, Path(id): Path<String>, Json(s): Json<SharedDoc>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let new = campaign_from_text(&s.text)?;
    may_put(&app, &db, PlaceKind::Campaign, &id, (&new.campaign.id, new.campaign.party_id.as_deref().unwrap_or_default()), &s.base_rev).await?;
    db.put_campaign(&new).await?;
    Ok(Json(json!({})))
}

pub async fn remove_campaign(State(app): State<Shared>, _: Key, Path((id, rev)): Path<(String, String)>) -> Answer<Json<Value>> {
    remove_place(&app, PlaceKind::Campaign, &id, &rev).await
}
