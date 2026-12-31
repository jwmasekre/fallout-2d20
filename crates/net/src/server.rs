//! The GM's side: listen on the LAN, answer discovery, and serve the
//! hosted parties' characters to the players who join.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, UdpSocket};
use tokio::runtime::Runtime;
use tokio::sync::watch;

use crate::protocol::*;
use crate::shop::*;
use fallout_core::store::{Goods, Stock};
use fallout_core::settlement::{object, ACTIONS, COMMUNITY_ORGANIZER, REPUTATION, TASKS};
use fallout_core::trade::{sellables, settle, CAP_COLLECTOR};
use fallout_core::{derive, effective_facts, Perk};
use fallout_db::{fingerprint, quote, record_from_sync, sync_text, Db, DbError, Deal, FactionRecord, SettlementRecord, NIL_ID};

/// A session drops after this long without a poll.
const SESSION_TIMEOUT: Duration = Duration::from_secs(90);
/// Accepted / rejected offers are reported for this long.
const OFFER_KEEP: Duration = Duration::from_secs(600);
/// Between looks at what there is to buy.
const GOODS_EVERY: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub struct Hosted {
    pub party_id: String,
    pub name: String,
    pub code: String,
}

#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub token: String,
    pub addr: SocketAddr,
    pub party_id: String,
    pub party: String,
    pub player_id: Option<String>,
    pub player: String,
    pub last_seen: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferState {
    Pending,
    Accepted,
    Rejected,
}

impl OfferState {
    fn as_str(self) -> &'static str {
        match self {
            OfferState::Pending => "pending",
            OfferState::Accepted => "accepted",
            OfferState::Rejected => "rejected",
        }
    }
}

/// What players see of a vehicle: everything but the GM's notes.
pub(crate) fn vehicle_view(v: fallout_db::PartyVehicle, stock: &[Stock], goods: &Goods, name_of: impl Fn(&str) -> Option<String>) -> VehicleView {
    let mut trunk: Vec<String> = stock.iter().filter(|s| s.quantity > 0).map(|s| format!("{} x{}", goods.stock_name(s), s.quantity)).collect();
    trunk.sort_by_key(|t| t.to_lowercase());
    VehicleView {
        id: v.id,
        name: v.name,
        owner: v.owner_id.and_then(|id| name_of(&id)),
        state: fallout_core::vehicle::Owned { notes: String::new(), ..v.state },
        trunk,
    }
}

/// A settlement for the players: nothing of the GM's notes, the log or an
/// attack on its way.
pub fn settlement_view(s: &SettlementRecord, stock: &[Stock], goods: &Goods, organizer: i32, name_of: impl Fn(&str) -> String) -> SettlementView {
    let state = &s.state;
    let t = state.today(organizer);
    let number = |name: &str, have: i32| (name.to_string(), have.to_string(), have < t.people);
    let who = |ids: &[String]| ids.iter().map(|id| name_of(id)).collect::<Vec<_>>();
    let named = |key: &str| object(key).map(|o| o.name.to_lowercase()).unwrap_or_default();
    let actions = ACTIONS
        .iter()
        .filter(|a| state.offers(a.key))
        .map(|a| {
            let (people, on) = match a.key {
                "build" => (state.projects.iter().map(|p| p.people).sum(), state.projects.iter().flat_map(|p| who(&p.who)).collect()),
                "caravan" => (state.trips.len() as i32, Vec::new()),
                _ => state.job(a.key).map(|j| (j.people, who(&j.who))).unwrap_or_default(),
            };
            ActionView { name: a.name.into(), what: a.what.into(), who: on, people }
        })
        .collect();
    let reputation = state.reputation.clamp(0, 5) as usize;
    SettlementView {
        id: s.id.clone(),
        name: s.name.clone(),
        about: state.about.clone(),
        leader: state.leader.clone(),
        day: state.day,
        reputation: REPUTATION[reputation].into(),
        numbers: vec![
            ("People".into(), format!("{} of {}", state.people, t.max_people), false),
            number("Food", t.food),
            number("Water", t.water),
            number("Defense", t.defense),
            number("Beds", t.beds),
            ("Power".into(), format!("{} of {} used", t.power_used, t.power), !t.dark.is_empty()),
            ("Happiness".into(), state.happiness.to_string(), state.happiness < state.people),
            ("Income".into(), state.income.to_string(), false),
        ],
        actions,
        tasks: if reputation >= 3 { TASKS.iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect() } else { Vec::new() },
        building: state.projects.iter().map(|p| format!("{}: {} of {} days", named(&p.object), p.done, p.days)).collect(),
        built: state
            .built
            .iter()
            .map(|b| {
                let label = if b.label.is_empty() { String::new() } else { format!(" ({})", b.label) };
                let many = if b.count > 1 { format!(" x{}", b.count) } else { String::new() };
                format!("{}{label}{many}", named(&b.object))
            })
            .collect(),
        stockpile: stock.iter().filter(|s| s.quantity > 0).map(|s| format!("{} x{}", goods.stock_name(s), s.quantity)).collect(),
        residents: state.residents.iter().filter(|r| !r.name.is_empty()).map(|r| (r.name.clone(), r.about.clone())).collect(),
    }
}

