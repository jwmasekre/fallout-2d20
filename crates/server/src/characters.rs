//! The players' characters.

use std::collections::HashSet;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use fallout_core::CharacterRecord;
use fallout_db::{record_from_sync, sync_text, Db, NIL_ID};
use fallout_net::web::{CharacterDoc, CharacterLine, Named, NewCharacter, Save, Saved};
use serde::Serialize;
use serde_json::json;
use sqlx::Row;

use crate::merge;
use crate::session::User;
use crate::store::now;
use crate::{bad, not_found, Answer, App, Error, Shared};

/// The one rule: a GM, or the player it belongs to. "No player" is nobody.
pub fn may_touch(user: &User, player_id: &str) -> bool {
    user.gm || (player_id != NIL_ID && user.player_id.as_deref() == Some(player_id))
}

/// The character, if they may touch it. If not, the answer is the same as when
/// there is none.
pub async fn open(app: &App, user: &User, id: &str) -> Answer<(Db, CharacterRecord)> {
    let db = app.game().await?;
    let record = db.load_character(id).await?;
    if !may_touch(user, &record.player_id) {
        return Err(not_found());
    }
    Ok((db, record))
}

pub async fn list(State(app): State<Shared>, user: User) -> Answer<Json<Vec<CharacterLine>>> {
    let all = app.game().await?.list_characters().await?;
    let mine = all.into_iter().filter(|c| may_touch(&user, &c.player_id));
    Ok(Json(
        mine.map(|c| CharacterLine {
            id: c.id,
            name: c.name,
            origin: c.origin,
            level: c.level,
            ready: c.accepted,
            player: Named { id: c.player_id, name: c.player },
            party: Named { id: c.party_id, name: c.party },
        })
        .collect(),
    ))
}

/// The parties they may make characters in: the ones they have some in, and
/// the ones the GM gave them. A GM, all of them.
pub async fn my_party_ids(app: &App, db: &Db, user: &User) -> Answer<HashSet<String>> {
    let mut ids: HashSet<String> =
        sqlx::query_scalar("SELECT party_id FROM user_parties WHERE user_id = ?1").bind(&user.id).fetch_all(&app.accounts).await?.into_iter().collect();
    ids.extend(db.list_characters().await?.into_iter().filter(|c| may_touch(user, &c.player_id)).map(|c| c.party_id));
    ids.insert(NIL_ID.into());
    Ok(ids)
}

async fn my_parties(app: &App, user: &User) -> Answer<Vec<Named>> {
    let db = app.game().await?;
    let ids = my_party_ids(app, &db, user).await?;
    let all = db.load_parties().await?;
    Ok(all.into_iter().filter(|p| user.gm || ids.contains(&p.id)).map(|p| Named { id: p.id, name: p.name }).collect())
}

pub async fn parties(State(app): State<Shared>, user: User) -> Answer<Json<Vec<Named>>> {
    Ok(Json(my_parties(&app, &user).await?))
}

pub async fn read(State(app): State<Shared>, user: User, Path(id): Path<String>) -> Answer<Json<CharacterDoc>> {
    let (_, r) = open(&app, &user, &id).await?;
    let text = sync_text(&r);
    Ok(Json(CharacterDoc { id, player_id: r.player_id, party_id: r.party_id, rev: merge::rev(&text), text }))
}

// ------------------------------------------------------------------ versions

/// All the versions of the last days, then one a day.
const VERSIONS_KEPT: i64 = 200;
const DAYS_KEPT: i64 = 60;

/// Notes a version, unless it's the one already on top.
pub async fn note_version(app: &App, id: &str, text: &str, author: &str, by_gm: bool) -> Answer<String> {
    let rev = merge::rev(text);
    let top: Option<String> = sqlx::query_scalar("SELECT rev FROM character_revisions WHERE character_id = ?1 ORDER BY id DESC LIMIT 1")
        .bind(id)
        .fetch_optional(&app.accounts)
        .await?;
    if top.as_deref() == Some(rev.as_str()) {
        return Ok(rev);
    }
    sqlx::query("INSERT INTO character_revisions (character_id, rev, text, author, by_gm, created) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")
        .bind(id)
        .bind(&rev)
        .bind(text)
        .bind(author)
        .bind(by_gm)
        .bind(now())
        .execute(&app.accounts)
        .await?;
    sqlx::query(
        "DELETE FROM character_revisions WHERE character_id = ?1 \
         AND id NOT IN (SELECT id FROM character_revisions WHERE character_id = ?1 ORDER BY id DESC LIMIT ?2) \
         AND id NOT IN (SELECT MAX(id) FROM character_revisions WHERE character_id = ?1 AND created > ?3 GROUP BY created / 86400)",
    )
    .bind(id)
    .bind(VERSIONS_KEPT)
    .bind(now() - DAYS_KEPT * 86400)
    .execute(&app.accounts)
    .await?;
    Ok(rev)
}

