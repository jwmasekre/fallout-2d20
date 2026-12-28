//! The player's side: find hosts, join a hosted party, pick a player, and
//! keep local copies of that player's characters in step with the GM's.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::net::UdpSocket;
use tokio::runtime::Runtime;
use tokio::sync::watch;

use crate::protocol::*;
use crate::TradeStatus;
use fallout_db::{fingerprint, record_from_sync, sync_text, AskState, Db, ItemAsk, RemoteLink};

/// How often a joined player syncs.
pub const SYNC_EVERY: Duration = Duration::from_secs(2);

/// A host that answered discovery.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub addr: SocketAddr,
    pub announce: Announce,
}

/// Broadcast for hosts and collect the answers for `wait`. `extra` are
/// addresses to ask directly as well (another computer's discovery port, or
/// this one's for testing).
pub fn discover(runtime: &Runtime, wait: Duration, extra: &[SocketAddr]) -> Result<Vec<Found>, String> {
    runtime.block_on(async {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await.map_err(|e| e.to_string())?;
        socket.set_broadcast(true).map_err(|e| e.to_string())?;
        let _ = socket.send_to(DISCOVER, (Ipv4Addr::BROADCAST, UDP_PORT)).await;
        for a in extra {
            let _ = socket.send_to(DISCOVER, a).await;
        }
        let mut found: Vec<Found> = Vec::new();
        let deadline = Instant::now() + wait;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            match tokio::time::timeout(left, socket.recv_from(&mut buf)).await {
                Ok(Ok((n, from))) => {
                    if let Ok(a) = serde_json::from_slice::<Announce>(&buf[..n]) {
                        if a.app != APP_NAME {
                            continue;
                        }
                        let addr = SocketAddr::new(from.ip(), a.port);
                        if !found.iter().any(|f| f.addr == addr) {
                            found.push(Found { addr, announce: a });
                        }
                    }
                }
                _ => break,
            }
        }
        Ok(found)
    })
}

/// Ask a host directly, by address ("192.168.1.20" or "192.168.1.20:47621"),
/// for networks where discovery doesn't get through.
pub fn ask_address(runtime: &Runtime, text: &str) -> Result<Found, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("type the host's address (shown on the GM's host screen)".into());
    }
    let with_port = if text.parse::<SocketAddr>().is_ok() || (text.contains(':') && !text.contains("::")) {
        text.to_string()
    } else {
        format!("{text}:{TCP_PORT}")
    };
    let addr: SocketAddr = runtime
        .block_on(tokio::net::lookup_host(with_port.clone()))
        .map_err(|e| format!("can't find {text}: {e}"))?
        .find(|a| a.is_ipv4())
        .ok_or_else(|| format!("can't find {text}"))?;
    match runtime.block_on(call(addr, &Request::Hello))? {
        Response::Hello(announce) if announce.app == APP_NAME => {
            Ok(Found { addr: SocketAddr::new(addr.ip(), announce.port), announce })
        }
        Response::Error { message } => Err(message),
        _ => Err("that isn't a fallout_2d20 host".into()),
    }
}

#[derive(Debug, Clone, Default)]
pub struct ClientState {
    pub host: String,
    pub party_id: String,
    pub party: String,
    pub players: Vec<PlayerInfo>,
    pub player: Option<PlayerInfo>,
    pub status: Option<Status>,
    pub messages: Vec<String>,
    pub connected: bool,
    pub error: Option<String>,
    /// The session ended on the host's side (kicked, stopped hosting).
    pub ended: bool,
    pub local_player_id: String,
    pub local_party_id: String,
    pub last_sync: Option<Instant>,
    /// The version of the GM's own items that's here (8.17.0).
    items_rev: String,
}

impl ClientState {
    fn note(&mut self, text: impl Into<String>) {
        self.messages.push(text.into());
        if self.messages.len() > 50 {
            self.messages.remove(0);
        }
    }
}

/// A joined game.
pub struct Session {
    pub state: Arc<Mutex<ClientState>>,
    pub addr: SocketAddr,
    token: String,
    db: Db,
    stop: Option<watch::Sender<bool>>,
}