/// The settlements a party's players see.
pub async fn settlement_views(db: &Db, party: &str, goods: &Goods) -> Result<Vec<SettlementView>, DbError> {
    let mut open = db.settlements(party).await?;
    open.retain(|s| s.visible);
    if open.is_empty() {
        return Ok(Vec::new());
    }
    let everyone = db.list_characters().await?;
    let organizer = db.party_perk_rank(party, COMMUNITY_ORGANIZER).await?;
    let name = |id: &str| everyone.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default();
    let mut out = Vec::new();
    for s in &open {
        let stock = db.store(&s.id).await.map(|s| s.stock).unwrap_or_default();
        out.push(settlement_view(s, &stock, goods, organizer, name));
    }
    Ok(out)
}

/// Where the party stands, without the characters' own ranks: those are for
/// their players.
pub fn faction_view(f: &FactionRecord) -> FactionView {
    let rank = f.state.party.rank.clamp(0, 5);
    FactionView { name: f.name.clone(), place: f.state.place, about: f.state.about.clone(), rank, meaning: f.state.meaning(rank).into(), own: Vec::new() }
}

/// Accepting offline changes replaces the GM's copy, and with it anything
/// traded in between.
const OFFER_WAITS: &str = "their offline changes wait for the GM: accept or reject those first (host a game page)";

/// Changes a player made offline, waiting for the GM.
#[derive(Debug, Clone)]
pub struct Offer {
    pub id: u64,
    pub character_id: String,
    pub character: String,
    pub player: String,
    pub party_id: String,
    pub text: String,
    /// What changed, in a line ("level 6 -> 7, xp 2100 -> 2800").
    pub summary: String,
    pub state: OfferState,
    pub decided: Option<Instant>,
}

#[derive(Debug, Default)]
pub struct HostState {
    pub name: String,
    pub port: u16,
    pub udp_port: u16,
    pub hosted: Vec<Hosted>,
    pub sessions: Vec<SessionInfo>,
    pub offers: Vec<Offer>,
    pub trades: Vec<Trade>,
    pub log: Vec<String>,
    next_offer: u64,
    next_trade: u64,
}

