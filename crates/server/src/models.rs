//! Vehicle models and mods of the GM's own, and the rules each party plays
//! with, from a browser (8.22.0). As in `items.rs`: what's changed is in the
//! server's game at once, and in `gm_changes` until the desktop app has done the
//! same.

use axum::extract::{Path, State};
use axum::Json;
use fallout_core::vehicle::{Mod, Vehicle};
use fallout_db::{store_rev, Db, GmChange, GmStep, OwnModel};
use fallout_net::web::{ModelEdit, RuleEdit};
use serde_json::{json, Value};

use crate::npcs::uuid_like;
use crate::session::Gm;
use crate::{bad, Answer, App, Shared};

/// What the desktop app doesn't have yet, in order.
pub async fn changes(app: &App) -> Answer<Vec<GmChange>> {
    let rows: Vec<(i64, String)> = sqlx::query_as("SELECT id, change FROM gm_changes ORDER BY id").fetch_all(&app.accounts).await?;
    rows.into_iter().map(|(id, c)| Ok(GmChange { id, step: serde_json::from_str(&c).map_err(crate::broken)? })).collect()
}

/// After something came from the desktop app: what it doesn't have yet, again.
pub async fn once_more(app: &App, db: &Db) -> Answer<()> {
    for c in changes(app).await? {
        // (why something stayed, the desktop app says)
        db.take_gm_change(&c).await?;
    }
    Ok(())
}

pub async fn note(app: &App, step: GmStep) -> Answer<Json<Value>> {
    sqlx::query("INSERT INTO gm_changes (change) VALUES (?1)").bind(serde_json::to_string(&step).map_err(crate::broken)?).execute(&app.accounts).await?;
    crate::items::forget_made(app).await;
    Ok(Json(json!({})))
}

/// Which version of the models there is, for a GM's browser.
pub async fn rev(db: &Db) -> Answer<String> {
    Ok(store_rev(&serde_json::to_string(&db.own_models().await?).map_err(crate::broken)?))
}

pub async fn list(State(app): State<Shared>, _: Gm) -> Answer<Json<Vec<OwnModel>>> {
    Ok(Json(app.game().await?.own_models().await?))
}

pub async fn save(State(app): State<Shared>, _: Gm, Json(e): Json<ModelEdit>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    if !uuid_like(e.model.id()) {
        return Err(bad("a book's can't be changed: copy it first"));
    }
    let was = db.own_model(&e.model).await?;
    db.save_model_over(&e.model, e.was.as_ref()).await?;
    let now = db.own_model(&e.model).await?;
    // (sent twice)
    if was == now {
        return Ok(Json(json!({})));
    }
    note(&app, GmStep::Model { was, now }).await
}

pub async fn remove(State(app): State<Shared>, _: Gm, Path((kind, id)): Path<(String, String)>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let like = match kind.as_str() {
        "vehicle" => OwnModel::Vehicle { id, vehicle: Vehicle::default() },
        "mod" => OwnModel::Mod { id, data: Mod::default() },
        _ => return Err(crate::not_found()),
    };
    let db = app.game().await?;
    let was = db.own_model(&like).await?.ok_or_else(crate::not_found)?;
    db.delete_model(&was).await?;
    note(&app, GmStep::Model { was: Some(was), now: None }).await
}

pub async fn rule(State(app): State<Shared>, _: Gm, Path(party): Path<String>, Json(e): Json<RuleEdit>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    if party == fallout_db::NIL_ID || !db.load_parties().await?.iter().any(|p| p.id == party) {
        return Err(crate::not_found());
    }
    if db.party_rule(&party, e.rule).await? == e.on {
        return Ok(Json(json!({})));
    }
    db.set_party_rule(&party, e.rule, e.on).await?;
    note(&app, GmStep::Rule { party, rule: e.rule, on: e.on }).await
}
