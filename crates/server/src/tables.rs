//! The GM's own loot and encounter tables, from a browser (8.21.0), as
//! `npcs.rs` for the codex: what's changed is in `gm_tables` at once, and in
//! `table_changes` until the desktop app has done the same.

use axum::extract::{Path, State};
use axum::Json;
use fallout_core::encounter_tables::EncounterTable;
use fallout_core::loot::LootTable;
use fallout_db::{store_rev, GmTables, OwnTable, TableChange};
use fallout_net::web::TableEdit;
use serde_json::{json, Value};

use crate::npcs::uuid_like;
use crate::session::Gm;
use crate::{bad, Answer, App, Shared};

/// What the desktop app doesn't have yet, in order.
pub async fn changes(app: &App) -> Answer<Vec<TableChange>> {
    let rows: Vec<(i64, String)> = sqlx::query_as("SELECT id, change FROM table_changes ORDER BY id").fetch_all(&app.accounts).await?;
    rows.into_iter().map(|(id, c)| Ok(TableChange { id, ..serde_json::from_str(&c).map_err(crate::broken)? })).collect()
}

/// None until the desktop app has sent them.
pub async fn all(app: &App) -> Answer<Option<GmTables>> {
    let text: Option<String> = sqlx::query_scalar("SELECT tables FROM gm_tables").fetch_optional(&app.accounts).await?;
    text.map(|t| serde_json::from_str(&t).map_err(crate::broken)).transpose()
}

async fn keep(app: &App, text: &str) -> Answer<()> {
    sqlx::query("INSERT INTO gm_tables (id, rev, tables) VALUES (1, ?1, ?2) ON CONFLICT (id) DO UPDATE SET rev = ?1, tables = ?2").bind(store_rev(text)).bind(text).execute(&app.accounts).await?;
    Ok(())
}

/// From the desktop app, and on top what it doesn't have yet.
pub async fn take(app: &App, text: String) -> Answer<()> {
    let mut tables: GmTables = serde_json::from_str(&text).map_err(|_| bad("those aren't tables to roll on"))?;
    let changes = changes(app).await?;
    if changes.is_empty() {
        return keep(app, &text).await;
    }
    changes.iter().for_each(|c| tables.apply(c));
    keep(app, &serde_json::to_string(&tables).map_err(crate::broken)?).await
}

/// The GM's own, for the app in their browser.
pub async fn list(State(app): State<Shared>, _: Gm) -> Answer<Json<Vec<OwnTable>>> {
    Ok(Json(all(&app).await?.unwrap_or_default().every_own()))
}

async fn there(app: &App) -> Answer<GmTables> {
    all(app).await?.ok_or_else(|| bad("the server doesn't have the tables yet: connect your desktop app first"))
}

async fn change(app: &App, tables: &GmTables, step: TableChange) -> Answer<Json<Value>> {
    sqlx::query("INSERT INTO table_changes (change) VALUES (?1)").bind(serde_json::to_string(&step).map_err(crate::broken)?).execute(&app.accounts).await?;
    keep(app, &serde_json::to_string(tables).map_err(crate::broken)?).await?;
    Ok(Json(json!({})))
}

pub async fn save(State(app): State<Shared>, _: Gm, Json(e): Json<TableEdit>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let mut tables = there(&app).await?;
    let was = tables.own(&e.table);
    if was.as_ref().is_some_and(|w| !w.is_own()) || !uuid_like(e.table.id()) {
        return Err(bad("a book's table can't be changed: copy it first"));
    }
    let now = match (&was, &e.was) {
        // (theirs counts, over what's here)
        (Some(here), Some(opened)) => e.table.over(opened, here),
        _ => e.table,
    };
    let now = now.tidy();
    if let Some(why) = now.problem() {
        return Err(bad(why));
    }
    // (sent twice)
    if was.as_ref() == Some(&now) {
        return Ok(Json(json!({})));
    }
    tables.put(now.clone());
    change(&app, &tables, TableChange { id: 0, was, now: Some(now) }).await
}

pub async fn remove(State(app): State<Shared>, _: Gm, Path((kind, id)): Path<(String, String)>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let like = match kind.as_str() {
        "loot" => OwnTable::Loot(LootTable { id, ..Default::default() }),
        "encounters" => OwnTable::Encounters(EncounterTable { id, ..Default::default() }),
        _ => return Err(crate::not_found()),
    };
    let mut tables = there(&app).await?;
    let Some(was) = tables.own(&like).filter(OwnTable::is_own) else { return Err(crate::not_found()) };
    let mut users = tables.users(&was);
    if let OwnTable::Loot(t) = &was {
        // (the parties' places)
        users.extend(app.game().await?.loot_table_users(&t.id).await?);
    }
    if !users.is_empty() {
        users.sort();
        users.dedup();
        return Err(bad(format!("not deleted: {} uses it", users.join(", "))));
    }
    tables.remove(&was);
    change(&app, &tables, TableChange { id: 0, was: Some(was), now: None }).await
}