impl HostState {
    fn note(&mut self, text: impl Into<String>) {
        self.log.push(text.into());
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    fn session(&mut self, token: &str) -> Result<&mut SessionInfo, String> {
        self.sessions
            .iter_mut()
            .find(|s| s.token == token)
            .ok_or_else(|| "your session has ended; join again".to_string())
    }
}

/// A running host. Dropping it doesn't stop it; call `stop`.
pub struct Host {
    pub state: Arc<Mutex<HostState>>,
    stop: watch::Sender<bool>,
    db: Db,
}

/// A short join code: no 0/O or 1/I.
pub fn new_code() -> String {
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let bytes = uuid::Uuid::new_v4();
    bytes.as_bytes().iter().take(6).map(|b| LETTERS[(*b as usize) % LETTERS.len()] as char).collect()
}

impl Host {
    /// Start listening on all interfaces: TCP `port` for requests, UDP
    /// `UDP_PORT` (or `udp_port`) for discovery.
    pub fn start(runtime: &Runtime, db: Db, name: &str, port: u16, udp_port: u16) -> Result<Host, String> {
        let (tcp, udp) = runtime.block_on(async {
            let tcp = TcpListener::bind(("0.0.0.0", port)).await.map_err(|e| format!("can't listen on port {port}: {e}"))?;
            let udp = UdpSocket::bind(("0.0.0.0", udp_port))
                .await
                .map_err(|e| format!("can't listen for discovery on port {udp_port}: {e}"))?;
            Ok::<_, String>((tcp, udp))
        })?;
        let port = tcp.local_addr().map(|a| a.port()).unwrap_or(port);
        let udp_port = udp.local_addr().map(|a| a.port()).unwrap_or(udp_port);
        let state = Arc::new(Mutex::new(HostState { name: name.trim().to_string(), port, udp_port, ..Default::default() }));
        let (stop, stopped) = watch::channel(false);
        {
            let state = state.clone();
            let db = db.clone();
            let mut stopped = stopped.clone();
            runtime.spawn(async move {
                let perks = db.load_perks().await.unwrap_or_default();
                let perks = Arc::new(perks);
                let mut goods = Arc::new(db.load_goods().await.unwrap_or_default());
                let mut read = Instant::now();
                loop {
                    tokio::select! {
                        _ = stopped.changed() => break,
                        accepted = tcp.accept() => {
                            let Ok((stream, addr)) = accepted else { continue };
                            let state = state.clone();
                            let db = db.clone();
                            let perks = perks.clone();
                            // the GM may have made something new meanwhile
                            if read.elapsed() > GOODS_EVERY {
                                if let Ok(now) = db.load_goods().await {
                                    goods = Arc::new(now);
                                }
                                read = Instant::now();
                            }
                            let goods = goods.clone();
                            tokio::spawn(async move {
                                let (read, mut write) = stream.into_split();
                                let mut reader = BufReader::new(read).take(MAX_LINE as u64);
                                let mut line = String::new();
                                let got = tokio::time::timeout(TIMEOUT, reader.read_line(&mut line)).await;
                                let response = match got {
                                    Ok(Ok(_)) => match serde_json::from_str::<Request>(line.trim()) {
                                        Ok(req) => handle(&db, &state, &perks, &goods, req, addr).await,
                                        Err(e) => Response::Error { message: format!("a request the host doesn't understand: {e}") },
                                    },
                                    _ => return,
                                };
                                if let Ok(mut out) = serde_json::to_string(&response) {
                                    out.push('\n');
                                    let _ = write.write_all(out.as_bytes()).await;
                                    let _ = write.flush().await;
                                }
                            });
                        }
                    }
                }
            });
        }
        {
            let state = state.clone();
            let mut stopped = stopped.clone();
            runtime.spawn(async move {
                let mut buf = [0u8; 512];
                loop {
                    tokio::select! {
                        _ = stopped.changed() => break,
                        got = udp.recv_from(&mut buf) => {
                            let Ok((n, from)) = got else { continue };
                            if &buf[..n] != DISCOVER {
                                continue;
                            }
                            let announce = announce(&state);
                            if let Ok(text) = serde_json::to_vec(&announce) {
                                let _ = udp.send_to(&text, from).await;
                            }
                        }
                    }
                }
            });
        }
        state.lock().unwrap_or_else(|e| e.into_inner()).note(format!("listening on port {port}"));
        Ok(Host { state, stop, db })
    }

    pub fn stop(&self) {
        let _ = self.stop.send(true);
    }

    pub fn port(&self) -> u16 {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).port
    }

    /// Host a party (with a new join code), or stop hosting it.
    pub fn set_hosted(&self, party_id: &str, name: &str, on: bool) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.hosted.retain(|h| h.party_id != party_id);
        if on {
            s.hosted.push(Hosted { party_id: party_id.into(), name: name.into(), code: new_code() });
            s.note(format!("hosting {name}"));
        } else {
            s.sessions.retain(|x| x.party_id != party_id);
            s.note(format!("stopped hosting {name}"));
        }
    }

    pub fn new_code(&self, party_id: &str) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(h) = s.hosted.iter_mut().find(|h| h.party_id == party_id) {
            h.code = new_code();
        }
    }

    pub fn kick(&self, token: &str) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.sessions.retain(|x| x.token != token);
    }

    /// What accepting an offer would change about the GM's copy as it is now,
    /// what the GM did to it meanwhile included.
    pub fn offer_changes(&self, runtime: &Runtime, offer_id: u64) -> Result<Vec<fallout_db::Change>, String> {
        let offer = {
            let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            s.offers.iter().find(|o| o.id == offer_id && o.state == OfferState::Pending).cloned()
        };
        let Some(offer) = offer else { return Err("that offer is gone".into()) };
        let db = self.db.clone();
        runtime
            .block_on(async move {
                let current = db.load_character(&offer.character_id).await?;
                let new = record_from_sync(&offer.text, &current.id, &current.player_id, &current.party_id)?;
                db.character_changes(&current, &new).await
            })
            .map_err(|e| e.to_string())
    }

    /// The GM's decision on offline changes.
    pub fn decide(&self, runtime: &Runtime, offer_id: u64, accept: bool) -> Result<(), String> {
        let offer = {
            let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            s.offers.iter().find(|o| o.id == offer_id && o.state == OfferState::Pending).cloned()
        };
        let Some(offer) = offer else { return Err("that offer is gone".into()) };
        if accept {
            let db = self.db.clone();
            let (cid, text) = (offer.character_id.clone(), offer.text.clone());
            runtime
                .block_on(async move {
                    let current = db.load_character(&cid).await?;
                    let r = record_from_sync(&text, &current.id, &current.player_id, &current.party_id)?;
                    db.replace_character(&r).await
                })
                .map_err(|e| e.to_string())?;
            crate::mark_changed(&offer.character_id);
        }
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(o) = s.offers.iter_mut().find(|o| o.id == offer_id) {
            o.state = if accept { OfferState::Accepted } else { OfferState::Rejected };
            o.decided = Some(Instant::now());
        }
        let line = format!("{} {}'s changes to {}", if accept { "accepted" } else { "rejected" }, offer.player, offer.character);
        s.note(line);
        Ok(())
    }
}

