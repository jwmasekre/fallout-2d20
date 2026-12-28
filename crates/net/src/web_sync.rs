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
//! The party's vehicles go both ways too (8.18.0).

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{de::DeserializeOwned, Serialize};
use tokio::runtime::Runtime;
use tokio::sync::watch;

use fallout_core::campaign::Outline;
use fallout_db::{ItemChange, NpcChange, TableChange, GmChange, GmStep,
    ItemDraft, ItemRequest,
    fingerprint, record_from_sync, store_rev, sync_text, with_ap, Ap, CharacterSummary, Db, DbError, Deal,
    Car, Trial, Trip, Deck, FactionRecord, Fellow, Fight, Location, RemoteLink, Store, Town, NIL_ID,
};

use crate::run::Run;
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
    /// Items they made, for the GM to approve (8.17.0).
    pub requests: Vec<ItemRequest>,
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
    /// The game data changed: don't wait to look at it.
    hurry: AtomicBool,
    state: Mutex<WebState>,
    parties: Mutex<HashSet<String>>,
    /// Made on the web, so they're online.
    made: Mutex<Vec<String>>,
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

impl WebSync {
    /// Stops, and waits for what it was in the middle of.
    pub async fn finish(&self) {
        let _ = self.stop.send(true);
        self.stop.closed().await;
    }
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
    let known = runtime.block_on(db.agreed_ap(&host)).unwrap_or_default();
    links.into_iter().filter(|l| l.host == host && l.remote_party_id != NIL_ID).map(|l| l.remote_party_id).chain(known.into_keys()).collect()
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
        let shared = Arc::new(Shared { hurry: Default::default(), state: Default::default(), parties: Mutex::new(parties), made: Default::default(), decided: Default::default() });
        let (stop, mut stopped) = watch::channel(false);
        let (ours, own_key) = (http.clone(), key.trim().to_string());
        let mut worker = Worker { db, http, address: address.clone(), key: key.trim().to_string(), shared: shared.clone(), owners: None, codex: None, tables: None, game_looked: None, every };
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

    /// Parties made on the web since this was asked last; they're online already.
    pub fn made_there(&self) -> Vec<String> {
        std::mem::take(&mut *self.shared.made.lock().unwrap_or_else(|e| e.into_inner()))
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

    /// The GM's answer to an item: as it's approved, or `None` to decline. It's
    /// saved here first, and goes up with the game data.
    pub fn answer_item(&self, runtime: &Runtime, id: &str, approved: Option<&ItemDraft>, words: &str) -> Result<(), String> {
        let body = ItemAnswer { approved: approved.cloned(), words: words.into() };
        self.post(runtime, &format!("/api/sync/item-requests/{id}"), &body)?;
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).requests.retain(|q| q.id != id);
        self.shared.hurry.store(true, Ordering::Relaxed);
        Ok(())
    }

    fn post(&self, runtime: &Runtime, path: &str, body: &impl Serialize) -> Result<(), String> {
        let request = self.http.post(format!("{}{path}", self.address)).bearer_auth(&self.key).timeout(Duration::from_secs(10)).json(body);
        runtime.block_on(async {
            let answer = request.send().await.map_err(|e| format!("can't reach the server: {}", e.without_url()))?;
            let status = answer.status();
            if status.is_success() {
                return Ok(());
            }
            Err(answer.json::<Problem>().await.map(|p| p.error).unwrap_or_else(|_| format!("the server answered {}", status.as_u16())))
        })
    }

