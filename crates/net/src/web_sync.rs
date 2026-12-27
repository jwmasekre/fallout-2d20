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
//! server; what that changed comes back as differences (`with_trades`).

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{de::DeserializeOwned, Serialize};
use tokio::runtime::Runtime;
use tokio::sync::watch;

use fallout_db::{fingerprint, record_from_sync, store_from_text, store_rev, store_text, sync_text, with_trades, CharacterSummary, Db, DbError, Deal, RemoteLink, Store, NIL_ID};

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
        let mut worker = Worker { db, http, address: address.clone(), key: key.trim().to_string(), shared: shared.clone(), owners: None, game_looked: None, every };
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

struct Worker {
    db: Db,
    http: reqwest::Client,
    address: String,
    key: String,
    shared: Arc<Shared>,
    /// What was last sent.
    owners: Option<Owners>,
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
        let stores = list.stores.clone();
        // (one kind of trouble shouldn't hold up the other)
        let characters = self.characters(&online, list).await;
        self.stores(&online, &stores).await.and(characters)
    }

    /// The stores that are open to the players of the parties online.
    async fn stores(&self, online: &HashSet<String>, there: &[(String, String)]) -> Result<(), String> {
        let host = self.host();
        let agreed = self.db.agreed_stores(&host).await.map_err(text)?;
        let mut open = HashSet::new();
        let mut trouble = Ok(());
        for party in online {
            for s in self.db.stores(party).await.map_err(text)?.into_iter().filter(|s| s.visible) {
                let rev = there.iter().find(|(id, _)| *id == s.id).map(|(_, rev)| rev.as_str());
                let done = self.one_store(&s, rev, agreed.get(&s.id).map(String::as_str), &host).await;
                trouble = trouble.and(done.map_err(|e| format!("{}: {e}", s.name)));
                open.insert(s.id);
            }
        }
        for (id, rev) in there.iter().filter(|(id, _)| !open.contains(id)) {
            // closed here: first what was still traded there
            let done = match self.db.store(id).await {
                Ok(s) => match self.take_trades(&s, rev, agreed.get(id).map(String::as_str), &host).await {
                    // the GM is saving it: the next round
                    Err(e) if e == DbError::Conflict.to_string() => continue,
                    done => done.map(|_| ()),
                },
                Err(DbError::NotFound(_)) => Ok(()),
                Err(e) => Err(e.to_string()),
            };
            let done = match done {
                Ok(()) => match self.send::<serde_json::Value>(self.http.delete(self.url(&format!("/stores/{id}/{rev}")))).await {
                    Ok(_) | Err(Trouble::Gone) => self.db.forget_agreed(id, &host).await.map_err(text),
                    // traded just now: the next round has it
                    Err(Trouble::Conflict) => Ok(()),
                    Err(e) => Err(e.into()),
                },
                e => e,
            };
            trouble = trouble.and(done);
        }
        trouble
    }

    /// Takes over what was traded on the web since both sides agreed. The store
    /// as it is here now, and as it was there; `None` when there's nothing new.
    async fn take_trades(&self, s: &Store, rev: &str, agreed: Option<&str>, host: &str) -> Result<Option<(Store, String)>, String> {
        if agreed.is_some_and(|a| store_rev(a) == rev) || store_rev(&store_text(s)) == rev {
            return Ok(None);
        }
        let doc: StoreDoc = self.get(&format!("/stores/{}", s.id)).await?;
        let there = store_from_text(&doc.text).map_err(text)?;
        // when nobody remembers, what's in the store on the web is what's left
        let was = agreed.and_then(|a| store_from_text(a).ok()).unwrap_or_else(|| s.clone());
        let mut now = with_trades(s, &was, &there);
        self.db.agree_store(&s.id, host, &doc.text, Some(&now)).await.map_err(text)?;
        now.rev += 1;
        crate::mark_changed(&s.id);
        self.note(format!("{}: took over what was traded on the web", s.name));
        Ok(Some((now, doc.text)))
    }

    async fn one_store(&self, s: &Store, rev: Option<&str>, agreed: Option<&str>, host: &str) -> Result<(), String> {
        let (mut now, mut base) = (store_text(s), rev.map(String::from));
        if let Some(rev) = rev {
            match self.take_trades(s, rev, agreed, host).await {
                Ok(Some((taken, there))) => (now, base) = (store_text(&taken), Some(store_rev(&there))),
                Ok(None) => {}
                // the GM is saving it: the next round
                Err(e) if e == DbError::Conflict.to_string() => return Ok(()),
                Err(e) => return Err(e),
            }
        }
        if base.as_deref() != Some(store_rev(&now).as_str()) {
            let doc = StoreDoc { text: now.clone(), base_rev: base };
            match self.put::<serde_json::Value>(&format!("/stores/{}", s.id), &doc).await {
                Err(Trouble::Conflict) => return Ok(()),
                other => other?,
            };
        } else if agreed == Some(now.as_str()) {
            return Ok(());
        }
        self.db.agree_store(&s.id, host, &now, None).await.map_err(text)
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
