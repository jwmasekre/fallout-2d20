//! The app in the GM's browser (8.14.0): the desktop app's own pages, for what
//! the server has. Its database is in memory, filled with `Db::gm_data` and
//! what the GM runs; `fallout_net::gm_sync` is the other half. The characters
//! go the same way as a player's (`browser.rs`).

use std::path::PathBuf;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use fallout_db::{Db, PlaceKind};
use fallout_net::web::{SharedAp, SharedDoc, SyncList};
use serde_json::{json, Value};

use crate::browser::Known;
use crate::session::Gm;
use crate::sync::{self, Key};
use crate::{bad, browser, fights, places, scavenging, secrets, shops, Answer, App, Shared};

fn file(app: &App) -> PathBuf {
    app.config.data.join("gm_game.db")
}

/// Which version there is, if this server can use it.
pub async fn have(app: &App) -> Answer<Option<String>> {
    let rev: Option<String> = sqlx::query_scalar("SELECT rev FROM gm_game WHERE db_version = ?1").bind(fallout_db::latest_version()).fetch_optional(&app.accounts).await?;
    // (a restored backup comes without the file)
    Ok(rev.filter(|_| file(app).is_file()))
}

/// From the GM's desktop app.
pub async fn take(State(app): State<Shared>, _: Key, body: Bytes) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let new = app.config.data.join("incoming_gm.db");
    tokio::fs::write(&new, &body).await.map_err(crate::broken)?;
    let done = look_at(&new).await;
    let rev = match done {
        Ok(rev) => rev,
        Err(e) => {
            let _ = tokio::fs::remove_file(&new).await;
            return Err(e);
        }
    };
    tokio::fs::rename(&new, file(&app)).await.map_err(crate::broken)?;
    sqlx::query("INSERT INTO gm_game (id, rev, db_version) VALUES (1, ?1, ?2) ON CONFLICT (id) DO UPDATE SET rev = ?1, db_version = ?2")
        .bind(rev)
        .bind(fallout_db::latest_version())
        .execute(&app.accounts)
        .await?;
    Ok(Json(json!({})))
}

async fn look_at(file: &std::path::Path) -> Answer<String> {
    let no = |_| bad("that isn't a game database");
    let db = Db::open(file).await.map_err(no)?;
    let sound: Result<String, _> = sqlx::query_scalar("PRAGMA quick_check").fetch_one(db.pool()).await;
    let (version, rev) = (db.version().await, db.gm_data_rev().await);
    // one file again, without a log beside it
    let _ = sqlx::query("PRAGMA journal_mode = DELETE").execute(db.pool()).await;
    db.close().await;
    if sound.map_err(|_| bad("that isn't a game database"))? != "ok" {
        return Err(bad("that isn't a game database"));
    }
    if version.map_err(no)? != fallout_db::latest_version() {
        return Err(bad("your app and the server aren't the same version"));
    }
    rev.map_err(no)
}

/// For a GM's browser; until the desktop app has sent it, what players get.
pub async fn game_data(state: State<Shared>, Gm(user): Gm, headers: HeaderMap) -> Answer<Response> {
    let app = state.0.clone();
    let Some(rev) = have(&app).await? else { return browser::game_data(state, user, headers).await };
    let rev = format!("W/\"gm-{rev}\"");
    let about = [(header::ETAG, rev.clone()), (header::CACHE_CONTROL, "private, no-cache".into()), (header::VARY, "cookie".into())];
    if headers.get(header::IF_NONE_MATCH).is_some_and(|h| h.as_bytes() == rev.as_bytes()) {
        return Ok((StatusCode::NOT_MODIFIED, about).into_response());
    }
    let bytes = tokio::fs::read(file(&app)).await.map_err(crate::broken)?;
    Ok((about, [(header::CONTENT_TYPE, "application/octet-stream")], bytes).into_response())
}

/// What there is and which version; `null` when nothing changed since `rev`.
pub async fn list(State(app): State<Shared>, _: Gm, Query(known): Query<Known>) -> Answer<Json<Option<SyncList>>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let mut out = SyncList::default();
    sync::run_by_gm(&app, &db, &mut out).await?;
    out.codex = sqlx::query_scalar("SELECT rev FROM codex").fetch_optional(&app.accounts).await?;
    out.tables = sqlx::query_scalar("SELECT rev FROM gm_tables").fetch_optional(&app.accounts).await?;
    out.models = Some(crate::models::rev(&db).await?);
    out.rev = secrets::hash(&serde_json::to_string(&out).map_err(crate::broken)?)[..22].to_string();
    Ok(Json((out.rev != known.rev).then_some(out)))
}