    /// The GM's answer: what changes hands, or `None` to decline. The server
    /// makes the trade, and both sides hear of it with the next round.
    pub fn answer_trade(&self, runtime: &Runtime, id: u64, deal: Option<&Deal>, message: &str) -> Result<(), String> {
        let deal = deal.map(|d| (&d.buy, &d.sell, d.caps));
        self.post(runtime, &format!("/api/sync/trades/{id}"), &serde_json::json!({ "deal": deal, "message": message }))?;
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

struct Worker {
    db: Db,
    http: reqwest::Client,
    address: String,
    key: String,
    shared: Arc<Shared>,
    /// What was last sent.
    owners: Option<Owners>,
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

    fn online(&self) -> HashSet<String> {
        self.shared.parties.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    async fn round(&mut self) -> Result<(), String> {
        self.game_data().await?;
        // (after that: a party made on the web is one of them)
        let mut online = self.online();
        self.send_owners(&online).await?;
        let list: SyncList = self.get("/characters").await?;
        if list.changes {
            // (before the characters who have the items)
            self.shared.hurry.store(true, Ordering::Relaxed);
            self.game_data().await?;
            online = self.online();
        }
        {
            let mut s = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
            (s.trades, s.requests) = (list.trades.clone(), list.requests.clone());
        }
        let (travels, tests, campaigns) = (list.travels.clone(), list.tests.clone(), list.campaigns.clone());
        let (stores, companions, vehicles, ap) = (list.stores.clone(), list.companions.clone(), list.vehicles.clone(), list.ap.clone());
        let (fights, codex) = (list.fights.clone(), list.codex.clone());
        let (settlements, factions) = (list.settlements.clone(), list.factions.clone());
        let (locations, decks, tables) = (list.locations.clone(), list.decks.clone(), list.tables.clone());
        // (one kind of trouble shouldn't hold up the other)
        let characters = self.characters(&online, list).await;
        let stores = self.run_by_gm::<Store>(&online, &stores).await;
        let companions = self.run_by_gm::<Fellow>(&online, &companions).await;
        // (before the fights they're in)
        let vehicles = self.run_by_gm::<Car>(&online, &vehicles).await;
        let travels = self.run_by_gm::<Trip>(&online, &travels).await;
        let tests = self.run_by_gm::<Trial>(&online, &tests).await;
        let ap = self.action_points(&online, &ap).await;
        let fights = self.run_by_gm::<Fight>(&online, &fights).await;
        let settlements = self.run_by_gm::<Town>(&online, &settlements).await;
        let factions = self.run_by_gm::<FactionRecord>(&online, &factions).await;
        let locations = self.run_by_gm::<Location>(&online, &locations).await;
        let decks = self.run_by_gm::<Deck>(&online, &decks).await;
        let campaigns = self.run_by_gm::<Outline>(&online, &campaigns).await;
        let codex = self.send_codex(codex.as_deref()).await;
        let tables = self.send_tables(tables.as_deref()).await;
        characters.and(stores).and(companions).and(vehicles).and(travels).and(tests).and(ap).and(fights).and(settlements).and(factions).and(locations).and(decks).and(campaigns).and(codex).and(tables)
    }

    /// Action points: spent and gained here and on the web (8.10.0).
    async fn action_points(&self, online: &HashSet<String>, there: &[(String, Ap)]) -> Result<(), String> {
        let host = self.host();
        let agreed = self.db.agreed_ap(&host).await.map_err(text)?;
        for party in agreed.keys().filter(|id| !online.contains(*id)) {
            self.db.forget_ap(party, &host).await.map_err(text)?;
        }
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
    /// factions (8.12.0), places to scavenge and the encounter deck (8.13.0),
    /// stores and party NPCs (8.15.0), vehicles, journeys and extended tests
    /// (8.18.0), campaigns (8.23.0).
    async fn run_by_gm<T: Run>(&self, online: &HashSet<String>, there: &[(String, String, String)]) -> Result<(), String> {
        let host = self.host();
        let mut agreed = T::agreed(&self.db, &host).await.map_err(text)?;
        let (mut here, mut left_out) = (Vec::new(), HashSet::new());
        let parties = self.db.load_parties().await.map_err(text)?;
        for party in &parties {
            left_out.extend(T::left_out(&self.db, &party.id).await.map_err(text)?);
            here.extend(T::of_party(&self.db, &party.id).await.map_err(text)?.into_iter().map(|id| (id, party.id.clone())));
        }
        // (only a campaign can be for no party)
        here.extend(T::without_party(&self.db).await.map_err(text)?.into_iter().map(|id| (id, String::new())));
        let mut trouble = Ok(());
        for (id, party, rev) in there {
            // (a campaign can go to another party, or to none)
            let party_here = here.iter().find(|(h, _)| h == id).map_or(party, |(_, p)| p);
            let online = online.contains(party) && online.contains(party_here) && !left_out.contains(id);
            // (one of a party that's gone here is gone with it)
            let was = agreed.remove(id).or_else(|| (!parties.iter().any(|p| p.id == *party)).then(String::new));
            let done = self.one_there::<T>(id, party, rev, here.iter().any(|(h, _)| h == id), was, online, &host).await;
            trouble = trouble.and(done);
        }
        for (id, _) in here.iter().filter(|(id, party)| online.contains(party) && !left_out.contains(id) && !there.iter().any(|(t, ..)| t == id)) {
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
                f.shown_with().into_iter().for_each(crate::mark_changed);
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
            here.as_ref().and_then(|f| f.shown_with()).into_iter().chain(taken.shown_with()).for_each(crate::mark_changed);
            if here.is_none() {
                self.note(format!("{} came from the web", taken.name()));
            } else if T::TOLD {
                self.note(format!("{}: took over what changed on the web", taken.name()));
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

    /// Custom items the GM changed in a browser (8.19.0).
    async fn item_changes(&self, changes: &[ItemChange]) -> Result<(), String> {
        if changes.is_empty() {
            return Ok(());
        }
        for c in changes {
            if let Some(why) = self.db.take_item_change(c).await.map_err(text)? {
                self.note(why);
            } else if let Some(d) = c.now.last() {
                self.note(format!("{}: from the web", d.name));
            } else if let Some(d) = c.was.last() {
                self.note(format!("{} was deleted on the web", d.name));
            }
        }
        crate::mark_changed(crate::ITEMS);
        let have: Vec<i64> = changes.iter().map(|c| c.id).collect();
        let _: serde_json::Value = self.put("/item-changes", &have).await?;
        Ok(())
    }

    /// And NPCs of the codex (8.20.0).
    async fn npc_changes(&self, changes: &[NpcChange]) -> Result<(), String> {
        if changes.is_empty() {
            return Ok(());
        }
        for c in changes {
            let name = c.now.as_ref().or(c.was.as_ref()).map(|d| d.name.as_str()).unwrap_or_default();
            self.note(match self.db.take_npc_change(c).await.map_err(text)? {
                Some(why) => why,
                None if c.now.is_some() => format!("{name}: from the web"),
                None => format!("{name} was deleted on the web"),
            });
        }
        crate::mark_changed(crate::NPCS);
        let have: Vec<i64> = changes.iter().map(|c| c.id).collect();
        let _: serde_json::Value = self.put("/npc-changes", &have).await?;
        Ok(())
    }

    /// And tables to roll on (8.21.0).
    async fn table_changes(&self, changes: &[TableChange]) -> Result<(), String> {
        if changes.is_empty() {
            return Ok(());
        }
        for c in changes {
            let name = c.table().map(|t| t.name()).unwrap_or_default();
            self.note(match self.db.take_table_change(c).await.map_err(text)? {
                Some(why) => why,
                None if c.now.is_some() => format!("{name}: from the web"),
                None => format!("{name} was deleted on the web"),
            });
        }
        crate::mark_changed(crate::TABLES);
        let have: Vec<i64> = changes.iter().map(|c| c.id).collect();
        let _: serde_json::Value = self.put("/table-changes", &have).await?;
        Ok(())
    }

    /// And vehicle models, and the parties' rules (8.22.0).
    async fn gm_changes(&self, changes: &[GmChange]) -> Result<(), String> {
        if changes.is_empty() {
            return Ok(());
        }
        for c in changes {
            let stayed = self.db.take_gm_change(c).await.map_err(text)?;
            if let (GmStep::Party { id, .. }, Some(_)) = (&c.step, c.step.makes()) {
                self.put_online(id).await?;
            }
            let gone = matches!(c.step, GmStep::Model { now: None, .. } | GmStep::Player { now: None, .. } | GmStep::Party { now: None, .. });
            match (&c.step, stayed) {
                (_, Some(why)) => self.note(why),
                (GmStep::Player { was, now, .. }, _) => self.from_the_web("the player ", now.as_ref().or(was.as_ref()), gone),
                (GmStep::Party { was, now, .. }, _) => self.from_the_web("the party ", now.as_ref().or(was.as_ref()).map(|p| &p.name), gone),
                (GmStep::Rule { party, .. }, _) => {
                    crate::mark_party(&self.db, party).await.map_err(text)?;
                    let name = self.db.load_parties().await.map_err(text)?.into_iter().find(|p| p.id == *party).map(|p| p.name);
                    self.note(format!("{}: other rules, from the web", name.unwrap_or_default()));
                }
                (step, _) => {
                    let name = step.model().map(|m| m.name()).unwrap_or_default();
                    self.note(if gone { format!("{name} was deleted on the web") } else { format!("{name}: from the web") });
                }
            }
        }
        crate::mark_changed(crate::MODELS);
        if changes.iter().any(|c| matches!(c.step, GmStep::Player { .. } | GmStep::Party { .. })) {
            crate::mark_changed(crate::OWNERS);
        }
        let have: Vec<i64> = changes.iter().map(|c| c.id).collect();
        let _: serde_json::Value = self.put("/gm-changes", &have).await?;
        Ok(())
    }

    fn from_the_web(&self, what: &str, name: Option<&String>, gone: bool) {
        let name = name.map(String::as_str).unwrap_or_default();
        self.note(if gone { format!("{what}{name} was deleted on the web") } else { format!("{what}{name}: from the web") });
    }

    /// A party that was made on the web is online from the start, also when
    /// this app closes before its settings are saved (`remembered_parties`).
    async fn put_online(&self, party: &str) -> Result<(), String> {
        if self.db.party_card(party).await.map_err(text)?.is_none() {
            return Ok(());
        }
        let host = self.host();
        if !self.db.agreed_ap(&host).await.map_err(text)?.contains_key(party) {
            self.db.agree_ap(party, &host, (0, 0), None).await.map_err(text)?;
        }
        if self.shared.parties.lock().unwrap_or_else(|e| e.into_inner()).insert(party.into()) {
            self.shared.made.lock().unwrap_or_else(|e| e.into_inner()).push(party.into());
        }
        Ok(())
    }

    async fn game_data(&mut self) -> Result<(), String> {
        let hurry = self.shared.hurry.swap(false, Ordering::Relaxed);
        if !hurry && self.game_looked.is_some_and(|t| t.elapsed() < self.every * GAME_EVERY) {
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
        // (before this app's items replace the server's)
        self.item_changes(&info.item_changes).await?;
        self.npc_changes(&info.npc_changes).await?;
        self.table_changes(&info.table_changes).await?;
        self.gm_changes(&info.gm_changes).await?;
        if !info.gm_changes.is_empty() {
            // (what stayed as it was here goes back there)
            self.owners = None;
        }
        if info.game_rev != Some(self.db.game_data_rev().await.map_err(text)?) {
            let scratch = std::env::temp_dir().join(format!("fallout_2d20-{}.db", fallout_db::new_id()));
            let bytes = self.db.game_data(&scratch).await.map_err(text)?;
            let _: serde_json::Value = self.send(self.http.put(self.url("/game")).body(bytes)).await?;
            self.note("sent the game data".into());
            // the server may be a new one
            self.owners = None;
        }
        if info.gm_rev != Some(self.db.gm_data_rev().await.map_err(text)?) {
            let scratch = std::env::temp_dir().join(format!("fallout_2d20-{}.db", fallout_db::new_id()));
            let bytes = self.db.gm_data(&scratch).await.map_err(text)?;
            let _: serde_json::Value = self.send(self.http.put(self.url("/gm-game")).body(bytes)).await?;
        }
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
