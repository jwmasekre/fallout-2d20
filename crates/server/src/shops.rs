//! Stores on the web (8.7.0): players look around and trade, and a GM answers
//! here or in their desktop app. A trade is made here, on the server's copy of
//! the store; the desktop app takes over what changed (`fallout_net::web_sync`).

use std::collections::BTreeMap;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use fallout_core::store::Goods;
use fallout_core::trade::{haggler, sell_value, sellables, settle};
use fallout_core::CharacterRecord;
use fallout_db::{quote, sync_text, Db, Deal, Store};
use fallout_net::web::WebTrade;
use fallout_net::{shop_view, trade_summary, ShopView, TradeStatus};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::sqlite::SqliteRow;
use sqlx::Row;

use crate::characters::{note_version, open};
use crate::session::{Gm, User};
use crate::sheet::{finished, rulebook};
use crate::store::now;
use crate::{bad, broken, not_found, Answer, App, Error, Shared};

/// How long an answer stays on the player's page, and in the database.
const SHOWN: i64 = 24 * 60 * 60;
const KEPT: i64 = 30 * SHOWN;
/// Lines in one trade.
const LINES: usize = 200;
/// Letters in a note or an answer.
const LONGEST: usize = 300;

type Goodies = Vec<(String, u32)>;

#[derive(Serialize)]
pub struct StoreLine {
    id: String,
    name: String,
    keeper: String,
    about: String,
}

#[derive(Serialize)]
pub struct Stores {
    name: String,
    stores: Vec<StoreLine>,
    trades: Vec<TradeStatus>,
}

fn status(r: &SqliteRow) -> Result<TradeStatus, sqlx::Error> {
    Ok(TradeStatus {
        id: r.try_get::<i64, _>("id")? as u64,
        store: r.try_get("store")?,
        character: r.try_get("character")?,
        summary: r.try_get("summary")?,
        state: r.try_get("state")?,
        caps: r.try_get("caps")?,
        message: r.try_get("message")?,
    })
}

/// A character's: what waits, and what was answered lately.
async fn trades_of(app: &App, id: &str) -> Answer<Vec<TradeStatus>> {
    let rows = sqlx::query("SELECT * FROM trades WHERE character_id = ?1 AND (decided IS NULL OR decided > ?2) ORDER BY id DESC LIMIT 20")
        .bind(id)
        .bind(now() - SHOWN)
        .fetch_all(&app.accounts)
        .await?;
    Ok(rows.iter().map(status).collect::<Result<_, _>>()?)
}

pub async fn list(State(app): State<Shared>, user: User, Path(id): Path<String>) -> Answer<Json<Stores>> {
    let (db, r) = open(&app, &user, &id).await?;
    finished(&r)?;
    let nothing = Goods::default();
    let stores = db.stores(&r.party_id).await?.into_iter().filter(|s| s.visible).map(|s| {
        let v = shop_view(&s, &nothing);
        StoreLine { id: v.id, name: v.name, keeper: v.keeper, about: v.about }
    });
    Ok(Json(Stores { name: r.name, stores: stores.collect(), trades: trades_of(&app, &id).await? }))
}

/// A store that's open to a character: one of their party's.
async fn store_for(db: &Db, r: &CharacterRecord, store: &str) -> Answer<Store> {
    finished(r)?;
    match db.store(store).await {
        Ok(s) if s.visible && s.party_id == r.party_id => Ok(s),
        Ok(_) | Err(fallout_db::DbError::NotFound(_)) => Err(Error(StatusCode::NOT_FOUND, "that store isn't open".into())),
        Err(e) => Err(e.into()),
    }
}

/// Something they could sell.
#[derive(Serialize)]
pub struct Mine {
    key: String,
    kind: String,
    name: String,
    quantity: u32,
    /// The books' value of one.
    value: i64,
}

#[derive(Serialize)]
pub struct Inside {
    name: String,
    caps: i64,
    shop: ShopView,
    mine: Vec<Mine>,
    trades: Vec<TradeStatus>,
}

