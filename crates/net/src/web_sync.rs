//! The GM's desktop app and the web server (8.0.0): keeps the characters of
//! the parties that are online the same on both sides, and sends the game data
//! when it changes.
//!
//! Each side has its own database, so the game goes on without the server.
//! What was last the same on both sides is in `remote_links`, with the host
//! `web:<address>`. The server puts changes from both sides together, and the
//! GM's win. Nothing is deleted here because of the web: a character that was
//! deleted there moves to "no party".
//!
//! The stores that are open to players go up too (8.7.0). Players trade on the
//! server; what that changed comes back as differences (`with_trades`). So do
//! companions and allies, which their players keep there (8.8.0, `with_play`).
//! The party's vehicles go up to be looked at (`PartyPage`).

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{de::DeserializeOwned, Serialize};
use tokio::runtime::Runtime;
use tokio::sync::watch;

use fallout_core::store::Goods;
use fallout_db::{faction_from_text, faction_text, fight_from_text, fight_text, town_from_text, town_text, with_ap, with_deeds, with_moves, with_news, FactionRecord, PlaceKind, Town, Ap, Fight, companion_from_text, companion_text, fingerprint, record_from_sync, store_from_text, store_rev, store_text, sync_text, with_play, with_trades, CharacterSummary, Db, DbError, Deal, NpcRole, PartyNpc, RemoteLink, Store, NIL_ID, deck_from_text, deck_text, location_from_text, location_text, outer_first, with_draws, with_searches, Deck, Location};

use crate::web::*;
use crate::{Trade, TradeState};

pub const EVERY: Duration = Duration::from_secs(5);
/// Rounds between looks at whether the game data changed, which reads all of it.
const GAME_EVERY: u32 = 12;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebState {
    pub connected: bool,
    /// When both sides were last the same.
    pub synced: Option<Instant>,
    pub error: Option<String>,
    pub log: Vec<String>,
    /// On the server and not here, though they were once: (id, name). Someone
    /// has to say whether that was meant.
    pub missing: Vec<(String, String)>,
    /// Trades players asked for on the web.
    pub trades: Vec<WebTrade>,
}

impl WebState {
    fn note(&mut self, text: impl Into<String>) {
        self.log.push(text.into());
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }
}

/// What to do about one of the `missing`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    GetBack,
    DeleteThere,
}

struct Shared {
    state: Mutex<WebState>,
    parties: Mutex<HashSet<String>>,
    decided: Mutex<Vec<(String, Missing)>>,
}

/// A running connection. It stops when dropped.
pub struct WebSync {
    shared: Arc<Shared>,
    stop: watch::Sender<bool>,
    pub address: String,
    http: reqwest::Client,
    key: String,
}

impl Drop for WebSync {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
    }
}

/// `https://fallout.example.org`, however it was typed. The key doesn't go over
/// plain http, except to this same computer.
pub fn clean_address(text: &str) -> Result<String, String> {
    let text = text.trim().trim_end_matches('/');
    let with = if text.contains("://") { text.to_string() } else { format!("https://{text}") };
    let url = reqwest::Url::parse(&with).map_err(|_| "that isn't an address".to_string())?;
    let here = matches!(url.host_str(), Some("localhost" | "127.0.0.1"));
    if url.scheme() != "https" && !(url.scheme() == "http" && here) {
        return Err("the address has to start with https://".into());
    }
    if url.host_str().is_none() || url.path() != "/" || !url.username().is_empty() || url.query().is_some() {
        return Err("give only the site's address, such as https://fallout.example.org".into());
    }
    Ok(url.origin().ascii_serialization())
}

/// The parties that were online at `address`, as this database remembers it: a
/// copy of it on another computer may come without the app's settings.
pub fn remembered_parties(runtime: &Runtime, db: &Db, address: &str) -> HashSet<String> {
    let host = format!("web:{address}");
    let links = runtime.block_on(db.remote_links()).unwrap_or_default();
    links.into_iter().filter(|l| l.host == host && l.remote_party_id != NIL_ID).map(|l| l.remote_party_id).collect()
}

impl WebSync {
    pub fn start(runtime: &Runtime, db: Db, address: &str, key: &str, parties: HashSet<String>, every: Duration) -> Result<WebSync, String> {
        let address = clean_address(address)?;
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            // a redirect could take the key to another site
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        let shared = Arc::new(Shared { state: Default::default(), parties: Mutex::new(parties), decided: Default::default() });
        let (stop, mut stopped) = watch::channel(false);
        let (ours, own_key) = (http.clone(), key.trim().to_string());
        let mut worker = Worker { db, http, address: address.clone(), key: key.trim().to_string(), shared: shared.clone(), owners: None, goods: None, codex: None, tables: None, game_looked: None, every };
        runtime.spawn(async move {
            loop {
                let done = worker.round().await;
                {
                    let mut s = worker.shared.state.lock().unwrap_or_else(|e| e.into_inner());
                    s.connected = done.is_ok();
                    match done {
                        Ok(()) => (s.synced, s.error) = (Some(Instant::now()), None),
                        Err(e) => {
                            if s.error.as_ref() != Some(&e) {
                                s.note(e.clone());
                            }
                            s.error = Some(e);
                        }
                    }
                }
                tokio::select! {
                    // also when the sender is gone
                    _ = stopped.changed() => break,
                    _ = tokio::time::sleep(every) => {}
                }
            }
        });
        Ok(WebSync { shared, stop, address, http: ours, key: own_key })
    }

    pub fn state(&self) -> WebState {
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set_parties(&self, parties: HashSet<String>) {
        *self.shared.parties.lock().unwrap_or_else(|e| e.into_inner()) = parties;
    }

    pub fn decide(&self, id: &str, what: Missing) {
        self.shared.decided.lock().unwrap_or_else(|e| e.into_inner()).push((id.to_string(), what));
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).missing.retain(|(m, _)| m != id);
    }

