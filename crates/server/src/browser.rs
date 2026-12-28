//! What the app in a browser starts from: the game data, and in one answer the
//! characters and whose they are.

use std::collections::HashSet;

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use fallout_db::{sync_text, Db, NIL_ID};
use fallout_net::web::{AppState, CharacterDoc, Named, NewItem, PartyInfo};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::characters::{in_party, may_touch, my_party_ids};
use crate::session::User;
use crate::{bad, merge, secrets, Answer, App, Shared};

/// The books' and the GM's own items, for anyone with an account.
pub async fn game_data(State(app): State<Shared>, _: User, headers: HeaderMap) -> Answer<Response> {
    let mut kept = app.game_data.lock().await;
    let (rev, bytes) = match &*kept {
        Some((rev, bytes)) => (rev.clone(), bytes.clone()),
        None => {
            let db = app.game().await?;
            let bytes: axum::body::Bytes = db.game_data(&app.config.data.join("outgoing.db")).await?.into();
            let rev = format!("W/\"{}-{}\"", db.version().await?, db.game_data_rev().await?);
            *kept = Some((rev.clone(), bytes.clone()));
            (rev, bytes)
        }
    };
    drop(kept);
    // the browser keeps it, and asks each time whether it's still the one
    let about = [(header::ETAG, rev.clone()), (header::CACHE_CONTROL, "private, no-cache".into()), (header::VARY, "cookie".into())];
    if headers.get(header::IF_NONE_MATCH).is_some_and(|h| h.as_bytes() == rev.as_bytes()) {
        return Ok((StatusCode::NOT_MODIFIED, about).into_response());
    }
    Ok((about, [(header::CONTENT_TYPE, "application/octet-stream")], bytes).into_response())
}

/// Something the person made, for the GM to approve (8.17.0). The answer comes
/// from the GM's desktop app, or their browser (`items.rs`).
pub async fn ask_item(State(app): State<Shared>, user: User, Json(new): Json<NewItem>) -> Answer<Json<Value>> {
    let player = user.player_id.clone().ok_or_else(|| bad("your account has no player yet: ask your GM"))?;
    if new.party_id == NIL_ID {
        return Err(bad("choose the campaign it's for"));
    }
    in_party(&app, &user, &new.party_id).await?;
    let _writing = app.writing.lock().await;
    app.game().await?.ask_item(&new.party_id, &player, &new.ask).await?;
    Ok(Json(json!({})))
}

pub async fn drop_item(State(app): State<Shared>, user: User, Path(id): Path<String>) -> Answer<Json<Value>> {
    let _writing = app.writing.lock().await;
    if let Some(player) = &user.player_id {
        app.game().await?.drop_item_request(&id, player).await?;
    }
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
pub struct Known {
    #[serde(default)]
    pub rev: String,
}

/// `null` when nothing changed since `rev`.
pub async fn state(State(app): State<Shared>, user: User, Query(known): Query<Known>) -> Answer<Json<Option<AppState>>> {
    let db = app.game().await?;
    let mut s = everything(&app, &db, &user).await?;
    s.rev = secrets::hash(&serde_json::to_string(&s).map_err(crate::broken)?)[..22].to_string();
    Ok(Json((s.rev != known.rev).then_some(s)))
}

async fn everything(app: &App, db: &Db, user: &User) -> Answer<AppState> {
    // not in the middle of a change
    let _writing = app.writing.lock().await;
    let mut characters = Vec::new();
    let mut players = HashSet::from([user.player_id.clone().unwrap_or_else(|| NIL_ID.into())]);
    for c in db.list_characters().await?.into_iter().filter(|c| may_touch(user, &c.player_id)) {
        let text = sync_text(&db.load_character(&c.id).await?);
        players.insert(c.player_id.clone());
        characters.push(CharacterDoc { rev: merge::rev(&text), id: c.id, player_id: c.player_id, party_id: c.party_id, text });
    }
    let mine = my_party_ids(app, db, user).await?;
    let mut parties = Vec::new();
    for p in db.load_parties().await?.into_iter().filter(|p| user.gm || mine.contains(&p.id)) {
        parties.push(PartyInfo {
            specific_junk: db.specific_junk(&p.id).await?,
            parched: db.parched(&p.id).await?,
            id: p.id,
            name: p.name,
            sourcebooks: p.sourcebook_ids,
        });
    }
    let named = db.load_players().await?.into_iter().filter(|p| players.contains(&p.id));
    let mut own = app.own_items.lock().await;
    let items = match &*own {
        Some(items) => items.clone(),
        None => own.insert(db.every_own_item().await?).clone(),
    };
    drop(own);
    let requests = match &user.player_id {
        Some(id) => db.item_requests_of(id).await?,
        None => Vec::new(),
    };
    let asked = if user.gm { db.waiting_item_requests().await? } else { Vec::new() };
    let books = crate::books::online(app, user).await?;
    Ok(AppState { books, asked, items, requests, rev: String::new(), account: user.clone().into(), players: named.map(|p| Named { id: p.id, name: p.username }).collect(), parties, characters })
}