pub async fn read(State(app): State<Shared>, user: User, Path((id, store)): Path<(String, String)>) -> Answer<Json<Inside>> {
    let (db, r) = open(&app, &user, &id).await?;
    let store = store_for(&db, &r, &store).await?;
    let book = rulebook(&app, &db).await?;
    let goods = &book.goods;
    let mut shop = shop_view(&store, goods);
    shop.lines.sort_by_key(|l| l.name.to_lowercase());
    let mut mine: Vec<Mine> = sellables(&r, goods)
        .iter()
        .map(|s| Mine { key: s.key(), kind: s.kind.clone(), name: goods.stock_name(s), quantity: s.quantity, value: goods.book_price(s) })
        .collect();
    mine.sort_by_key(|m| m.name.to_lowercase());
    Ok(Json(Inside { name: r.name, caps: r.caps, shop, mine, trades: trades_of(&app, &id).await? }))
}

#[derive(Deserialize)]
pub struct Ask {
    #[serde(default)]
    buy: Goodies,
    #[serde(default)]
    sell: Goodies,
    #[serde(default)]
    note: String,
    /// The page's own name for this, when it's meant and not only looked at.
    /// Sent again because the answer got lost, it mustn't count twice.
    #[serde(default)]
    once: Option<String>,
    /// The caps the page showed.
    #[serde(default)]
    caps: Option<i64>,
}

#[derive(Serialize)]
pub struct Sum {
    /// Before haggling: what's bought, and what the store gives for the rest.
    buying: i64,
    selling: i64,
    /// What they pay; below 0, what they get.
    caps: i64,
    /// Goes through without the GM.
    free: bool,
    /// Why it can't.
    problem: Option<String>,
    /// Once it's asked for.
    trade: Option<TradeStatus>,
}

/// Each thing once.
fn tidy(list: &Goodies) -> Answer<Goodies> {
    if list.len() > LINES {
        return Err(bad("that's too much for one trade"));
    }
    let mut all: BTreeMap<&str, u32> = BTreeMap::new();
    for (key, n) in list.iter().filter(|(_, n)| *n > 0) {
        let sum = all.entry(key).or_default();
        *sum = sum.saturating_add(*n);
    }
    Ok(all.into_iter().map(|(k, n)| (k.to_string(), n)).collect())
}

fn short(text: &str) -> String {
    text.trim().chars().filter(|c| !c.is_control()).take(LONGEST).collect()
}

/// Makes the trade, with the character before and after it among their
/// versions. The caller holds `writing`.
pub async fn make(app: &App, db: &Db, goods: &Goods, deal: &Deal, author: &str, by_gm: bool) -> Answer<()> {
    let id = &deal.character_id;
    note_version(app, id, &sync_text(&db.load_character(id).await?), "the server", true).await?;
    db.trade(deal, goods).await?;
    note_version(app, id, &sync_text(&db.load_character(id).await?), author, by_gm).await?;
    Ok(())
}