impl Session {
    /// Join a hosted party with its join code.
    pub fn join(runtime: &Runtime, db: Db, addr: SocketAddr, party_id: &str, code: &str) -> Result<Session, String> {
        let req = Request::Join { version: crate::app_version().into(), party_id: party_id.into(), code: code.into() };
        match runtime.block_on(call(addr, &req))? {
            Response::Joined { token, host, party_id, party, players } => Ok(Session {
                state: Arc::new(Mutex::new(ClientState {
                    host,
                    party_id,
                    party,
                    players,
                    connected: true,
                    ..Default::default()
                })),
                addr,
                token,
                db,
                stop: None,
            }),
            Response::Error { message } => Err(message),
            _ => Err("the host answered something unexpected".into()),
        }
    }

    pub fn lock(&self) -> std::sync::MutexGuard<'_, ClientState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn ask(&self, runtime: &Runtime, req: Request) -> Result<Response, String> {
        match runtime.block_on(call(self.addr, &req))? {
            Response::Error { message } => Err(message),
            r => Ok(r),
        }
    }

    /// Make a player on the host.
    pub fn new_player(&self, runtime: &Runtime, name: &str) -> Result<(), String> {
        match self.ask(runtime, Request::NewPlayer { token: self.token.clone(), name: name.into() })? {
            Response::Players { players } => {
                self.lock().players = players;
                Ok(())
            }
            _ => Err("the host answered something unexpected".into()),
        }
    }

    /// Play as this player: their characters are copied here and kept in
    /// step from now on.
    pub fn choose(&mut self, runtime: &Runtime, player_id: &str) -> Result<(), String> {
        let player = match self.ask(runtime, Request::Choose { token: self.token.clone(), player_id: player_id.into() })? {
            Response::Chosen { player } => player,
            _ => return Err("the host answered something unexpected".into()),
        };
        let (host, party) = {
            let s = self.lock();
            (s.host.clone(), s.party.clone())
        };
        // file the copies under a local player and party named after the game
        let local = runtime
            .block_on(self.db.local_owner(&player.name, &format!("{party} ({host})")))
            .map_err(|e| e.to_string())?;
        {
            let mut s = self.lock();
            s.player = Some(player);
            s.local_player_id = local.0;
            s.local_party_id = local.1;
        }
        // first sync now (offering offline changes), then every few seconds
        let first = runtime.block_on(sync_once(&self.db, &self.state, self.addr, &self.token, true));
        self.after_sync(first);
        let (stop, mut stopped) = watch::channel(false);
        self.stop = Some(stop);
        let (db, state, addr, token) = (self.db.clone(), self.state.clone(), self.addr, self.token.clone());
        runtime.spawn(async move {
            loop {
                tokio::select! {
                    _ = stopped.changed() => break,
                    _ = tokio::time::sleep(SYNC_EVERY) => {
                        let r = sync_once(&db, &state, addr, &token, false).await;
                        let ended = record_result(&state, r);
                        if ended {
                            break;
                        }
                    }
                }
            }
        });
        Ok(())
    }

    fn after_sync(&self, r: Result<(), String>) {
        record_result(&self.state, r);
    }

    /// Sync straight away (after a change made here, say).
    pub fn sync_now(&self, runtime: &Runtime) {
        if self.lock().player.is_none() {
            return;
        }
        let r = runtime.block_on(sync_once(&self.db, &self.state, self.addr, &self.token, false));
        self.after_sync(r);
    }

    /// Bring a character from this computer into the hosted party.
    pub fn upload(&self, runtime: &Runtime, character_id: &str) -> Result<(), String> {
        let (player, party) = {
            let s = self.lock();
            (s.player.clone().ok_or("pick a player first")?, (s.party_id.clone(), s.party.clone(), s.host.clone()))
        };
        let local = runtime.block_on(self.db.load_character(character_id)).map_err(|e| e.to_string())?;
        if runtime.block_on(self.db.remote_link(character_id)).map_err(|e| e.to_string())?.is_some() {
            return Err(format!("{} is already in a hosted game", local.name));
        }
        let sent = self.ask(runtime, Request::Upload { token: self.token.clone(), character_id: character_id.into(), text: sync_text(&local) });
        let rev = match sent.map_err(|e| self.with_own_items(runtime, character_id, &local.name, e))? {
            Response::Uploaded { rev, .. } => rev,
            _ => return Err("the host answered something unexpected".into()),
        };
        // keep the local copy, filed under the game
        let (lp, lparty) = {
            let s = self.lock();
            (s.local_player_id.clone(), s.local_party_id.clone())
        };
        runtime.block_on(self.db.set_character_owner(character_id, &lp, &lparty)).map_err(|e| e.to_string())?;
        let link = RemoteLink {
            character_id: character_id.into(),
            host: party.2,
            remote_party_id: party.0,
            remote_party: party.1,
            remote_player_id: player.id,
            remote_rev: rev,
            synced_hash: fingerprint(&local),
            offer_pending: false,
        };
        runtime.block_on(self.db.save_remote_link(&link)).map_err(|e| e.to_string())?;
        self.lock().note(format!("brought {} into the game", local.name));
        self.sync_now(runtime);
        Ok(())
    }

    /// Why the host doesn't take a character: it may have something on it that
    /// only this computer knows.
    fn with_own_items(&self, runtime: &Runtime, character_id: &str, name: &str, error: String) -> String {
        let known = runtime.block_on(async { call(self.addr, &Request::Items { token: self.token.clone() }).await });
        let Ok(Response::Items { items, .. }) = known else { return error };
        let mut own = runtime.block_on(self.db.own_items_of(character_id)).unwrap_or_default();
        own.retain(|(kind, id, _)| !items.iter().any(|d| d.kind() == *kind && d.id == Some(*id)));
        if own.is_empty() {
            return error;
        }
        let list: Vec<String> = own.into_iter().map(|(_, _, name)| name).collect();
        format!("{name} has custom items this game doesn't know: {}. Send them to the GM first, under your own items, or take them off", list.join(", "))
    }

    /// Ask the GM to add an item to the campaign (8.17.0).
    pub fn ask_item(&self, runtime: &Runtime, ask: &ItemAsk) -> Result<(), String> {
        self.ask(runtime, Request::AskItem { token: self.token.clone(), ask: ask.clone() })?;
        self.sync_now(runtime);
        Ok(())
    }

    /// Take it back, or put the answer away.
    pub fn drop_item(&self, runtime: &Runtime, request_id: &str) -> Result<(), String> {
        self.ask(runtime, Request::DropItem { token: self.token.clone(), request_id: request_id.into() })?;
        self.sync_now(runtime);
        Ok(())
    }

    /// Change a companion's HP, Luck, injuries or notes on the host.
    pub fn companion(&self, runtime: &Runtime, c: &CompanionView) -> Result<(), String> {
        self.ask(
            runtime,
            Request::Companion {
                token: self.token.clone(),
                npc_id: c.id.clone(),
                hp: c.hp,
                luck: c.luck,
                injuries: c.injuries.clone(),
                notes: c.notes.clone(),
            },
        )?;
        self.sync_now(runtime);
        Ok(())
    }

    /// Buy and sell at a store. The answer says whether it went through or
    /// waits for the GM.
    pub fn trade(
        &self,
        runtime: &Runtime,
        store_id: &str,
        character_id: &str,
        buy: Vec<(String, u32)>,
        sell: Vec<(String, u32)>,
        note: &str,
    ) -> Result<TradeStatus, String> {
        // the host has to know what they have now
        self.sync_now(runtime);
        let req = Request::Trade {
            token: self.token.clone(),
            store_id: store_id.into(),
            character_id: character_id.into(),
            buy,
            sell,
            note: note.into(),
        };
        let r = match self.ask(runtime, req)? {
            Response::Traded(t) => t,
            _ => return Err("the host answered something unexpected".into()),
        };
        self.sync_now(runtime);
        Ok(r)
    }

    pub fn cancel_trade(&self, runtime: &Runtime, trade_id: u64) -> Result<(), String> {
        self.ask(runtime, Request::CancelTrade { token: self.token.clone(), trade_id })?;
        self.sync_now(runtime);
        Ok(())
    }

    /// Leave the game: the local copies stay.
    pub fn leave(&mut self, runtime: &Runtime) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(true);
        }
        let _ = runtime.block_on(call(self.addr, &Request::Leave { token: self.token.clone() }));
        self.lock().connected = false;
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(true);
        }
    }
}