/// Every version from `base_rev` to now, oldest first; None when that one
/// isn't known (any more).
async fn versions_since(app: &App, id: &str, base_rev: &str) -> Answer<Option<Vec<(serde_json::Map<String, serde_json::Value>, bool)>>> {
    let base: Option<i64> = sqlx::query_scalar("SELECT MAX(id) FROM character_revisions WHERE character_id = ?1 AND rev = ?2")
        .bind(id)
        .bind(base_rev)
        .fetch_one(&app.accounts)
        .await?;
    let Some(base) = base else { return Ok(None) };
    let rows = sqlx::query("SELECT text, by_gm FROM character_revisions WHERE character_id = ?1 AND id >= ?2 ORDER BY id")
        .bind(id)
        .bind(base)
        .fetch_all(&app.accounts)
        .await?;
    let mut out = Vec::new();
    for r in rows {
        let Some(content) = merge::content(&r.try_get::<String, _>("text")?) else { return Ok(None) };
        out.push((content, r.try_get::<bool, _>("by_gm")?));
    }
    Ok(Some(out))
}

/// Puts `text`, made from `base_rev`, together with what's stored. The caller
/// has checked that they may, and holds `writing`.
pub async fn store(app: &App, db: &Db, current: &CharacterRecord, text: &str, base_rev: &str, author: &str, by_gm: bool) -> Answer<Saved> {
    let id = &current.id;
    let now_text = sync_text(current);
    // whatever changed it without a note, such as an update of the server
    let now_rev = note_version(app, id, &now_text, "the server", true).await?;
    // through a record and back, so files are only compared in one form
    let same_owner = |text: &str| record_from_sync(text, id, &current.player_id, &current.party_id);
    let sent = sync_text(&same_owner(text)?);
    let (merged, kept_theirs) = if base_rev == now_rev {
        (sent.clone(), Vec::new())
    } else {
        let conflict = || Error(StatusCode::CONFLICT, "it changed too much in the meantime: open it again".into());
        let versions = versions_since(app, id, base_rev).await?.ok_or_else(conflict)?;
        let m = merge::merge(&versions, &sent, by_gm).ok_or_else(conflict)?;
        (m.text, m.kept_theirs)
    };
    if merge::rev(&merged) != now_rev {
        write(db.replace_character(&same_owner(&merged)?).await)?;
    }
    let after = sync_text(&db.load_character(id).await?);
    let rev = note_version(app, id, &after, author, by_gm).await?;
    Ok(Saved { text: (merge::rev(&sent) != rev).then_some(after), rev, kept_theirs })
}

/// A file that names an item or perk this game doesn't have is the sender's
/// mistake.
pub fn write(done: Result<(), fallout_db::DbError>) -> Answer<()> {
    match done {
        Err(fallout_db::DbError::Sqlx(sqlx::Error::Database(e))) if e.is_foreign_key_violation() || e.is_check_violation() => {
            Err(bad("the character has something this game doesn't know: is the app up to date?"))
        }
        other => Ok(other?),
    }
}

pub async fn save(State(app): State<Shared>, user: User, Path(id): Path<String>, Json(s): Json<Save>) -> Answer<Json<Saved>> {
    let _writing = app.writing.lock().await;
    let (db, current) = open(&app, &user, &id).await?;
    Ok(Json(store(&app, &db, &current, &s.text, &s.base_rev, &user.signature(), user.gm).await?))
}

/// Enough for anyone, and not enough to fill the disk.
const CHARACTERS_EACH: usize = 100;

/// An id a page made up, as it's stored.
pub fn new_id(id: &str) -> Answer<String> {
    Ok(uuid::Uuid::parse_str(id).ok().filter(|u| !u.is_nil()).ok_or_else(|| bad("that isn't a character's id"))?.to_string())
}

/// Whose the characters are that someone makes.
pub fn owner_of(user: &User) -> Answer<String> {
    match &user.player_id {
        Some(p) => Ok(p.clone()),
        None if user.gm => Ok(NIL_ID.to_string()),
        None => Err(bad("your account has no player yet: ask your GM")),
    }
}

/// A player there is; "no player" is one here.
pub async fn some_player(db: &Db, id: &str) -> Answer<()> {
    if db.load_players().await?.iter().any(|p| p.id == id) { Ok(()) } else { Err(bad("there is no such player")) }
}

pub async fn in_party(app: &App, user: &User, party: &str) -> Answer<()> {
    if my_parties(app, user).await?.iter().any(|p| p.id == party) { Ok(()) } else { Err(bad("you aren't in that party")) }
}