    /// Trades waiting for the GM, oldest first.
    pub fn pending_trades(&self) -> Vec<Trade> {
        let s = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        s.trades
            .iter()
            .cloned()
            .map(|t| Trade {
                id: t.id,
                party_id: t.party_id,
                store_id: t.store_id,
                store: t.store,
                character_id: t.character_id,
                character: t.character,
                player_id: t.player_id,
                player: t.player,
                buy: t.buy,
                sell: t.sell,
                note: t.note,
                summary: t.summary,
                state: TradeState::Pending,
                caps: 0,
                message: String::new(),
                decided: None,
            })
            .collect()
    }

    /// The GM's answer: what changes hands, or `None` to decline. The server
    /// makes the trade, and both sides hear of it with the next round.
    pub fn answer_trade(&self, runtime: &Runtime, id: u64, deal: Option<&Deal>, message: &str) -> Result<(), String> {
        let deal = deal.map(|d| (&d.buy, &d.sell, d.caps));
        let request = self.http.post(format!("{}/api/sync/trades/{id}", self.address)).bearer_auth(&self.key).timeout(Duration::from_secs(10));
        let request = request.json(&serde_json::json!({ "deal": deal, "message": message }));
        runtime.block_on(async {
            let answer = request.send().await.map_err(|e| format!("can't reach the server: {}", e.without_url()))?;
            let status = answer.status();
            if status.is_success() {
                return Ok(());
            }
            Err(answer.json::<Problem>().await.map(|p| p.error).unwrap_or_else(|_| format!("the server answered {}", status.as_u16())))
        })?;
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).trades.retain(|t| t.id != id);
        Ok(())
    }
}

/// An answer other than the one asked for.
enum Trouble {
    Conflict,
    Gone,
    Other(String),
}

impl From<Trouble> for String {
    fn from(t: Trouble) -> String {
        match t {
            Trouble::Conflict => "the server has another version".into(),
            Trouble::Gone => "the server doesn't have that character".into(),
            Trouble::Other(e) => e,
        }
    }
}

/// A thing that's in use on both sides: players change it on the web, and the
/// GM here. What was done there is taken over as differences.
trait Both: Clone + Send + Sync {
    /// Its route: `/api/sync/<path>`.
    const PATH: &'static str;
    /// What the log calls what players do with it.
    const NEWS: &'static str;
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    /// The character or store whose pages here show it.
    fn shown_with(&self) -> &str;
    fn text(&self) -> String;
    fn read(text: &str) -> Result<Self, DbError>;
    /// `self`, with what was done on the web between `was` and `there`.
    fn with(&self, was: &Self, there: &Self) -> Self;
    fn load(db: &Db, id: &str) -> impl Future<Output = Result<Self, DbError>> + Send;
    fn agreed(db: &Db, host: &str) -> impl Future<Output = Result<HashMap<String, String>, DbError>> + Send;
    /// Notes what it is there and, with (as it was, as it is now), saves it here.
    fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(&Self, &Self)>) -> impl Future<Output = Result<(), DbError>> + Send;
    fn forget(db: &Db, id: &str, host: &str) -> impl Future<Output = Result<(), DbError>> + Send;
}