/// Note a sync's result; returns true when the session is over.
fn record_result(state: &Arc<Mutex<ClientState>>, r: Result<(), String>) -> bool {
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    match r {
        Ok(()) => {
            s.connected = true;
            s.error = None;
            s.last_sync = Some(Instant::now());
            false
        }
        Err(e) => {
            let ended = e.contains("session has ended") || e.contains("stopped hosting");
            s.connected = false;
            s.ended = ended;
            s.error = Some(e);
            ended
        }
    }
}

async fn ask(addr: SocketAddr, req: Request) -> Result<Response, String> {
    match call(addr, &req).await? {
        Response::Error { message } => Err(message),
        r => Ok(r),
    }
}

/// "Moe's Wares: the GM approved buy Stimpak, 45 caps paid: \"enjoy\""
pub fn trade_line(t: &TradeStatus) -> String {
    let caps = match t.caps {
        _ if t.state != "approved" => String::new(),
        0 => ", no caps changed hands".into(),
        n if n > 0 => format!(", {n} caps paid"),
        n => format!(", {} caps received", -n),
    };
    let word = if t.message.is_empty() { String::new() } else { format!(": \"{}\"", t.message) };
    format!("{}, {}: {} ({}{caps}){word}", t.store, t.character, t.summary, t.state)
}

