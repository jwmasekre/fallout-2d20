//! The GM's own NPCs, from a browser (8.20.0). The server's codex is what the
//! desktop app sent; what's changed is in it at once, and in `npc_changes`
//! until the desktop app has done the same (as `items.rs`).

use axum::extract::{Path, State};
use axum::Json;
use fallout_db::{store_rev, CodexNpc, Db, NpcChange, NpcKind, CUSTOM_BOOK};
use fallout_net::web::NpcEdit;
use serde_json::{json, Value};

use crate::session::Gm;
use crate::{bad, fights, Answer, App, Shared};

/// At once, from a file.
const MOST: usize = 500;

/// What the desktop app doesn't have yet, in order.
pub async fn changes(app: &App) -> Answer<Vec<NpcChange>> {
    let rows: Vec<(i64, String)> = sqlx::query_as("SELECT id, change FROM npc_changes ORDER BY id").fetch_all(&app.accounts).await?;
    rows.into_iter().map(|(id, c)| Ok(NpcChange { id, ..serde_json::from_str(&c).map_err(crate::broken)? })).collect()
}

/// Keeps the codex. `text`: as it was sent, when that's what it still is.
async fn keep(app: &App, codex: &[CodexNpc], text: Option<String>) -> Answer<()> {
    let text = match text {
        Some(t) => t,
        None => serde_json::to_string(codex).map_err(crate::broken)?,
    };
    sqlx::query("INSERT INTO codex (id, rev, npcs) VALUES (1, ?1, ?2) ON CONFLICT (id) DO UPDATE SET rev = ?1, npcs = ?2").bind(store_rev(&text)).bind(&text).execute(&app.accounts).await?;
    Ok(())
}

async fn custom(db: &Db) -> Answer<String> {
    let name: Option<Option<String>> = sqlx::query_scalar("SELECT name FROM sourcebooks WHERE id = ?1").bind(CUSTOM_BOOK).fetch_optional(db.pool()).await?;
    Ok(name.flatten().unwrap_or_else(|| "Custom".into()))
}

/// From the desktop app, and on top what it doesn't have yet.
pub async fn take(app: &App, text: String) -> Answer<()> {
    let mut codex: Vec<CodexNpc> = serde_json::from_str(&text).map_err(|_| bad("those aren't the codex's NPCs"))?;
    let changes = changes(app).await?;
    if changes.is_empty() {
        return keep(app, &codex, Some(text)).await;
    }
    let book = custom(&app.game().await?).await?;
    for c in &changes {
        c.apply(&mut codex, &book);
    }
    keep(app, &codex, None).await
}

/// The GM's own, for the app in their browser.
pub async fn list(State(app): State<Shared>, _: Gm) -> Answer<Json<Vec<CodexNpc>>> {
    let mut all = fights::npcs(&app).await?;
    all.retain(|n| n.book_id == CUSTOM_BOOK);
    Ok(Json(all))
}

/// Does these steps, and notes them.
async fn change(app: &App, steps: Vec<NpcChange>) -> Answer<Json<Value>> {
    let mut codex = fights::npcs(app).await?;
    if codex.is_empty() {
        return Err(bad("the server doesn't have the codex yet: connect your desktop app first"));
    }
    let book = custom(&app.game().await?).await?;
    let mut done = Vec::new();
    for mut c in steps {
        let find = |codex: &[CodexNpc]| codex.iter().find(|n| n.kind == c.kind && n.id == c.npc).cloned();
        let was = find(&codex);
        if was.as_ref().is_some_and(|n| n.book_id != CUSTOM_BOOK) {
            return Err(bad("a book's npc can't be changed: copy it instead"));
        }
        if let (Some(now), Some(here), Some(opened)) = (&c.now, &was, &c.was) {
            // (theirs counts, over what's here)
            c.now = Some(fallout_db::npc_over(now, opened, &here.draft).tidy());
        }
        c.was = was.map(|n| n.draft);
        if c.was.is_none() && c.now.is_none() {
            return Err(crate::not_found());
        }
        if c.was != c.now {
            // (sent twice, a new one is there already)
            if c.was.is_none() || c.now.is_none() {
                c.apply(&mut codex, &book);
            } else if let (Some(n), Some(now)) = (codex.iter_mut().find(|n| n.kind == c.kind && n.id == c.npc), &c.now) {
                n.draft = now.clone();
            }
            done.push(c);
        }
    }
    codex.sort_by_cached_key(CodexNpc::order);
    if !done.is_empty() {
        for c in &done {
            sqlx::query("INSERT INTO npc_changes (change) VALUES (?1)").bind(serde_json::to_string(c).map_err(crate::broken)?).execute(&app.accounts).await?;
        }
        keep(app, &codex, None).await?;
    }
    Ok(Json(json!({})))
}

/// One, or all that were in a file.
pub async fn save(State(app): State<Shared>, _: Gm, Json(edits): Json<Vec<NpcEdit>>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    if edits.len() > MOST {
        return Err(bad("that's too many at once"));
    }
    let mut steps = Vec::new();
    for e in edits {
        let kind = e.npc.kind;
        let fine = match kind {
            // (a book's creatures count up from 1)
            NpcKind::Creature => e.id.parse::<i64>().is_ok_and(|i| i < 0 || e.was.is_some()),
            NpcKind::Character => uuid_like(&e.id),
        };
        if !fine {
            return Err(bad("that isn't an id for an npc"));
        }
        if let Some(why) = e.npc.problem() {
            return Err(bad(why));
        }
        steps.push(NpcChange { id: 0, kind, npc: e.id, was: e.was, now: Some(e.npc.tidy()) });
    }
    change(&app, steps).await
}

pub fn uuid_like(id: &str) -> bool {
    id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

pub async fn remove(State(app): State<Shared>, _: Gm, Path((kind, id)): Path<(NpcKind, String)>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    change(&app, vec![NpcChange { id: 0, kind, npc: id, was: None, now: None }]).await
}