impl Both for Store {
    const PATH: &'static str = "stores";
    const NEWS: &'static str = "what was traded on the web";
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn shown_with(&self) -> &str {
        &self.id
    }
    fn text(&self) -> String {
        store_text(self)
    }
    fn read(text: &str) -> Result<Store, DbError> {
        store_from_text(text)
    }
    fn with(&self, was: &Store, there: &Store) -> Store {
        with_trades(self, was, there)
    }
    async fn load(db: &Db, id: &str) -> Result<Store, DbError> {
        db.store(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_stores(host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(&Store, &Store)>) -> Result<(), DbError> {
        // (its own `rev` says whether it's still as it was)
        db.agree_store(id, host, text, now.map(|(_, now)| now)).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed(id, host).await
    }
}

impl Both for PartyNpc {
    const PATH: &'static str = "companions";
    const NEWS: &'static str = "what its player did on the web";
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        PartyNpc::name(self)
    }
    fn shown_with(&self) -> &str {
        self.owner_id.as_deref().filter(|_| self.role != NpcRole::Npc).unwrap_or(&self.party_id)
    }
    fn text(&self) -> String {
        companion_text(self)
    }
    fn read(text: &str) -> Result<PartyNpc, DbError> {
        companion_from_text(text)
    }
    fn with(&self, was: &PartyNpc, there: &PartyNpc) -> PartyNpc {
        with_play(self, was, there)
    }
    async fn load(db: &Db, id: &str) -> Result<PartyNpc, DbError> {
        db.companion(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_companions(host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(&PartyNpc, &PartyNpc)>) -> Result<(), DbError> {
        db.agree_companion(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_companion(id, host).await
    }
}

/// A thing the GM runs on both sides: either makes it, changes it and deletes
/// it. (For `Both`, players only change what the GM's app sent.)
trait Run: Clone + Send + Sync {
    /// Its route: `/api/sync/<path>`.
    const PATH: &'static str;
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn text(&self) -> String;
    fn read(text: &str) -> Result<Self, DbError>;
    /// `self`, with what was done on the web between `was` and `there`.
    fn with(&self, was: &Self, there: &Self) -> Self;
    /// The ids of a party's.
    fn of_party(db: &Db, party: &str) -> impl Future<Output = Result<Vec<String>, DbError>> + Send;
    fn load(db: &Db, id: &str) -> impl Future<Output = Result<Self, DbError>> + Send;
    fn agreed(db: &Db, host: &str) -> impl Future<Output = Result<HashMap<String, String>, DbError>> + Send;
    /// Notes what it is there and, with (as it was here, as it is now), saves it.
    fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Self>, &Self)>) -> impl Future<Output = Result<(), DbError>> + Send;
    fn forget(db: &Db, id: &str, host: &str) -> impl Future<Output = Result<(), DbError>> + Send;
    fn delete(db: &Db, id: &str) -> impl Future<Output = Result<(), DbError>> + Send;
}

impl Run for Fight {
    const PATH: &'static str = "fights";
    fn id(&self) -> &str {
        &self.enc.id
    }
    fn name(&self) -> &str {
        &self.enc.name
    }
    fn text(&self) -> String {
        fight_text(self)
    }
    fn read(text: &str) -> Result<Fight, DbError> {
        fight_from_text(text)
    }
    fn with(&self, was: &Fight, there: &Fight) -> Fight {
        with_moves(self, was, there)
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(db.encounters(party).await?.into_iter().map(|x| x.id).collect())
    }
    async fn load(db: &Db, id: &str) -> Result<Fight, DbError> {
        db.fight(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_fights(host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Fight>, &Fight)>) -> Result<(), DbError> {
        db.agree_fight(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_fight(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_encounter(id).await
    }
}

impl Run for Town {
    const PATH: &'static str = "settlements";
    fn id(&self) -> &str {
        &self.s.id
    }
    fn name(&self) -> &str {
        &self.s.name
    }
    fn text(&self) -> String {
        town_text(self)
    }
    fn read(text: &str) -> Result<Town, DbError> {
        town_from_text(text)
    }
    fn with(&self, was: &Town, there: &Town) -> Town {
        with_news(self, was, there)
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(db.settlements(party).await?.into_iter().map(|x| x.id).collect())
    }
    async fn load(db: &Db, id: &str) -> Result<Town, DbError> {
        db.town(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_places(PlaceKind::Settlement, host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Town>, &Town)>) -> Result<(), DbError> {
        db.agree_town(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_place(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_settlement(id).await
    }
}

impl Run for FactionRecord {
    const PATH: &'static str = "factions";
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn text(&self) -> String {
        faction_text(self)
    }
    fn read(text: &str) -> Result<FactionRecord, DbError> {
        faction_from_text(text)
    }
    fn with(&self, was: &FactionRecord, there: &FactionRecord) -> FactionRecord {
        with_deeds(self, was, there)
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(db.factions(party).await?.into_iter().map(|x| x.id).collect())
    }
    async fn load(db: &Db, id: &str) -> Result<FactionRecord, DbError> {
        db.faction(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_places(PlaceKind::Faction, host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&FactionRecord>, &FactionRecord)>) -> Result<(), DbError> {
        db.agree_faction(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_place(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_faction(id).await
    }
}

impl Run for Location {
    const PATH: &'static str = "locations";
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn text(&self) -> String {
        location_text(self)
    }
    fn read(text: &str) -> Result<Location, DbError> {
        location_from_text(text)
    }
    fn with(&self, was: &Location, there: &Location) -> Location {
        with_searches(self, was, there)
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(outer_first(db.locations(party).await?).into_iter().map(|x| x.id).collect())
    }
    async fn load(db: &Db, id: &str) -> Result<Location, DbError> {
        db.location(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_places(PlaceKind::Location, host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Location>, &Location)>) -> Result<(), DbError> {
        db.agree_location(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_place(id, host).await
    }
    /// (what's inside it that was deleted too comes before it)
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_location_only(id).await
    }
}

/// A party always has one; its id is the party's.
impl Run for Deck {
    const PATH: &'static str = "decks";
    fn id(&self) -> &str {
        &self.party_id
    }
    fn name(&self) -> &str {
        "the encounter deck"
    }
    fn text(&self) -> String {
        deck_text(self)
    }
    fn read(text: &str) -> Result<Deck, DbError> {
        deck_from_text(text)
    }
    fn with(&self, was: &Deck, there: &Deck) -> Deck {
        with_draws(self, was, there)
    }
    async fn of_party(_: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(vec![party.to_string()])
    }
    async fn load(db: &Db, id: &str) -> Result<Deck, DbError> {
        db.deck(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_places(PlaceKind::Deck, host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Deck>, &Deck)>) -> Result<(), DbError> {
        db.agree_deck(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_place(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.set_deck_out(id, &[]).await
    }
}

struct Worker {
    db: Db,
    http: reqwest::Client,
    address: String,
    key: String,
    shared: Arc<Shared>,
    /// What was last sent.
    owners: Option<Owners>,
    /// For the names of what's in a trunk; read again now and then.
    goods: Option<Goods>,
    /// The NPCs of the codex and their version; read again now and then.
    codex: Option<(String, String)>,
    /// `GmTables`, the same way.
    tables: Option<(String, String)>,
    game_looked: Option<Instant>,
    every: Duration,
}

fn text<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

impl Worker {
    fn note(&self, line: String) {
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).note(line);
    }

    async fn send<T: DeserializeOwned>(&self, request: reqwest::RequestBuilder) -> Result<T, Trouble> {
        let other = |e: reqwest::Error| Trouble::Other(format!("can't reach the server: {}", e.without_url()));
        let answer = request.bearer_auth(&self.key).send().await.map_err(other)?;
        let status = answer.status();
        if status.is_success() {
            return answer.json().await.map_err(other);
        }
        Err(match status.as_u16() {
            409 => Trouble::Conflict,
            404 => Trouble::Gone,
            n => Trouble::Other(answer.json::<Problem>().await.map(|p| p.error).unwrap_or_else(|_| format!("the server answered {n}"))),
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/sync{path}", self.address)
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Trouble> {
        self.send(self.http.get(self.url(path))).await
    }

    async fn put<T: DeserializeOwned>(&self, path: &str, body: &impl Serialize) -> Result<T, Trouble> {
        self.send(self.http.put(self.url(path)).json(body)).await
    }

    async fn round(&mut self) -> Result<(), String> {
        let online = self.shared.parties.lock().unwrap_or_else(|e| e.into_inner()).clone();
        self.game_data().await?;
        self.send_owners(&online).await?;
        let list: SyncList = self.get("/characters").await?;
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).trades = list.trades.clone();
        let (stores, companions, pages, ap) = (list.stores.clone(), list.companions.clone(), list.pages.clone(), list.ap.clone());
        let (fights, codex) = (list.fights.clone(), list.codex.clone());
        let (settlements, factions) = (list.settlements.clone(), list.factions.clone());
        let (locations, decks, tables) = (list.locations.clone(), list.decks.clone(), list.tables.clone());
        // (one kind of trouble shouldn't hold up the other)
        let characters = self.characters(&online, list).await;
        let stores = self.stores(&online, &stores).await;
        let companions = self.companions(&online, &companions).await;
        let pages = self.pages(&online, &pages).await;
        let ap = self.action_points(&online, &ap).await;
        let fights = self.run_by_gm::<Fight>(&online, &fights).await;
        let settlements = self.run_by_gm::<Town>(&online, &settlements).await;
        let factions = self.run_by_gm::<FactionRecord>(&online, &factions).await;
        let locations = self.run_by_gm::<Location>(&online, &locations).await;
        let decks = self.run_by_gm::<Deck>(&online, &decks).await;
        let codex = self.send_codex(codex.as_deref()).await;
        let tables = self.send_tables(tables.as_deref()).await;
        characters.and(stores).and(companions).and(pages).and(ap).and(fights).and(settlements).and(factions).and(locations).and(decks).and(codex).and(tables)
    }

    /// Everything of a kind that players use on the web. `open`: what's theirs
    /// to use now; the rest is taken off the server.
    async fn both_sides<T: Both>(&self, open: Vec<T>, there: &[(String, String)]) -> Result<(), String> {
        let host = self.host();
        let agreed = T::agreed(&self.db, &host).await.map_err(text)?;
        let mut trouble = Ok(());
        for (id, rev) in there.iter().filter(|(id, _)| !open.iter().any(|t| t.id() == id)) {
            // closed here: first what was still done there
            let done = match T::load(&self.db, id).await {
                Ok(s) => match self.take_over(&s, rev, agreed.get(id).map(String::as_str), &host).await {
                    // the GM is saving it: the next round
                    Err(e) if e == DbError::Conflict.to_string() => continue,
                    done => done.map(|_| ()),
                },
                Err(DbError::NotFound(_)) => Ok(()),
                Err(e) => Err(e.to_string()),
            };
            let done = match done {
                Ok(()) => match self.send::<serde_json::Value>(self.http.delete(self.url(&format!("/{}/{id}/{rev}", T::PATH)))).await {
                    Ok(_) | Err(Trouble::Gone) => T::forget(&self.db, id, &host).await.map_err(text),
                    // changed just now: the next round has it
                    Err(Trouble::Conflict) => Ok(()),
                    Err(e) => Err(e.into()),
                },
                e => e,
            };
            trouble = trouble.and(done);
        }
        for t in &open {
            let rev = there.iter().find(|(id, _)| id == t.id()).map(|(_, rev)| rev.as_str());
            let done = self.one_of_both(t, rev, agreed.get(t.id()).map(String::as_str), &host).await;
            trouble = trouble.and(done.map_err(|e| format!("{}: {e}", t.name())));
        }
        trouble
    }

    /// Takes over what was done on the web since both sides agreed. The thing
    /// as it is here now, and as it was there; `None` when there's nothing new.
    async fn take_over<T: Both>(&self, s: &T, rev: &str, agreed: Option<&str>, host: &str) -> Result<Option<(T, String)>, String> {
        if agreed.is_some_and(|a| store_rev(a) == rev) || store_rev(&s.text()) == rev {
            return Ok(None);
        }
        let doc: SharedDoc = self.get(&format!("/{}/{}", T::PATH, s.id())).await?;
        let there = T::read(&doc.text).map_err(text)?;
        // when nobody remembers, the web's is the one in use
        let was = agreed.and_then(|a| T::read(a).ok()).unwrap_or_else(|| s.clone());
        let now = s.with(&was, &there);
        T::agree(&self.db, s.id(), host, &doc.text, Some((s, &now))).await.map_err(text)?;
        crate::mark_changed(s.shown_with());
        self.note(format!("{}: took over {}", s.name(), T::NEWS));
        Ok(Some((now, doc.text)))
    }

    async fn one_of_both<T: Both>(&self, s: &T, rev: Option<&str>, agreed: Option<&str>, host: &str) -> Result<(), String> {
        let (mut now, mut base) = (s.text(), rev.map(String::from));
        if let Some(rev) = rev {
            match self.take_over(s, rev, agreed, host).await {
                Ok(Some((taken, there))) => (now, base) = (taken.text(), Some(store_rev(&there))),
                Ok(None) => {}
                // the GM is saving it: the next round
                Err(e) if e == DbError::Conflict.to_string() => return Ok(()),
                Err(e) => return Err(e),
            }
        }
        if base.as_deref() != Some(store_rev(&now).as_str()) {
            let doc = SharedDoc { text: now.clone(), base_rev: base };
            match self.put::<serde_json::Value>(&format!("/{}/{}", T::PATH, s.id()), &doc).await {
                Err(Trouble::Conflict) => return Ok(()),
                other => other?,
            };
        } else if agreed == Some(now.as_str()) {
            return Ok(());
        }
        T::agree(&self.db, s.id(), host, &now, None).await.map_err(text)
    }

    /// The stores that are open to the players of the parties online.
    async fn stores(&self, online: &HashSet<String>, there: &[(String, String)]) -> Result<(), String> {
        let mut open = Vec::new();
        for party in online {
            open.extend(self.db.stores(party).await.map_err(text)?.into_iter().filter(|s| s.visible));
        }
        self.both_sides(open, there).await
    }

    /// The companions and allies of the characters online (8.8.0), and the
    /// parties' recurring NPCs, for the GM's fights (8.11.0). No player sees
    /// those: they follow nobody there.
    async fn companions(&self, online: &HashSet<String>, there: &[(String, String)]) -> Result<(), String> {
        let characters = self.db.list_characters().await.map_err(text)?;
        let mut open = Vec::new();
        for party in online {
            let npcs = self.db.party_npcs(party).await.map_err(text)?;
            open.extend(npcs.into_iter().filter(|n| n.role == NpcRole::Npc || characters.iter().any(|c| c.party_id == *party && n.owner_id.as_ref() == Some(&c.id))));
        }
        self.both_sides(open, there).await
    }

    /// Action points: spent and gained here and on the web (8.10.0).
    async fn action_points(&self, online: &HashSet<String>, there: &[(String, Ap)]) -> Result<(), String> {
        let host = self.host();
        let agreed = self.db.agreed_ap(&host).await.map_err(text)?;
        for (party, there) in there.iter().filter(|(id, _)| online.contains(id)) {
            let here = self.db.load_party_ap(party).await.map_err(text)?;
            let was = agreed.get(party).copied();
            // (the first time, the GM's are the ones in use)
            let now = match was {
                Some(was) if was != *there && here != *there => with_ap(here, was, *there, self.db.party_ap_max(party).await.map_err(text)?),
                _ => here,
            };
            if now != here {
                match self.db.agree_ap(party, &host, *there, Some((here, now))).await {
                    // the GM is using them: the next round
                    Err(DbError::Conflict) => continue,
                    done => done.map_err(text)?,
                }
                crate::mark_changed(party);
            }
            if now != *there {
                match self.put::<serde_json::Value>(&format!("/ap/{party}"), &SharedAp { was: *there, now }).await {
                    Err(Trouble::Conflict) => continue,
                    done => done?,
                };
            }
            if was != Some(now) {
                self.db.agree_ap(party, &host, now, None).await.map_err(text)?;
            }
        }
        Ok(())
    }

    /// What the GM runs here and on the web: fights (8.11.0), settlements and
    /// factions (8.12.0), places to scavenge and the encounter deck (8.13.0).
    async fn run_by_gm<T: Run>(&self, online: &HashSet<String>, there: &[(String, String, String)]) -> Result<(), String> {
        let host = self.host();
        let mut agreed = T::agreed(&self.db, &host).await.map_err(text)?;
        let mut here = Vec::new();
        let parties = self.db.load_parties().await.map_err(text)?;
        for party in &parties {
            here.extend(T::of_party(&self.db, &party.id).await.map_err(text)?.into_iter().map(|id| (id, party.id.clone())));
        }
        let mut trouble = Ok(());
        for (id, party, rev) in there {
            // (one of a party that's gone here is gone with it)
            let was = agreed.remove(id).or_else(|| (!parties.iter().any(|p| p.id == *party)).then(String::new));
            let done = self.one_there::<T>(id, party, rev, here.iter().any(|(h, _)| h == id), was, online.contains(party), &host).await;
            trouble = trouble.and(done);
        }
        for (id, _) in here.iter().filter(|(id, party)| online.contains(party) && !there.iter().any(|(t, ..)| t == id)) {
            let done = async {
                let f = T::load(&self.db, id).await.map_err(text)?;
                self.send_one(&f, None, &host).await
            };
            agreed.remove(id);
            trouble = trouble.and(done.await);
        }
        // neither side has these
        for id in agreed.keys().filter(|id| !here.iter().any(|(h, _)| h == *id)) {
            T::forget(&self.db, id, &host).await.map_err(text)?;
        }
        trouble
    }

    async fn send_one<T: Run>(&self, f: &T, base_rev: Option<String>, host: &str) -> Result<(), String> {
        let now = f.text();
        match self.put::<serde_json::Value>(&format!("/{}/{}", T::PATH, f.id()), &SharedDoc { text: now.clone(), base_rev }).await {
            // changed there just now: the next round
            Err(Trouble::Conflict) => Ok(()),
            done => {
                done?;
                T::agree(&self.db, f.id(), host, &now, None).await.map_err(text)
            }
        }
    }

    /// One the server has, or had until it was deleted there.
    #[allow(clippy::too_many_arguments)]
    async fn one_there<T: Run>(&self, id: &str, party: &str, rev: &str, is_here: bool, agreed: Option<String>, online: bool, host: &str) -> Result<(), String> {
        let here = if is_here { Some(T::load(&self.db, id).await.map_err(text)?) } else { None };
        let deleted = rev == DELETED;
        if let (true, Some(f)) = (deleted, &here) {
            // the GM went on with it here: it stays
            if online && agreed.as_deref() != Some(f.text().as_str()) {
                return self.send_one(f, Some(rev.into()), host).await;
            }
            if online {
                T::delete(&self.db, id).await.map_err(text)?;
                crate::mark_changed(party);
                self.note(format!("{} was deleted on the web", f.name()));
            }
        }
        // new on the web, or changed there
        let known = agreed.as_deref().map(store_rev);
        let mut base = rev.to_string();
        let mut now = here.clone();
        if !deleted && (here.is_some() || agreed.is_none()) && known.as_deref() != Some(rev) && here.as_ref().map(|f| store_rev(&f.text())).as_deref() != Some(rev) {
            let doc: SharedDoc = match self.get(&format!("/{}/{id}", T::PATH)).await {
                Err(Trouble::Gone) => return Ok(()),
                doc => doc?,
            };
            let there = T::read(&doc.text).map_err(text)?;
            let taken = match &here {
                // (when nobody remembers, the web's is the one in use)
                Some(f) => f.with(&agreed.as_deref().and_then(|a| T::read(a).ok()).unwrap_or_else(|| f.clone()), &there),
                None => there,
            };
            match T::agree(&self.db, id, host, &doc.text, Some((here.as_ref(), &taken))).await {
                // the GM is using it: the next round
                Err(DbError::Conflict) => return Ok(()),
                done => done.map_err(text)?,
            }
            crate::mark_changed(party);
            if here.is_none() {
                self.note(format!("{} came from the web", taken.name()));
            }
            base = store_rev(&doc.text);
            now = Some(taken);
        }
        match now.filter(|_| online && !deleted) {
            Some(f) if store_rev(&f.text()) != base => self.send_one(&f, Some(base), host).await,
            Some(f) => match f.text() {
                now if agreed.as_deref() != Some(now.as_str()) => T::agree(&self.db, id, host, &now, None).await.map_err(text),
                _ => Ok(()),
            },
            // deleted on either side, or the party isn't online any more
            None => match self.send::<serde_json::Value>(self.http.delete(self.url(&format!("/{}/{id}/{base}", T::PATH)))).await {
                Ok(_) | Err(Trouble::Gone) => T::forget(&self.db, id, host).await.map_err(text),
                Err(Trouble::Conflict) => Ok(()),
                Err(e) => Err(e.into()),
            },
        }
    }

    /// The NPCs of the codex, for the GM's fights on the web (8.11.0).
    async fn send_codex(&mut self, there: Option<&str>) -> Result<(), String> {
        if self.codex.is_none() {
            let npcs = serde_json::to_string(&self.db.codex().await.map_err(text)?).map_err(text)?;
            self.codex = Some((store_rev(&npcs), npcs));
        }
        let Some((rev, npcs)) = &self.codex else { return Ok(()) };
        if there != Some(rev.as_str()) {
            let _: serde_json::Value = self.send(self.http.put(self.url("/codex")).body(npcs.clone())).await?;
        }
        Ok(())
    }

    /// What the GM's pages roll on (8.13.0).
    async fn send_tables(&mut self, there: Option<&str>) -> Result<(), String> {
        if self.tables.is_none() {
            let tables = serde_json::to_string(&self.db.gm_tables().await.map_err(text)?).map_err(text)?;
            self.tables = Some((store_rev(&tables), tables));
        }
        let Some((rev, tables)) = &self.tables else { return Ok(()) };
        if there != Some(rev.as_str()) {
            let _: serde_json::Value = self.send(self.http.put(self.url("/tables")).body(tables.clone())).await?;
        }
        Ok(())
    }

    /// What the parties online see and only the GM changes, here: vehicles
    /// (8.8.0).
    async fn pages(&mut self, online: &HashSet<String>, there: &[(String, String)]) -> Result<(), String> {
        for party in online {
            let mut page = PartyPage::default();
            if self.goods.is_none() {
                self.goods = Some(self.db.load_goods().await.map_err(text)?);
            }
            let Some(goods) = &self.goods else { continue };
            for v in self.db.party_vehicles(party).await.map_err(text)?.into_iter().filter(|v| v.visible) {
                let trunk = self.db.store(&v.id).await.map(|s| s.stock).unwrap_or_default();
                let characters = self.db.list_characters().await.map_err(text)?;
                page.vehicles.push(crate::server::vehicle_view(v, &trunk, goods, |id| characters.iter().find(|c| c.id == id).map(|c| c.name.clone())));
            }
            let now = serde_json::to_string(&page).map_err(text)?;
            let known = there.iter().find(|(id, _)| id == party).map(|(_, rev)| rev.as_str());
            if known != Some(store_rev(&now).as_str()) && (known.is_some() || page != PartyPage::default()) {
                self.put::<serde_json::Value>(&format!("/pages/{party}"), &page).await?;
            }
        }
        Ok(())
    }

    async fn game_data(&mut self) -> Result<(), String> {
        if self.game_looked.is_some_and(|t| t.elapsed() < self.every * GAME_EVERY) {
            return Ok(());
        }
        let info: ServerInfo = match self.get("").await {
            Err(Trouble::Gone) => return Err("there's no fallout_2d20 server at that address".into()),
            other => other?,
        };
        let ours = self.db.version().await.map_err(text)?;
        if info.db_version != ours {
            let older = if info.db_version < ours { "the server" } else { "this app" };
            return Err(format!("the server (version {}) and this app (version {}) have to be the same version: update {older}", info.version, crate::app_version()));
        }
        if info.game_rev != Some(self.db.game_data_rev().await.map_err(text)?) {
            let scratch = std::env::temp_dir().join(format!("fallout_2d20-{}.db", fallout_db::new_id()));
            let bytes = self.db.game_data(&scratch).await.map_err(text)?;
            let _: serde_json::Value = self.send(self.http.put(self.url("/game")).body(bytes)).await?;
            self.note("sent the game data".into());
            // the server may be a new one
            self.owners = None;
        }
        self.goods = None;
        self.codex = None;
        self.tables = None;
        self.game_looked = Some(Instant::now());
        Ok(())
    }

    async fn send_owners(&mut self, online: &HashSet<String>) -> Result<(), String> {
        let players = self.db.load_players().await.map_err(text)?;
        let mut owners = Owners { players: players.into_iter().map(|p| Named { id: p.id, name: p.username }).collect(), parties: Vec::new() };
        for p in self.db.load_parties().await.map_err(text)? {
            if online.contains(&p.id) {
                owners.parties.push(PartyInfo {
                    sourcebooks: p.sourcebook_ids,
                    specific_junk: self.db.specific_junk(&p.id).await.map_err(text)?,
                    parched: self.db.parched(&p.id).await.map_err(text)?,
                    id: p.id,
                    name: p.name,
                });
            }
        }
        if self.owners.as_ref() != Some(&owners) {
            let _: serde_json::Value = self.put("/owners", &owners).await?;
            self.owners = Some(owners);
        }
        Ok(())
    }

    fn host(&self) -> String {
        format!("web:{}", self.address)
    }

    /// Notes that both sides are the same now: `rev` there, `hash` here, and
    /// whose it is and the party it's in.
    async fn link(&self, id: &str, rev: String, hash: String, (player, party): (&str, &str)) -> Result<(), String> {
        let link = RemoteLink {
            character_id: id.into(),
            host: self.host(),
            synced_hash: hash,
            remote_party_id: party.into(),
            remote_party: String::new(),
            remote_player_id: player.into(),
            remote_rev: rev,
            offer_pending: false,
        };
        self.db.save_remote_link(&link).await.map_err(text)
    }

    /// Takes over the server's copy, unless the one here was changed since it
    /// read as `was`; then the next round puts them together.
    async fn adopt(&self, id: &str, sheet: &str, rev: String, was: Option<&str>) -> Result<(), String> {
        let here = self.db.load_character(id).await.map_err(text)?;
        if was.is_some_and(|w| w != fingerprint(&here)) {
            return Ok(());
        }
        let r = record_from_sync(sheet, id, &here.player_id, &here.party_id).map_err(text)?;
        self.db.replace_character(&r).await.map_err(text)?;
        let now = self.db.load_character(id).await.map_err(text)?;
        self.link(id, rev, fingerprint(&now), (&now.player_id, &now.party_id)).await?;
        crate::mark_changed(id);
        Ok(())
    }

    async fn characters(&self, online: &HashSet<String>, list: SyncList) -> Result<(), String> {
        let host = self.host();
        let links: Vec<RemoteLink> = self.db.remote_links().await.map_err(text)?.into_iter().filter(|l| l.host == host).collect();
        let link_of = |id: &str| links.iter().find(|l| l.character_id == id);
        let local = self.db.list_characters().await.map_err(text)?;
        let mut trouble = None;
        // one that doesn't work out shouldn't hold up the rest
        let mut keep = |name: &str, done: Result<(), String>| {
            if let Err(e) = done {
                trouble.get_or_insert(format!("{name}: {e}"));
            }
        };
        for c in &local {
            let there = list.characters.iter().find(|t| t.id == c.id);
            let link = link_of(&c.id);
            // made on the web in no party, it stays in step from there
            let theirs = online.contains(&c.party_id) || (c.party_id == NIL_ID && link.is_some());
            let done = if theirs {
                let deleted = list.deleted.iter().find(|(id, _)| *id == c.id).map(|(_, by)| by.as_str());
                self.keep_in_step(c, there, link, deleted, online).await
            } else if link.is_some() {
                self.take_offline(c, there.is_some()).await
            } else {
                Ok(())
            };
            keep(&c.name, done);
        }
        let decided = std::mem::take(&mut *self.shared.decided.lock().unwrap_or_else(|e| e.into_inner()));
        let mut missing = Vec::new();
        for t in list.characters.iter().filter(|t| !local.iter().any(|c| c.id == t.id)) {
            let word = decided.iter().find(|(id, _)| *id == t.id).map(|(_, w)| *w);
            match (t.seen, word) {
                (true, None) => missing.push((t.id.clone(), t.name.clone())),
                (true, Some(Missing::DeleteThere)) => {
                    let done: Result<serde_json::Value, _> = self.send(self.http.delete(self.url(&format!("/characters/{}", t.id)))).await;
                    keep(&t.name, done.map(|_| ()).map_err(String::from));
                }
                _ => keep(&t.name, self.fetch(&t.id).await),
            }
        }
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).missing = missing;
        trouble.map_or(Ok(()), Err)
    }

    /// One the server has and this computer doesn't.
    async fn fetch(&self, id: &str) -> Result<(), String> {
        let doc: CharacterDoc = self.get(&format!("/characters/{id}")).await?;
        let known = |ids: Vec<String>, id: &str| if ids.iter().any(|x| x == id) { id.to_string() } else { NIL_ID.to_string() };
        let players = self.db.load_players().await.map_err(text)?.into_iter().map(|p| p.id).collect();
        let parties = self.db.load_parties().await.map_err(text)?.into_iter().map(|p| p.id).collect();
        let r = record_from_sync(&doc.text, id, &known(players, &doc.player_id), &known(parties, &doc.party_id)).map_err(text)?;
        self.db.insert_character(&r).await.map_err(text)?;
        let now = self.db.load_character(id).await.map_err(text)?;
        self.link(id, doc.rev, fingerprint(&now), (&now.player_id, &now.party_id)).await?;
        self.note(format!("{} came from the web", r.name));
        Ok(())
    }

    async fn take_offline(&self, c: &CharacterSummary, there: bool) -> Result<(), String> {
        if there {
            let _: serde_json::Value = self.send(self.http.delete(self.url(&format!("/characters/{}", c.id)))).await?;
        }
        self.db.remove_remote_link(&c.id).await.map_err(text)?;
        self.note(format!("{} is no longer online", c.name));
        Ok(())
    }

    async fn keep_in_step(&self, c: &CharacterSummary, there: Option<&SyncLine>, link: Option<&RemoteLink>, deleted: Option<&str>, online: &HashSet<String>) -> Result<(), String> {
        let Some(there) = there else {
            if let (Some(by), Some(_)) = (deleted, link) {
                self.db.set_character_owner(&c.id, &c.player_id, NIL_ID).await.map_err(text)?;
                self.db.remove_remote_link(&c.id).await.map_err(text)?;
                crate::mark_changed(&c.id);
                self.note(format!("{} was deleted on the web by {by}: yours is in \"no party\" now", c.name));
                return Ok(());
            }
            return self.upload(c).await;
        };
        let path = format!("/characters/{}", c.id);
        let c = &self.moved(c, there, link, online).await?;
        if there.player_id != c.player_id || there.party_id != c.party_id {
            let place = Placed { player_id: c.player_id.clone(), party_id: c.party_id.clone(), text: None };
            let _: Saved = self.put(&format!("{path}/place"), &place).await?;
        }
        if let Some(l) = link.filter(|l| (&l.remote_player_id, &l.remote_party_id) != (&c.player_id, &c.party_id)) {
            self.link(&c.id, l.remote_rev.clone(), l.synced_hash.clone(), (&c.player_id, &c.party_id)).await?;
        }
        let here = self.db.load_character(&c.id).await.map_err(text)?;
        let hash = fingerprint(&here);
        let Some(link) = link else {
            return self.meet(c, &sync_text(&here), &hash).await;
        };
        if hash != link.synced_hash {
            let save = Save { text: sync_text(&here), base_rev: link.remote_rev.clone() };
            let saved: Saved = match self.put(&path, &save).await {
                Err(Trouble::Conflict) => return self.meet(c, &save.text, &hash).await,
                other => other?,
            };
            return self.sent(c, saved, hash).await;
        }
        if there.rev != link.remote_rev {
            let doc: CharacterDoc = self.get(&path).await?;
            return self.adopt(&c.id, &doc.text, doc.rev, Some(&hash)).await;
        }
        Ok(())
    }

    /// Takes over the player and party a GM chose on the web (8.6.0), if they
    /// weren't changed here since both sides agreed, and are known here.
    async fn moved(&self, c: &CharacterSummary, there: &SyncLine, link: Option<&RemoteLink>, online: &HashSet<String>) -> Result<CharacterSummary, String> {
        let mut now = c.clone();
        let Some(link) = link else { return Ok(now) };
        if there.player_id != c.player_id {
            // (before 8.6 it wasn't written down: then only a first player is news)
            let was = if link.remote_player_id.is_empty() { NIL_ID } else { &link.remote_player_id };
            let players = self.db.load_players().await.map_err(text)?;
            if let Some(p) = players.into_iter().find(|p| p.id == there.player_id && was == c.player_id) {
                (now.player_id, now.player) = (p.id, p.username);
            }
        }
        // (in a party that isn't online here it would be taken off the web)
        if there.party_id != c.party_id && link.remote_party_id == c.party_id && (online.contains(&there.party_id) || there.party_id == NIL_ID) {
            let parties = self.db.load_parties().await.map_err(text)?;
            if let Some(p) = parties.into_iter().find(|p| p.id == there.party_id) {
                (now.party_id, now.party) = (p.id, p.name);
            }
        }
        if (&now.player_id, &now.party_id) != (&c.player_id, &c.party_id) {
            self.db.set_character_owner(&c.id, &now.player_id, &now.party_id).await.map_err(text)?;
            crate::mark_changed(&c.id);
            self.note(format!("{} was moved on the web: {}, {}", c.name, now.player, now.party));
        }
        Ok(now)
    }

    async fn upload(&self, c: &CharacterSummary) -> Result<(), String> {
        let here = self.db.load_character(&c.id).await.map_err(text)?;
        let place = Placed { player_id: c.player_id.clone(), party_id: c.party_id.clone(), text: Some(sync_text(&here)) };
        let saved: Saved = self.put(&format!("/characters/{}/place", c.id), &place).await?;
        self.note(format!("{} is online", c.name));
        self.sent(c, saved, fingerprint(&here)).await
    }

    /// The one that read as `hash` has arrived. The server says what became of
    /// it when that's something else.
    async fn sent(&self, c: &CharacterSummary, saved: Saved, hash: String) -> Result<(), String> {
        match saved.text {
            Some(sheet) => self.adopt(&c.id, &sheet, saved.rev, Some(&hash)).await,
            None => self.link(&c.id, saved.rev, hash, (&c.player_id, &c.party_id)).await,
        }
    }

    /// Both sides have it, and nothing says which changed. The server's is the
    /// one in use; if this one differs it's kept beside it.
    async fn meet(&self, c: &CharacterSummary, sheet: &str, hash: &str) -> Result<(), String> {
        let doc: CharacterDoc = self.get(&format!("/characters/{}", c.id)).await?;
        let same = record_from_sync(&doc.text, &c.id, &c.player_id, &c.party_id).map_err(text)?;
        if sync_text(&same) != sheet {
            let copy = self.db.duplicate_character(&c.id).await.map_err(text)?;
            self.db.set_character_owner(&copy, &c.player_id, NIL_ID).await.map_err(text)?;
            self.note(format!("{} was different on the web: that one is used now, and yours is kept as a copy in \"no party\"", c.name));
        }
        self.adopt(&c.id, &doc.text, doc.rev, Some(hash)).await
    }
}

#[cfg(test)]
mod tests {
    use super::clean_address;

    #[test]
    fn addresses_as_people_type_them() {
        assert_eq!(clean_address(" fallout.example.org/ ").unwrap(), "https://fallout.example.org");
        assert_eq!(clean_address("https://fallout.example.org:8443").unwrap(), "https://fallout.example.org:8443");
        assert_eq!(clean_address("http://localhost:8420").unwrap(), "http://localhost:8420");
        for wrong in ["http://fallout.example.org", "https://a.example/b", "ftp://a.example", "", "https://me@a.example"] {
            assert!(clean_address(wrong).is_err(), "{wrong}");
        }
    }
}