pub async fn read(app: State<Shared>, _: Gm, Path((kind, id)): Path<(String, String)>) -> Answer<Json<SharedDoc>> {
    let id = Path(id);
    match kind.as_str() {
        "companions" => sync::companion(app, Key, id).await,
        "stores" => sync::store(app, Key, id).await,
        "fights" => sync::fight(app, Key, id).await,
        "settlements" => sync::settlement(app, Key, id).await,
        "factions" => sync::faction(app, Key, id).await,
        "locations" => sync::location(app, Key, id).await,
        "decks" => sync::deck(app, Key, id).await,
        "vehicles" => sync::vehicle(app, Key, id).await,
        "travels" => sync::travel(app, Key, id).await,
        "tests" => sync::test(app, Key, id).await,
        "campaigns" => sync::campaign(app, Key, id).await,
        _ => Err(crate::not_found()),
    }
}

/// Refused when it isn't the version any more that the browser started from.
pub async fn put(app: State<Shared>, _: Gm, Path((kind, id)): Path<(String, String)>, doc: Json<SharedDoc>) -> Answer<Json<Value>> {
    let id = Path(id);
    match kind.as_str() {
        "companions" => sync::put_companion(app, Key, id, doc).await,
        "stores" => sync::put_store(app, Key, id, doc).await,
        "fights" => sync::put_fight(app, Key, id, doc).await,
        "settlements" => sync::put_settlement(app, Key, id, doc).await,
        "factions" => sync::put_faction(app, Key, id, doc).await,
        "locations" => sync::put_location(app, Key, id, doc).await,
        "decks" => sync::put_deck(app, Key, id, doc).await,
        "vehicles" => sync::put_vehicle(app, Key, id, doc).await,
        "travels" => sync::put_travel(app, Key, id, doc).await,
        "tests" => sync::put_test(app, Key, id, doc).await,
        "campaigns" => sync::put_campaign(app, Key, id, doc).await,
        _ => Err(crate::not_found()),
    }
}

pub async fn put_ap(app: State<Shared>, _: Gm, id: Path<String>, ap: Json<SharedAp>) -> Answer<Json<Value>> {
    sync::put_ap(app, Key, id, ap).await
}

/// Unlike the desktop app's: that one still has to hear of it.
pub async fn remove(State(app): State<Shared>, _: Gm, Path((kind, id, rev)): Path<(String, String, String)>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let place = match kind.as_str() {
        "fights" => {
            let there = fights::stored(&app, &id).await?.filter(|t| !t.is_empty()).ok_or_else(crate::not_found)?;
            if sync::fight_rev(&there) != rev {
                return Err(sync::changed());
            }
            sqlx::query("UPDATE fights SET fight = '' WHERE id = ?1").bind(&id).execute(&app.accounts).await?;
            return Ok(Json(json!({})));
        }
        "settlements" => PlaceKind::Settlement,
        "factions" => PlaceKind::Faction,
        "locations" => PlaceKind::Location,
        "stores" => PlaceKind::Store,
        "companions" => PlaceKind::Companion,
        "vehicles" => PlaceKind::Vehicle,
        "travels" => PlaceKind::Travel,
        "tests" => PlaceKind::Test,
        "campaigns" => PlaceKind::Campaign,
        _ => return Err(crate::not_found()),
    };
    match sync::place_rev(&app, &db, place, &id).await? {
        None => return Err(crate::not_found()),
        Some(there) if there == fallout_net::web::DELETED => return Err(crate::not_found()),
        Some(there) if there != rev => return Err(sync::changed()),
        Some(_) => {}
    }
    let party = match place {
        PlaceKind::Settlement => db.settlement(&id).await?.party_id,
        PlaceKind::Faction => db.faction(&id).await?.party_id,
        PlaceKind::Store => db.store(&id).await?.party_id,
        PlaceKind::Companion => db.companion(&id).await?.party_id,
        PlaceKind::Vehicle => db.car(&id).await?.v.party_id,
        PlaceKind::Travel => db.trip(&id).await?.party_id,
        PlaceKind::Test => db.trial(&id).await?.test.party_id,
        PlaceKind::Campaign => db.campaign_outline(&id).await?.campaign.party_id.unwrap_or_default(),
        _ => return scavenging::remove_all(&app, &db, &id).await,
    };
    match place {
        PlaceKind::Settlement => db.delete_settlement(&id).await?,
        PlaceKind::Store => {
            db.delete_store(&id).await?;
            shops::close(&app, &id).await?;
        }
        PlaceKind::Companion => db.drop_party_npc(&id).await?,
        PlaceKind::Vehicle => db.delete_party_vehicle(&id).await?,
        PlaceKind::Travel => db.delete_travel(&id).await?,
        PlaceKind::Test => db.delete_trial(&id).await?,
        PlaceKind::Campaign => db.delete_campaign(&id).await?,
        _ => db.delete_faction(&id).await?,
    }
    places::forget(&app, place, &id, &party).await
}