/// Whether there can be another one of theirs, with this id.
pub async fn room_for(app: &App, user: &User, all: &[fallout_db::CharacterSummary], id: &str, owner: &str) -> Answer<()> {
    let deleted: Option<i64> = sqlx::query_scalar("SELECT deleted FROM deleted_characters WHERE character_id = ?1").bind(id).fetch_optional(&app.accounts).await?;
    if deleted.is_some() {
        return Err(Error(StatusCode::GONE, "that character was deleted".into()));
    }
    if !user.gm && all.iter().filter(|c| c.player_id == owner).count() >= CHARACTERS_EACH {
        return Err(bad("you have too many characters: delete one first"));
    }
    Ok(())
}

pub async fn create(State(app): State<Shared>, user: User, Json(n): Json<NewCharacter>) -> Answer<Json<Saved>> {
    let id = new_id(&n.id)?;
    let owner = owner_of(&user)?;
    in_party(&app, &user, &n.party_id).await?;
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let all = db.list_characters().await?;
    if let Some(there) = all.iter().find(|c| c.id == id) {
        // sent again, because the first answer got lost
        if may_touch(&user, &there.player_id) {
            let text = sync_text(&db.load_character(&id).await?);
            return Ok(Json(Saved { rev: merge::rev(&text), text: Some(text), kept_theirs: Vec::new() }));
        }
        return Err(Error(StatusCode::CONFLICT, "that id is taken".into()));
    }
    room_for(&app, &user, &all, &id, &owner).await?;
    let record = record_from_sync(&n.text, &id, &owner, &n.party_id)?;
    write(db.insert_character(&record).await)?;
    let after = sync_text(&db.load_character(&id).await?);
    let rev = note_version(&app, &id, &after, &user.signature(), user.gm).await?;
    let same = merge::rev(&sync_text(&record)) == rev;
    Ok(Json(Saved { rev, text: (!same).then_some(after), kept_theirs: Vec::new() }))
}

pub async fn remove(State(app): State<Shared>, user: User, Path(id): Path<String>) -> Answer<Json<serde_json::Value>> {
    let _writing = app.writing.lock().await;
    let (db, r) = open(&app, &user, &id).await?;
    delete(&app, &db, &r, &user.signature()).await?;
    Ok(Json(json!({})))
}

/// Its versions stay, for bringing it back.
pub async fn delete(app: &App, db: &Db, r: &CharacterRecord, author: &str) -> Answer<()> {
    note_version(app, &r.id, &sync_text(r), "the server", true).await?;
    sqlx::query("INSERT OR REPLACE INTO deleted_characters (character_id, name, player_id, party_id, author, deleted) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")
        .bind(&r.id)
        .bind(&r.name)
        .bind(&r.player_id)
        .bind(&r.party_id)
        .bind(author)
        .bind(now())
        .execute(&app.accounts)
        .await?;
    db.delete_character(&r.id).await?;
    Ok(())
}

#[derive(Serialize)]
pub struct Version {
    id: i64,
    author: String,
    created: i64,
    name: String,
    level: i64,
}

pub async fn revisions(State(app): State<Shared>, user: User, Path(id): Path<String>) -> Answer<Json<Vec<Version>>> {
    open(&app, &user, &id).await?;
    let rows = sqlx::query("SELECT id, author, created, text FROM character_revisions WHERE character_id = ?1 ORDER BY id DESC")
        .bind(&id)
        .fetch_all(&app.accounts)
        .await?;
    let mut out = Vec::new();
    for r in rows {
        let content = merge::content(&r.try_get::<String, _>("text")?).unwrap_or_default();
        out.push(Version {
            id: r.try_get("id")?,
            author: r.try_get("author")?,
            created: r.try_get("created")?,
            name: content.get("name").and_then(|v| v.as_str()).unwrap_or_default().into(),
            level: content.get("level").and_then(|v| v.as_i64()).unwrap_or(1),
        });
    }
    Ok(Json(out))
}

pub async fn restore(State(app): State<Shared>, user: User, Path((id, revision)): Path<(String, i64)>) -> Answer<Json<Saved>> {
    let _writing = app.writing.lock().await;
    let (db, current) = open(&app, &user, &id).await?;
    // of this character: the number alone could be anyone's
    let text: String = sqlx::query_scalar("SELECT text FROM character_revisions WHERE id = ?1 AND character_id = ?2")
        .bind(revision)
        .bind(&id)
        .fetch_optional(&app.accounts)
        .await?
        .ok_or_else(not_found)?;
    let base = merge::rev(&sync_text(&current));
    Ok(Json(store(&app, &db, &current, &text, &base, &user.signature(), user.gm).await?))
}