impl Host {
    /// Trades waiting for the GM, oldest first.
    pub fn pending_trades(&self) -> Vec<Trade> {
        let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.trades.iter().filter(|t| t.state == TradeState::Pending).cloned().collect()
    }

    /// The GM agrees: goods and caps change hands as in `deal`, which may
    /// differ from what was asked for.
    pub fn approve_trade(&self, runtime: &Runtime, id: u64, deal: &Deal, goods: &Goods, message: &str) -> Result<(), String> {
        if !self.pending_trades().iter().any(|t| t.id == id) {
            return Err("the player took that back".into());
        }
        if self.state.lock().unwrap_or_else(|e| e.into_inner()).offer_waits(&deal.character_id) {
            return Err(OFFER_WAITS.into());
        }
        let summary = runtime
            .block_on(async {
                let store = self.db.store(&deal.store_id).await?;
                let owned = sellables(&self.db.load_character(&deal.character_id).await?, goods);
                self.db.trade(deal, goods).await?;
                Ok::<_, DbError>(trade_summary(&store.stock, &owned, goods, &deal.buy, &deal.sell))
            })
            .map_err(|e| e.to_string())?;
        crate::mark_changed(&deal.character_id);
        crate::mark_changed(&deal.store_id);
        self.settle_trade(id, TradeState::Approved, deal.caps, message, Some(summary));
        Ok(())
    }

    pub fn decline_trade(&self, id: u64, message: &str) {
        self.settle_trade(id, TradeState::Declined, 0, message, None);
    }

    fn settle_trade(&self, id: u64, state: TradeState, caps: i64, message: &str, summary: Option<String>) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let Some(t) = s.trades.iter_mut().find(|t| t.id == id) else { return };
        t.state = state;
        t.caps = caps;
        t.message = message.trim().to_string();
        t.summary = summary.unwrap_or_else(|| t.summary.clone());
        t.decided = Some(Instant::now());
        let line = format!("{} {} at {}: {}", state.as_str(), t.character, t.store, t.summary);
        s.note(line);
    }
}

impl HostState {
    fn offer_waits(&self, character_id: &str) -> bool {
        self.offers.iter().any(|o| o.character_id == character_id && o.state == OfferState::Pending)
    }
}

/// What this host hosts (party names, not codes).
fn announce(state: &Arc<Mutex<HostState>>) -> Announce {
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    Announce {
        app: APP_NAME.into(),
        version: crate::app_version().into(),
        host: s.name.clone(),
        port: s.port,
        parties: s.hosted.iter().map(|h| HostedInfo { id: h.party_id.clone(), name: h.name.clone() }).collect(),
    }
}

fn error(message: impl Into<String>) -> Response {
    Response::Error { message: message.into() }
}

fn db_err(e: DbError) -> Response {
    error(e.to_string())
}

/// The session's (party id, player id), checking it has a player.
fn who(state: &Arc<Mutex<HostState>>, token: &str, addr: SocketAddr) -> Result<(String, String, String), Response> {
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    s.sessions.retain(|x| now.duration_since(x.last_seen) < SESSION_TIMEOUT);
    let session = s.session(token).map_err(error)?;
    session.last_seen = now;
    session.addr = addr;
    let party = session.party_id.clone();
    let player = session.player_id.clone().ok_or_else(|| error("pick a player first"))?;
    let name = session.player.clone();
    if !s.hosted.iter().any(|h| h.party_id == party) {
        return Err(error("the GM stopped hosting this party"));
    }
    Ok((party, player, name))
}

/// Is this character the player's, in the hosted party?
async fn owned(db: &Db, id: &str, party: &str, player: &str) -> Result<fallout_core::CharacterRecord, Response> {
    let r = db.load_character(id).await.map_err(|_| error("that character isn't on the host"))?;
    if r.party_id != party || r.player_id != player {
        return Err(error("that character isn't yours in this party"));
    }
    Ok(r)
}