/// What a trade comes to; with `once` it's asked for, or made when the store
/// sells without the GM.
pub async fn ask(State(app): State<Shared>, user: User, Path((id, store)): Path<(String, String)>, Json(a): Json<Ask>) -> Answer<Json<Sum>> {
    let _writing = if a.once.is_some() { Some(app.writing.lock().await) } else { None };
    let (db, r) = open(&app, &user, &id).await?;
    let store = store_for(&db, &r, &store).await?;
    let book = rulebook(&app, &db).await?;
    let goods = &book.goods;
    let once = match &a.once {
        Some(o) if o.is_empty() || o.len() > 64 => return Err(bad("that isn't a name for a trade")),
        Some(o) => Some(format!("{} {id} {o}", user.id)),
        None => None,
    };
    if let Some(once) = &once {
        if let Some(r) = sqlx::query("SELECT * FROM trades WHERE once = ?1").bind(once).fetch_optional(&app.accounts).await? {
            let t = status(&r)?;
            return Ok(Json(Sum { buying: 0, selling: 0, caps: t.caps, free: t.state == "approved", problem: None, trade: Some(t) }));
        }
    }
    let (buy, sell) = (tidy(&a.buy)?, tidy(&a.sell)?);
    let theirs = sellables(&r, goods);
    let Some((price, worth)) = quote(&store, &theirs, goods, &buy, &sell) else {
        return Err(Error(StatusCode::CONFLICT, "the store or your things changed in the meantime: look again".into()));
    };
    let (selling, free) = (sell_value(worth), store.free && sell.is_empty());
    let caps = settle(price - selling, 0, haggler(&r).collector);
    let problem = (free && caps > r.caps).then(|| "not enough caps".to_string());
    let mut sum = Sum { buying: price, selling, caps, free, problem, trade: None };
    let Some(once) = once else { return Ok(Json(sum)) };
    if buy.is_empty() && sell.is_empty() {
        return Err(bad("there's nothing in the trade"));
    }
    if let Some(p) = sum.problem {
        return Err(bad(p));
    }
    if free && a.caps != Some(caps) {
        return Err(Error(StatusCode::CONFLICT, format!("the price changed: it's {caps} caps now")));
    }
    let summary = trade_summary(&store.stock, &theirs, goods, &buy, &sell);
    let goods_of = |list: &Goodies| serde_json::to_string(list).map_err(broken);
    let insert = sqlx::query(
        "INSERT INTO trades (once, store_id, store, character_id, character, buy, sell, note, summary, state, caps, created, decided) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13) RETURNING *",
    )
    .bind(once)
    .bind(&store.id)
    .bind(&store.name)
    .bind(&id)
    .bind(&r.name)
    .bind(goods_of(&buy)?)
    .bind(goods_of(&sell)?)
    .bind(short(&a.note))
    .bind(summary)
    .bind(if free { "approved" } else { "pending" })
    .bind(if free { caps } else { 0 })
    .bind(now())
    .bind(free.then(now));
    // the trade is noted if it's made, and the other way round
    let mut tx = app.accounts.begin().await?;
    sqlx::query("DELETE FROM trades WHERE decided < ?1").bind(now() - KEPT).execute(&mut *tx).await?;
    if !free {
        // asking again replaces what they asked before
        sqlx::query("DELETE FROM trades WHERE state = 'pending' AND character_id = ?1 AND store_id = ?2").bind(&id).bind(&store.id).execute(&mut *tx).await?;
    }
    let row = insert.fetch_one(&mut *tx).await?;
    sum.trade = Some(status(&row)?);
    tx.commit().await?;
    if free {
        let deal = Deal { store_id: store.id, character_id: id, buy, sell, caps };
        if let Err(e) = make(&app, &db, goods, &deal, &user.signature(), user.gm).await {
            sqlx::query("DELETE FROM trades WHERE id = ?1").bind(row.try_get::<i64, _>("id")?).execute(&app.accounts).await?;
            return Err(e);
        }
    }
    Ok(Json(sum))
}

/// The player takes a request back.
pub async fn cancel(State(app): State<Shared>, user: User, Path((id, trade)): Path<(String, i64)>) -> Answer<Json<Value>> {
    // (not while a GM's answer is being carried out)
    let _writing = app.writing.lock().await;
    open(&app, &user, &id).await?;
    let done = sqlx::query("DELETE FROM trades WHERE id = ?1 AND character_id = ?2 AND state = 'pending'").bind(trade).bind(&id).execute(&app.accounts).await?;
    if done.rows_affected() == 0 {
        return Err(Error(StatusCode::CONFLICT, "the GM has answered that already".into()));
    }
    Ok(Json(json!({})))
}

// --------------------------------------------------------------- for the GM

