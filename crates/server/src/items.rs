//! The GM's own items, from a browser (8.19.0). What's changed is in the
//! server's game at once; the desktop app hears of each step (`item_changes`)
//! and does the same, and until it has, its game data doesn't undo it.

use axum::extract::{Path, State};
use axum::Json;
use fallout_db::{Db, ItemChange, ItemDraft, ItemKind};
use fallout_net::web::{ItemAnswer, ItemEdit};
use serde_json::{json, Value};

use crate::session::Gm;
use crate::{bad, Answer, App, Shared};

/// What was made from the game data is made again when it's asked for.
pub async fn forget_made(app: &App) {
    app.game_data.lock().await.take();
    app.rulebook.lock().await.take();
    app.own_items.lock().await.take();
}

/// What the desktop app doesn't have yet, in order.
pub async fn changes(app: &App) -> Answer<Vec<ItemChange>> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as("SELECT id, was, now FROM item_changes ORDER BY id").fetch_all(&app.accounts).await?;
    rows.into_iter()
        .map(|(id, was, now)| Ok(ItemChange { id, was: serde_json::from_str(&was).map_err(crate::broken)?, now: serde_json::from_str(&now).map_err(crate::broken)? }))
        .collect()
}

/// After the desktop app's game data came: what it doesn't have yet, again.
pub async fn once_more(app: &App) -> Answer<()> {
    let all = changes(app).await?;
    if !all.is_empty() {
        let db = app.game().await?;
        for c in &all {
            // (why something stayed, the desktop app says)
            db.take_item_change(c).await?;
        }
    }
    Ok(())
}

async fn note(app: &App, was: Vec<ItemDraft>, now: Vec<ItemDraft>) -> Answer<()> {
    if was != now {
        let text = |x: &Vec<ItemDraft>| serde_json::to_string(x).map_err(crate::broken);
        sqlx::query("INSERT INTO item_changes (was, now) VALUES (?1, ?2)").bind(text(&was)?).bind(text(&now)?).execute(&app.accounts).await?;
        forget_made(app).await;
    }
    Ok(())
}

async fn write(app: &App, db: &Db, item: &ItemDraft, opened: Option<&ItemDraft>) -> Answer<()> {
    let (kind, Some(id)) = (item.kind(), item.id) else { return Err(bad("it has no id")) };
    if let Some(p) = item.party.as_ref().filter(|p| opened.and_then(|o| o.party.as_ref()) != Some(p)) {
        if !db.load_parties().await?.iter().any(|x| x.id == *p) {
            return Err(bad("the server doesn't have that campaign"));
        }
    }
    let mut item = item.clone();
    db.trim_item(&mut item).await?;
    let was = db.item_with_ammo(kind, id).await?;
    db.save_item_over(&item, opened).await?;
    note(app, was, db.item_with_ammo(kind, id).await?).await
}

pub async fn save(State(app): State<Shared>, _: Gm, Json(e): Json<ItemEdit>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    write(&app, &db, &e.item, e.was.as_ref()).await?;
    Ok(Json(json!({})))
}

pub async fn remove(State(app): State<Shared>, _: Gm, Path((kind, id)): Path<(String, i64)>) -> Answer<Json<Value>> {
    let kind = ItemKind::ALL.into_iter().find(|k| k.table() == kind).ok_or_else(crate::not_found)?;
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let was = db.item_with_ammo(kind, id).await?;
    if was.is_empty() {
        return Err(crate::not_found());
    }
    db.delete_item(kind, id).await?;
    note(&app, was, Vec::new()).await?;
    Ok(Json(json!({})))
}

/// To an item a player made: approved, it's saved as well.
pub async fn answer(State(app): State<Shared>, _: Gm, Path(id): Path<String>, Json(a): Json<ItemAnswer>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    if !db.waiting_item_requests().await?.iter().any(|q| q.id == id) {
        return Err(bad("that's been answered already, or the player took it back"));
    }
    if let Some(item) = &a.approved {
        write(&app, &db, item, None).await?;
    }
    db.answer_item_request(&id, a.approved.as_ref(), &a.words).await?;
    Ok(Json(json!({})))
}