fn summary(old: &fallout_core::CharacterRecord, new: &fallout_core::CharacterRecord) -> String {
    let mut parts = Vec::new();
    if old.level != new.level {
        parts.push(format!("level {} -> {}", old.level, new.level));
    }
    if old.xp != new.xp {
        parts.push(format!("xp {} -> {}", old.xp, new.xp));
    }
    if old.perks != new.perks {
        parts.push("perks".into());
    }
    if old.skill_ranks != new.skill_ranks {
        parts.push("skills".into());
    }
    if old.special != new.special {
        parts.push("S.P.E.C.I.A.L.".into());
    }
    if old.weapons != new.weapons || old.apparel != new.apparel {
        parts.push("gear".into());
    }
    if old.consumables != new.consumables || old.ammo != new.ammo || old.gear != new.gear || old.caps != new.caps {
        parts.push("inventory".into());
    }
    if old.notes != new.notes {
        parts.push("notes".into());
    }
    if old.current_health != new.current_health || old.luck_points != new.luck_points {
        parts.push("HP / luck".into());
    }
    if parts.is_empty() {
        "other changes".into()
    } else {
        parts.join(", ")
    }
}

async fn handle(db: &Db, state: &Arc<Mutex<HostState>>, perks: &[Perk], goods: &Goods, req: Request, addr: SocketAddr) -> Response {
    match req {
        Request::Hello => Response::Hello(announce(state)),
        Request::Join { version, party_id, code } => {
            if let Some(why) = crate::mismatch(crate::app_version(), &version) {
                let theirs: String = version.chars().filter(|c| !c.is_control()).take(20).collect();
                let line = format!("{} couldn't join: they have version {theirs}, you have {}", addr.ip(), crate::app_version());
                state.lock().unwrap_or_else(|e| e.into_inner()).note(line);
                return error(why);
            }
            let (host, party) = {
                let s = state.lock().unwrap_or_else(|e| e.into_inner());
                let Some(h) = s.hosted.iter().find(|h| h.party_id == party_id) else {
                    return error("that party isn't hosted any more");
                };
                if !h.code.eq_ignore_ascii_case(code.trim()) {
                    return error("wrong join code");
                }
                (s.name.clone(), h.name.clone())
            };
            let players = match db.load_players().await {
                Ok(p) => p.into_iter().filter(|p| p.id != NIL_ID).map(|p| PlayerInfo { id: p.id, name: p.username }).collect(),
                Err(e) => return db_err(e),
            };
            let token = uuid::Uuid::new_v4().to_string();
            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
            s.sessions.push(SessionInfo {
                token: token.clone(),
                addr,
                party_id: party_id.clone(),
                party: party.clone(),
                player_id: None,
                player: String::new(),
                last_seen: Instant::now(),
            });
            s.note(format!("{} joined {party}", addr.ip()));
            Response::Joined { token, host, party_id, party, players }
        }
        Request::NewPlayer { token, name } => {
            if state.lock().unwrap_or_else(|e| e.into_inner()).session(&token).is_err() {
                return error("your session has ended; join again");
            }
            match db.add_player(&name).await {
                Ok(_) => match db.load_players().await {
                    Ok(p) => Response::Players {
                        players: p.into_iter().filter(|p| p.id != NIL_ID).map(|p| PlayerInfo { id: p.id, name: p.username }).collect(),
                    },
                    Err(e) => db_err(e),
                },
                Err(e) => db_err(e),
            }
        }
        Request::Choose { token, player_id } => {
            let players = match db.load_players().await {
                Ok(p) => p,
                Err(e) => return db_err(e),
            };
            let Some(p) = players.into_iter().find(|p| p.id == player_id && p.id != NIL_ID) else {
                return error("no such player on the host");
            };
            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
            let line = match s.session(&token) {
                Ok(session) => {
                    session.player_id = Some(p.id.clone());
                    session.player = p.username.clone();
                    session.last_seen = Instant::now();
                    format!("{} is playing as {} in {}", addr.ip(), p.username, session.party)
                }
                Err(e) => return error(e),
            };
            s.note(line);
            Response::Chosen { player: PlayerInfo { id: p.id, name: p.username } }
        }
        Request::Poll { token } => {
            let (party, player, _) = match who(state, &token, addr) {
                Ok(x) => x,
                Err(r) => return r,
            };
            status(db, state, perks, goods, &party, &player).await.unwrap_or_else(db_err)
        }
        Request::Pull { token, character_id } => {
            let (party, player, _) = match who(state, &token, addr) {
                Ok(x) => x,
                Err(r) => return r,
            };
            match owned(db, &character_id, &party, &player).await {
                Ok(r) => Response::Character { character_id, text: sync_text(&r), rev: fingerprint(&r) },
                Err(resp) => resp,
            }
        }
        Request::Push { token, character_id, text, base_rev } => {
            let (party, player, pname) = match who(state, &token, addr) {
                Ok(x) => x,
                Err(r) => return r,
            };
            let current = match owned(db, &character_id, &party, &player).await {
                Ok(r) => r,
                Err(resp) => return resp,
            };
            let rev = fingerprint(&current);
            if rev != base_rev {
                return Response::Conflict { rev };
            }
            let r = match record_from_sync(&text, &character_id, &player, &party) {
                Ok(r) => r,
                Err(e) => return db_err(e),
            };
            if let Err(e) = db.replace_character(&r).await {
                return db_err(e);
            }
            crate::mark_changed(&character_id);
            let saved = match db.load_character(&character_id).await {
                Ok(r) => r,
                Err(e) => return db_err(e),
            };
            let _ = pname;
            Response::Pushed { rev: fingerprint(&saved) }
        }
        Request::Upload { token, character_id, text } => {
            let (party, player, pname) = match who(state, &token, addr) {
                Ok(x) => x,
                Err(r) => return r,
            };
            if db.load_character(&character_id).await.is_ok() {
                return error("the host already has that character (offer your changes instead)");
            }
            let r = match record_from_sync(&text, &character_id, &player, &party) {
                Ok(r) => r,
                Err(e) => return db_err(e),
            };
            if let Err(e) = db.insert_character(&r).await {
                return db_err(e);
            }
            let saved = match db.load_character(&character_id).await {
                Ok(r) => r,
                Err(e) => return db_err(e),
            };
            let outside = db.outside_books(&saved, &party).await.unwrap_or_default();
            let mut line = format!("{pname} brought {} into the party", saved.name);
            if !outside.is_empty() {
                line.push_str(&format!("; from sourcebooks the party doesn't use: {}", outside.join(", ")));
            }
            state.lock().unwrap_or_else(|e| e.into_inner()).note(line);
            crate::mark_changed(&character_id);
            Response::Uploaded { character_id, rev: fingerprint(&saved) }
        }
        Request::Offer { token, character_id, text } => {
            let (party, player, pname) = match who(state, &token, addr) {
                Ok(x) => x,
                Err(r) => return r,
            };
            let current = match owned(db, &character_id, &party, &player).await {
                Ok(r) => r,
                Err(resp) => return resp,
            };
            let new = match record_from_sync(&text, &character_id, &player, &party) {
                Ok(r) => r,
                Err(e) => return db_err(e),
            };
            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
            s.offers.retain(|o| !(o.character_id == character_id && o.state == OfferState::Pending));
            s.next_offer += 1;
            let id = s.next_offer;
            let line = summary(&current, &new);
            s.offers.push(Offer {
                id,
                character_id,
                character: current.name.clone(),
                player: pname.clone(),
                party_id: party,
                text,
                summary: line.clone(),
                state: OfferState::Pending,
                decided: None,
            });
            s.note(format!("{pname} offers offline changes to {}: {line}", current.name));
            Response::Done
        }
        Request::Companion { token, npc_id, hp, luck, injuries, notes } => {
            let (party, player, _) = match who(state, &token, addr) {
                Ok(x) => x,
                Err(r) => return r,
            };
            let mut npc = match db.party_npc(&npc_id).await {
                Ok(n) => n,
                Err(e) => return db_err(e),
            };
            let Some(owner) = npc.owner_id.clone() else { return error("that NPC follows nobody") };
            if npc.party_id != party || owned(db, &owner, &party, &player).await.is_err() {
                return error("that companion isn't yours");
            }
            npc.current_health = hp.clamp(0, npc.max_health());
            npc.luck_points = luck.max(0);
            npc.injuries = injuries;
            npc.notes = notes;
            match db.save_party_npc(&npc).await {
                Ok(()) => {
                    crate::mark_changed(&owner);
                    Response::Done
                }
                Err(e) => db_err(e),
            }
        }
        Request::Trade { token, store_id, character_id, buy, sell, note } => {
            let (party, player, pname) = match who(state, &token, addr) {
                Ok(x) => x,
                Err(r) => return r,
            };
            let character = match owned(db, &character_id, &party, &player).await {
                Ok(r) => r,
                Err(resp) => return resp,
            };
            if state.lock().unwrap_or_else(|e| e.into_inner()).offer_waits(&character_id) {
                return error(OFFER_WAITS);
            }
            let store = match db.store(&store_id).await {
                Ok(s) if s.party_id == party && s.visible => s,
                _ => return error("that store isn't open"),
            };
            let tidy = |list: Vec<(String, u32)>| list.into_iter().filter(|(_, n)| *n > 0).collect::<Vec<_>>();
            let (buy, sell) = (tidy(buy), tidy(sell));
            if buy.is_empty() && sell.is_empty() {
                return error("there's nothing in the trade");
            }
            let theirs = sellables(&character, goods);
            let Some((price, _)) = quote(&store, &theirs, goods, &buy, &sell) else {
                return error("the store or your things changed in the meantime: look again");
            };
            let mut trade = Trade {
                id: 0,
                party_id: party,
                store_id: store.id.clone(),
                store: store.name.clone(),
                character_id: character.id.clone(),
                character: character.name.clone(),
                player_id: player,
                player: pname.clone(),
                summary: trade_summary(&store.stock, &theirs, goods, &buy, &sell),
                buy,
                sell,
                note: note.trim().chars().take(300).collect(),
                state: TradeState::Pending,
                caps: 0,
                message: String::new(),
                decided: None,
            };
            // only buying is ever free of the GM: selling is always looked at
            if store.free && trade.sell.is_empty() {
                let collector = character.perks.iter().any(|(p, _)| *p == CAP_COLLECTOR);
                trade.caps = settle(price, 0, collector);
                let deal = Deal {
                    store_id: trade.store_id.clone(),
                    character_id: trade.character_id.clone(),
                    buy: trade.buy.clone(),
                    sell: Vec::new(),
                    caps: trade.caps,
                };
                if let Err(e) = db.trade(&deal, goods).await {
                    return db_err(e);
                }
                crate::mark_changed(&trade.character_id);
                crate::mark_changed(&trade.store_id);
                trade.state = TradeState::Approved;
                trade.decided = Some(Instant::now());
            }
            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
            // asking again replaces what they asked before
            if trade.state == TradeState::Pending {
                s.trades.retain(|t| {
                    t.state != TradeState::Pending || t.character_id != trade.character_id || t.store_id != trade.store_id
                });
            }
            s.next_trade += 1;
            trade.id = s.next_trade;
            let verb = if trade.state == TradeState::Approved { "bought on their own" } else { "asks to trade" };
            s.note(format!("{} ({pname}) {verb} at {}: {}", trade.character, trade.store, trade.summary));
            let status = trade.status();
            s.trades.push(trade);
            Response::Traded(status)
        }
        Request::CancelTrade { token, trade_id } => {
            let (_, player, _) = match who(state, &token, addr) {
                Ok(x) => x,
                Err(r) => return r,
            };
            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
            s.trades.retain(|t| t.id != trade_id || t.player_id != player || t.state != TradeState::Pending);
            Response::Done
        }
        Request::Items { token } => {
            let (party, player, _) = match who(state, &token, addr) {
                Ok(x) => x,
                Err(r) => return r,
            };
            match db.items_for(&party, &player).await {
                Ok(items) => Response::Items { rev: items_rev(&items), items },
                Err(e) => db_err(e),
            }
        }
        Request::AskItem { token, ask } => {
            let (party, player, pname) = match who(state, &token, addr) {
                Ok(x) => x,
                Err(r) => return r,
            };
            if let Err(e) = db.ask_item(&party, &player, &ask).await {
                return db_err(e);
            }
            state.lock().unwrap_or_else(|e| e.into_inner()).note(format!("{pname} asks to add an item: {}", ask.draft.name.trim()));
            Response::Done
        }
        Request::DropItem { token, request_id } => {
            let (_, player, _) = match who(state, &token, addr) {
                Ok(x) => x,
                Err(r) => return r,
            };
            match db.drop_item_request(&request_id, &player).await {
                Ok(()) => Response::Done,
                Err(e) => db_err(e),
            }
        }
        Request::Leave { token } => {
            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(x) = s.sessions.iter().find(|x| x.token == token).cloned() {
                s.note(format!("{} left {}", if x.player.is_empty() { x.addr.ip().to_string() } else { x.player }, x.party));
            }
            s.sessions.retain(|x| x.token != token);
            Response::Done
        }
    }
}