/// Copy the host's version of a character here.
async fn pull(
    db: &Db,
    addr: SocketAddr,
    token: &str,
    id: &str,
    local: (&str, &str),
    link: RemoteLink,
) -> Result<String, String> {
    let (text, rev) = match ask(addr, Request::Pull { token: token.into(), character_id: id.into() }).await? {
        Response::Character { text, rev, .. } => (text, rev),
        _ => return Err("the host answered something unexpected".into()),
    };
    let r = record_from_sync(&text, id, local.0, local.1).map_err(|e| e.to_string())?;
    db.replace_character(&r).await.map_err(|e| e.to_string())?;
    let saved = db.load_character(id).await.map_err(|e| e.to_string())?;
    let link = RemoteLink { remote_rev: rev, synced_hash: fingerprint(&saved), offer_pending: false, ..link };
    db.save_remote_link(&link).await.map_err(|e| e.to_string())?;
    crate::mark_changed(id);
    Ok(saved.name)
}

/// One round of syncing. `first`: just joined, so changes made here since
/// the last sync were made offline and go to the GM as an offer.
pub async fn sync_once(db: &Db, state: &Arc<Mutex<ClientState>>, addr: SocketAddr, token: &str, first: bool) -> Result<(), String> {
    let status = match ask(addr, Request::Poll { token: token.into() }).await? {
        Response::Status(s) => s,
        _ => return Err("the host answered something unexpected".into()),
    };
    let (host, party_id, party, player_id, lp, lparty) = {
        let s = state.lock().unwrap_or_else(|e| e.into_inner());
        (
            s.host.clone(),
            s.party_id.clone(),
            s.party.clone(),
            s.player.as_ref().map(|p| p.id.clone()).unwrap_or_default(),
            s.local_player_id.clone(),
            s.local_party_id.clone(),
        )
    };
    // the GM's own items first: characters may have them
    let have = state.lock().unwrap_or_else(|e| e.into_inner()).items_rev.clone();
    if have != status.items_rev {
        let (rev, items) = match ask(addr, Request::Items { token: token.into() }).await? {
            Response::Items { rev, items } => (rev, items),
            _ => return Err("the host answered something unexpected".into()),
        };
        if db.take_items(&items, Some(&lparty)).await.map_err(|e| e.to_string())? {
            crate::mark_changed(crate::ITEMS);
        }
        state.lock().unwrap_or_else(|e| e.into_inner()).items_rev = rev;
    }
    let mut notes: Vec<String> = Vec::new();
    for rc in &status.characters {
        let fresh = RemoteLink {
            character_id: rc.id.clone(),
            host: host.clone(),
            remote_party_id: party_id.clone(),
            remote_party: party.clone(),
            remote_player_id: player_id.clone(),
            remote_rev: String::new(),
            synced_hash: String::new(),
            offer_pending: false,
        };
        let link = db.remote_link(&rc.id).await.map_err(|e| e.to_string())?;
        let local = db.load_character(&rc.id).await.ok();
        let (Some(mut link), Some(local)) = (link, local) else {
            let name = pull(db, addr, token, &rc.id, (&lp, &lparty), fresh).await?;
            notes.push(format!("{name} copied from the host"));
            continue;
        };
        let local_hash = fingerprint(&local);
        let dirty = local_hash != link.synced_hash;
        let offer = status.offers.iter().find(|o| o.character_id == rc.id).map(|o| o.state.as_str());
        if link.offer_pending {
            match offer {
                Some("pending") => {}
                Some("accepted") => {
                    pull(db, addr, token, &rc.id, (&lp, &lparty), link).await?;
                    notes.push(format!("the GM accepted your changes to {}", local.name));
                }
                Some(_) => {
                    pull(db, addr, token, &rc.id, (&lp, &lparty), link).await?;
                    notes.push(format!("the GM rejected your changes to {}: you have the GM's copy", local.name));
                }
                None => {
                    // the host forgot the offer (restarted): offer again
                    ask(addr, Request::Offer { token: token.into(), character_id: rc.id.clone(), text: sync_text(&local) })
                        .await?;
                }
            }
            continue;
        }
        if first && dirty {
            ask(addr, Request::Offer { token: token.into(), character_id: rc.id.clone(), text: sync_text(&local) }).await?;
            link.offer_pending = true;
            db.save_remote_link(&link).await.map_err(|e| e.to_string())?;
            notes.push(format!("{} changed since last time: sent to the GM to accept", local.name));
            continue;
        }
        if dirty {
            if rc.rev == link.remote_rev {
                let req = Request::Push {
                    token: token.into(),
                    character_id: rc.id.clone(),
                    text: sync_text(&local),
                    base_rev: link.remote_rev.clone(),
                };
                match ask(addr, req).await? {
                    Response::Pushed { rev } => {
                        link.remote_rev = rev;
                        link.synced_hash = local_hash;
                        db.save_remote_link(&link).await.map_err(|e| e.to_string())?;
                    }
                    Response::Conflict { .. } => {
                        pull(db, addr, token, &rc.id, (&lp, &lparty), link).await?;
                        notes.push(format!("the GM changed {} at the same time: the GM's copy is kept", local.name));
                    }
                    _ => return Err("the host answered something unexpected".into()),
                }
            } else {
                pull(db, addr, token, &rc.id, (&lp, &lparty), link).await?;
                notes.push(format!("the GM changed {} at the same time: the GM's copy is kept", local.name));
            }
        } else if rc.rev != link.remote_rev {
            pull(db, addr, token, &rc.id, (&lp, &lparty), link).await?;
        }
    }
    // the party's AP, for the player's sheet; the GM's own pool stays theirs
    if let Ok((ap, gm)) = db.load_party_ap(&lparty).await {
        if ap != status.ap {
            db.set_party_ap(&lparty, status.ap, gm).await.map_err(|e| e.to_string())?;
        }
    }
    // and whether its junk is specific
    if db.specific_junk(&lparty).await.map_err(|e| e.to_string())? != status.specific_junk {
        db.set_specific_junk(&lparty, status.specific_junk).await.map_err(|e| e.to_string())?;
        for c in &status.characters {
            crate::mark_changed(&c.id);
        }
    }
    // and which thirst rules they play with
    if db.parched(&lparty).await.map_err(|e| e.to_string())? != status.parched {
        db.set_parched(&lparty, status.parched).await.map_err(|e| e.to_string())?;
        for c in &status.characters {
            crate::mark_changed(&c.id);
        }
    }
    // and the sourcebooks new characters may use (of those this copy has)
    let have = db.load_sourcebooks().await.map_err(|e| e.to_string())?;
    let books: Vec<i64> = status.sourcebooks.iter().copied().filter(|b| have.iter().any(|h| h.id == *b)).collect();
    if db.party_sourcebooks(&lparty).await.map_err(|e| e.to_string())? != books {
        db.set_party_sourcebooks(&lparty, &books).await.map_err(|e| e.to_string())?;
    }
    // characters that aren't this player's in this party any more
    for l in db.remote_links().await.map_err(|e| e.to_string())? {
        if l.host == host && l.remote_party_id == party_id && l.remote_player_id == player_id && !status.characters.iter().any(|c| c.id == l.character_id) {
            db.remove_remote_link(&l.character_id).await.map_err(|e| e.to_string())?;
            let name = db.load_character(&l.character_id).await.map(|r| r.name).unwrap_or_default();
            notes.push(format!("{name} isn't yours in this game any more: your copy is kept"));
        }
    }
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    // the GM's word on trades that were waiting
    for t in status.trades.iter().filter(|t| t.state != "pending") {
        let waited = s.status.as_ref().is_some_and(|old| old.trades.iter().any(|o| o.id == t.id && o.state == "pending"));
        if waited {
            notes.push(trade_line(t));
        }
    }
    // and on their items
    for q in status.requests.iter().filter(|q| q.state != AskState::Waiting) {
        let waited = s.status.as_ref().is_some_and(|old| old.requests.iter().any(|o| o.id == q.id && o.state == AskState::Waiting));
        if waited {
            notes.push(crate::request_line(q));
        }
    }
    s.status = Some(status);
    for n in notes {
        s.note(n);
    }
    Ok(())
}