/// What waits for the GM, oldest first.
pub async fn pending(app: &App, db: &Db) -> Answer<Vec<(WebTrade, CharacterRecord)>> {
    let rows = sqlx::query("SELECT * FROM trades WHERE state = 'pending' ORDER BY id").fetch_all(&app.accounts).await?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let players = db.load_players().await?;
    let mut out = Vec::new();
    for t in rows {
        let id: i64 = t.try_get("id")?;
        let character: String = t.try_get("character_id")?;
        let r = match db.load_character(&character).await {
            Ok(r) => r,
            Err(fallout_db::DbError::NotFound(_)) => {
                sqlx::query("DELETE FROM trades WHERE id = ?1").bind(id).execute(&app.accounts).await?;
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        let list = |column: &str| -> Answer<Goodies> { serde_json::from_str(&t.try_get::<String, _>(column)?).map_err(broken) };
        let trade = WebTrade {
            id: id as u64,
            party_id: r.party_id.clone(),
            store_id: t.try_get("store_id")?,
            store: t.try_get("store")?,
            character_id: character,
            character: r.name.clone(),
            player_id: r.player_id.clone(),
            player: players.iter().find(|p| p.id == r.player_id).map(|p| p.username.clone()).unwrap_or_default(),
            buy: list("buy")?,
            sell: list("sell")?,
            note: t.try_get("note")?,
            summary: t.try_get("summary")?,
        };
        out.push((trade, r));
    }
    Ok(out)
}

#[derive(Deserialize)]
pub struct Decision {
    /// What changes hands, which the desktop app can alter; `None` declines.
    pub deal: Option<(Goodies, Goodies, i64)>,
    #[serde(default)]
    pub message: String,
}

/// The GM's word on a trade.
pub async fn decide(app: &App, id: i64, d: &Decision, author: &str) -> Answer<()> {
    let _writing = app.writing.lock().await;
    let gone = || Error(StatusCode::CONFLICT, "that's been answered already, or the player took it back".into());
    let row = sqlx::query("SELECT * FROM trades WHERE id = ?1 AND state = 'pending'").bind(id).fetch_optional(&app.accounts).await?.ok_or_else(gone)?;
    let (mut state, mut caps, mut summary) = ("declined", 0, row.try_get::<String, _>("summary")?);
    if let Some((buy, sell, price)) = &d.deal {
        let db = app.game().await?;
        let character: String = row.try_get("character_id")?;
        let r = db.load_character(&character).await?;
        let store = store_for(&db, &r, &row.try_get::<String, _>("store_id")?).await?;
        let book = rulebook(app, &db).await?;
        let (buy, sell) = (tidy(buy)?, tidy(sell)?);
        if buy.is_empty() && sell.is_empty() {
            return Err(bad("there's nothing in the trade"));
        }
        summary = trade_summary(&store.stock, &sellables(&r, &book.goods), &book.goods, &buy, &sell);
        let deal = Deal { store_id: store.id, character_id: character, buy, sell, caps: *price };
        make(app, &db, &book.goods, &deal, author, true).await?;
        (state, caps) = ("approved", *price);
    }
    sqlx::query("UPDATE trades SET state = ?1, caps = ?2, summary = ?3, message = ?4, decided = ?5 WHERE id = ?6")
        .bind(state)
        .bind(caps)
        .bind(summary)
        .bind(short(&d.message))
        .bind(now())
        .bind(id)
        .execute(&app.accounts)
        .await?;
    Ok(())
}

/// Nobody can answer what was asked in a store that's gone.
pub async fn close(app: &App, store: &str) -> Answer<()> {
    sqlx::query("UPDATE trades SET state = 'declined', message = 'the store has closed', decided = ?1 WHERE store_id = ?2 AND state = 'pending'")
        .bind(now())
        .bind(store)
        .execute(&app.accounts)
        .await?;
    Ok(())
}

#[derive(Serialize)]
pub struct Line {
    buying: bool,
    name: String,
    count: u32,
    /// The store's price, or the books' value.
    each: i64,
}

#[derive(Serialize)]
pub struct Price {
    name: &'static str,
    caps: i64,
}

/// A request with what a GM needs to answer it.
#[derive(Serialize)]
pub struct Request {
    id: u64,
    character: String,
    player: String,
    store: String,
    note: String,
    summary: String,
    lines: Vec<Line>,
    buying: i64,
    selling: i64,
    character_caps: i64,
    store_caps: i64,
    /// After haggling, or without.
    prices: Vec<Price>,
    /// The numbers to roll against, and perks that matter.
    haggling: Vec<String>,
    /// Why it can't be made any more.
    problem: Option<String>,
}

pub async fn requests(State(app): State<Shared>, _: Gm) -> Answer<Json<Vec<Request>>> {
    // (before the first connection there's no game yet)
    let Ok(db) = app.game().await else { return Ok(Json(Vec::new())) };
    let waiting = pending(&app, &db).await?;
    if waiting.is_empty() {
        return Ok(Json(Vec::new()));
    }
    let book = rulebook(&app, &db).await?;
    let goods = &book.goods;
    let mut out = Vec::new();
    for (t, r) in waiting {
        let mut a = Request {
            id: t.id,
            character: t.character,
            player: t.player,
            store: t.store,
            note: t.note,
            summary: t.summary,
            lines: Vec::new(),
            buying: 0,
            selling: 0,
            character_caps: r.caps,
            store_caps: 0,
            prices: Vec::new(),
            haggling: Vec::new(),
            problem: None,
        };
        let theirs = sellables(&r, goods);
        let store = store_for(&db, &r, &t.store_id).await;
        let Ok(store) = store else {
            a.problem = Some("the store isn't open to them any more".into());
            out.push(a);
            continue;
        };
        a.store_caps = store.caps;
        for (buying, list, from) in [(true, &t.buy, &store.stock), (false, &t.sell, &theirs)] {
            a.lines.extend(list.iter().filter_map(|(key, n)| {
                let s = from.iter().find(|s| s.key() == *key)?;
                let each = if buying { goods.price(s, store.price_percent) } else { goods.book_price(s) };
                Some(Line { buying, name: goods.stock_name(s), count: *n, each })
            }));
        }
        match quote(&store, &theirs, goods, &t.buy, &t.sell) {
            Some((price, worth)) => {
                let them = haggler(&r);
                (a.buying, a.selling) = (price, sell_value(worth));
                let price = |name, percent| Price { name, caps: settle(a.buying - a.selling, percent, them.collector) };
                a.prices = vec![price("no haggling", 0), price("10% better", 10), price("20% better", 20), price("10% worse", -10)];
                let critical = |n: i64| if n > 1 { format!(", critical up to {n}") } else { String::new() };
                a.haggling.push(format!("{} rolls CHA + Barter against {}{}", a.character, them.target, critical(them.critical)));
                let auto = if store.master_trader { ", with 1 automatic success" } else { "" };
                a.haggling.push(format!("the trader rolls against {}{}{auto}", store.haggle_target, critical(store.haggle_critical)));
                a.haggling.extend(them.perks.iter().map(|p| p.to_string()));
            }
            None => a.problem = Some("the store or the character doesn't have all of it any more".into()),
        }
        out.push(a);
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
pub struct Word {
    /// The price, below 0 for the character; without one it's declined.
    caps: Option<i64>,
    #[serde(default)]
    message: String,
}

pub async fn answer(State(app): State<Shared>, Gm(user): Gm, Path(id): Path<i64>, Json(w): Json<Word>) -> Answer<Json<Value>> {
    let mut d = Decision { deal: None, message: w.message };
    if let Some(caps) = w.caps {
        let row = sqlx::query("SELECT buy, sell FROM trades WHERE id = ?1").bind(id).fetch_optional(&app.accounts).await?.ok_or_else(not_found)?;
        let list = |column: &str| -> Answer<Goodies> { serde_json::from_str(&row.try_get::<String, _>(column)?).map_err(broken) };
        d.deal = Some((list("buy")?, list("sell")?, caps));
    }
    decide(&app, id, &d, &user.signature()).await?;
    Ok(Json(json!({})))
}