fn items_rev(items: &[fallout_db::ItemDraft]) -> String {
    fallout_db::store_rev(&serde_json::to_string(items).unwrap_or_default())
}

async fn status(db: &Db, state: &Arc<Mutex<HostState>>, perks: &[Perk], goods: &Goods, party: &str, player: &str) -> Result<Response, DbError> {
    let party_name = {
        let s = state.lock().unwrap_or_else(|e| e.into_inner());
        s.hosted.iter().find(|h| h.party_id == party).map(|h| h.name.clone()).unwrap_or_default()
    };
    let (ap, _) = db.load_party_ap(party).await?;
    let players = db.load_players().await?;
    let origins = db.load_origins().await?;
    let mut characters = Vec::new();
    let mut cards = Vec::new();
    let mut mine = Vec::new();
    for c in db.list_characters().await?.into_iter().filter(|c| c.party_id == party) {
        let r = db.load_character(&c.id).await?;
        let is_mine = r.player_id == player;
        if is_mine {
            characters.push(RemoteChar { id: r.id.clone(), name: r.name.clone(), level: r.level as i64, rev: fingerprint(&r) });
            mine.push((r.id.clone(), r.name.clone()));
        }
        let facts = r.facts(|id| perks.iter().find(|p| p.id == id).map(|p| p.name.clone()));
        let (max_hp, max_luck, defense, initiative) = match &facts {
            Some(f) => {
                let s = derive(&effective_facts(f));
                (s.max_health as i64, s.max_luck_points as i64, s.defense as i64, s.initiative as i64)
            }
            None => (r.current_health, r.luck_points, 0, 0),
        };
        cards.push(PartyCard {
            id: r.id.clone(),
            name: r.name.clone(),
            player: players.iter().find(|p| p.id == r.player_id).map(|p| p.username.clone()).unwrap_or_default(),
            origin: origins.iter().find(|o| o.id == r.origin_id).map(|o| o.name.clone()).unwrap_or_default(),
            level: r.level as i64,
            hp: r.current_health,
            max_hp,
            luck: r.luck_points,
            max_luck,
            rads: r.rad_points,
            defense,
            initiative,
            injuries: r.injuries.iter().sum(),
            mine: is_mine,
        });
    }
    let mut companions = Vec::new();
    for n in db.party_npcs(party).await? {
        let Some(owner) = n.owner_id.clone() else { continue };
        let Some((_, owner_name)) = mine.iter().find(|(id, _)| *id == owner) else { continue };
        companions.push(CompanionView {
            id: n.id.clone(),
            name: n.name().to_string(),
            role: n.role.label().to_string(),
            owner: owner_name.clone(),
            hp: n.current_health,
            max_hp: n.max_health(),
            luck: n.luck_points,
            injuries: n.injuries.clone(),
            notes: n.notes.clone(),
            draft: n.dressed(),
        });
    }
    let offers = {
        let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        s.offers.retain(|o| o.decided.is_none_or(|d| now.duration_since(d) < OFFER_KEEP));
        s.offers
            .iter()
            .filter(|o| o.party_id == party && mine.iter().any(|(id, _)| *id == o.character_id))
            .map(|o| OfferStatus { character_id: o.character_id.clone(), state: o.state.as_str().into() })
            .collect()
    };
    let settlements = settlement_views(db, party, goods).await?;
    let factions = db
        .factions(party)
        .await?
        .iter()
        .filter(|f| f.visible)
        .map(|f| FactionView {
            own: characters
                .iter()
                .filter(|c| f.state.has_own(&c.id))
                .map(|c| {
                    let rank = f.state.standing(Some(&c.id)).rank.clamp(0, 5);
                    (c.name.clone(), rank, f.state.meaning(rank).into())
                })
                .collect(),
            ..faction_view(f)
        })
        .collect();
    let mut vehicles = Vec::new();
    for v in db.party_vehicles(party).await?.into_iter().filter(|v| v.visible) {
        let stock = db.store(&v.id).await.map(|s| s.stock).unwrap_or_default();
        vehicles.push(vehicle_view(v, &stock, goods, |id| cards.iter().find(|c| c.id == id).map(|c| c.name.clone())));
    }
    let shops = db.stores(party).await?.iter().filter(|s| s.visible).map(|s| shop_view(s, goods)).collect();
    let trades = {
        let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        s.trades.retain(|t| t.decided.is_none_or(|d| now.duration_since(d) < OFFER_KEEP));
        s.trades.iter().filter(|t| t.party_id == party && t.player_id == player).map(Trade::status).collect()
    };
    let mut requests = db.item_requests_of(player).await?;
    requests.retain(|q| q.party_id == party);
    Ok(Response::Status(Status { party: party_name, ap, characters, offers, cards, companions, shops, trades, settlements, factions, vehicles, specific_junk: db.specific_junk(party).await?, parched: db.parched(party).await?, sourcebooks: db.party_sourcebooks(party).await?, items_rev: items_rev(&db.items_for(party, player).await?), requests }))
}
