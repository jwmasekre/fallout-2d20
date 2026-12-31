//! Hosting a game and joining one (2.6.0). See `fallout_net`.
//!
//! * host: the GM starts listening, picks which parties to host (each gets
//!   a join code), sees who's connected, and accepts or rejects changes
//!   players made offline
//! * join: find hosts on the network, enter a party's join code, pick or
//!   make a player, then open that player's characters (local copies kept
//!   in step), bring in a character from this computer, see the party and
//!   look after companions

use std::time::Duration;

use eframe::egui;
use tokio::runtime::Runtime;

use crate::npc_page::block_ui;
use crate::scale::px;
use crate::trade_ui::{basket_ui, caps_text, owned, sum_text, Basket};
use crate::widgets::header;
use fallout_db::{CharacterSummary, Db, PartyRow, NIL_ID};
use fallout_net::{ask_address, discover, local_address, Found, Host, Session, TCP_PORT, UDP_PORT};

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);

const NO_STORES: &str = "none open: the GM opens a store to players with \"open to players\" on the store's page";

pub enum LanAction {
    None,
    Back,
    /// Open this (local) character's sheet.
    Open(String),
    /// Make a character for the joined game, as this local player and party.
    Create { player: String, party: String },
    /// A second version of one of theirs, for it.
    Again(String),
    /// Go on with one that was started for it.
    Finish(String),
}

fn machine_name() -> String {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "game master".into())
}

fn ago(t: std::time::Instant) -> String {
    let s = t.elapsed().as_secs();
    if s < 60 {
        format!("{s}s ago")
    } else {
        format!("{}m ago", s / 60)
    }
}

// ------------------------------------------------------------------ host

pub struct HostPage {
    pub host: Option<Host>,
    name: String,
    parties: Vec<PartyRow>,
    loaded: bool,
    message: Option<(bool, String)>,
    /// The offer that's being looked at.
    review: Option<Review>,
}

/// What an offer changes, read again now and then: the GM's copy may change
/// while they look.
struct Review {
    offer: u64,
    changes: Result<Vec<fallout_db::Change>, String>,
    read: std::time::Instant,
}

impl Default for HostPage {
    fn default() -> Self {
        HostPage { host: None, name: machine_name(), parties: Vec::new(), loaded: false, message: None, review: None }
    }
}

impl HostPage {
    /// The hosted parties with their join codes, for the top bar.
    pub fn codes(&self) -> Vec<(String, String)> {
        let Some(h) = &self.host else { return Vec::new() };
        let s = h.state.lock().unwrap_or_else(|e| e.into_inner());
        s.hosted.iter().map(|p| (p.name.clone(), p.code.clone())).collect()
    }

    /// "hosting 2 parties, 3 players" for the main menu.
    pub fn summary(&self) -> Option<String> {
        let h = self.host.as_ref()?;
        let s = h.state.lock().unwrap_or_else(|e| e.into_inner());
        let players = s.sessions.iter().filter(|x| x.player_id.is_some()).count();
        let pending = s.offers.iter().filter(|o| o.state == fallout_net::OfferState::Pending).count();
        let mut text = format!("hosting {} part{}, {players} player{}", s.hosted.len(), if s.hosted.len() == 1 { "y" } else { "ies" }, if players == 1 { "" } else { "s" });
        let trades = s.trades.iter().filter(|t| t.state == fallout_net::TradeState::Pending).count();
        if trades > 0 {
            text.push_str(&format!(", {trades} trade{} waiting", if trades == 1 { "" } else { "s" }));
        }
        if pending > 0 {
            text.push_str(&format!(", {pending} change{} to review", if pending == 1 { "" } else { "s" }));
        }
        Some(text)
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> LanAction {
        let mut action = LanAction::None;
        if !self.loaded {
            self.loaded = true;
            self.parties = runtime
                .block_on(db.load_parties())
                .map(|p| p.into_iter().filter(|p| p.id != NIL_ID).collect())
                .unwrap_or_default();
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::widgets::inverted(ui, "< gm tools")).clicked() {
                action = LanAction::Back;
                // parties made meanwhile show next time
                self.loaded = false;
            }
            ui.heading("host a game");
        });
        match &self.message {
            Some((ok, t)) => {
                ui.colored_label(if *ok { OK } else { WARN }, t.as_str());
            }
            None => {
                ui.label(" ");
            }
        }
        ui.weak(format!("this app is version {}: players need the same version to join", fallout_net::app_version()));
        // keep the screen fresh while players come and go
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let Some(host) = &self.host else {
            ui.label(
                "Hosting lets players on this network join one of your parties from their own app, play as one of your \
                 players and keep their characters in step with yours.",
            );
            ui.horizontal(|ui| {
                ui.label("host name");
                ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(px(ui, 220.0)));
                if ui.button("start hosting").clicked() {
                    match Host::start(runtime, db.clone(), &self.name, TCP_PORT, UDP_PORT) {
                        Ok(h) => {
                            self.host = Some(h);
                            self.message = Some((true, "listening: pick the parties to host".into()));
                        }
                        Err(e) => self.message = Some((false, e)),
                    }
                }
            });
            ui.label(
                egui::RichText::new(format!(
                    "uses TCP port {TCP_PORT} and UDP port {UDP_PORT}; Windows may ask to let the app through its firewall (private networks)"
                ))
                .weak(),
            );
            return action;
        };
        let mut stop = false;
        let mut toggle: Option<(String, String, bool)> = None;
        let mut recode: Option<String> = None;
        let mut kick: Option<String> = None;
        let mut decide: Option<(u64, bool)> = None;
        let mut look: Option<u64> = None;
        if let Some(r) = self.review.as_mut().filter(|r| r.read.elapsed() > Duration::from_secs(2)) {
            *r = Review { offer: r.offer, changes: host.offer_changes(runtime, r.offer), read: std::time::Instant::now() };
        }
        {
            let s = host.state.lock().unwrap_or_else(|e| e.into_inner());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("hosting as \"{}\" on port {}", s.name, s.port)).strong());
                if ui.button("stop hosting").clicked() {
                    stop = true;
                }
            });
            let address = match local_address() {
                Some(ip) if s.port == TCP_PORT => ip.to_string(),
                Some(ip) => format!("{ip}:{}", s.port),
                None => "this computer's address".to_string(),
            };
            ui.label(format!("players who don't see the game in their list can connect to {address}"));
            ui.separator();
            ui.label(header(ui, "PARTIES"));
            egui::Grid::new("host_parties").num_columns(3).spacing([px(ui, 12.0), px(ui, 4.0)]).show(ui, |ui| {
                for p in &self.parties {
                    let hosted = s.hosted.iter().find(|h| h.party_id == p.id);
                    let mut on = hosted.is_some();
                    if ui.checkbox(&mut on, p.name.as_str()).changed() {
                        toggle = Some((p.id.clone(), p.name.clone(), on));
                    }
                    match hosted {
                        Some(h) => {
                            ui.label(egui::RichText::new(format!("join code {}", h.code)).strong().monospace());
                            if ui.small_button("new code").clicked() {
                                recode = Some(p.id.clone());
                            }
                        }
                        None => {
                            ui.label("");
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
            ui.separator();
            ui.label(header(ui, "PLAYERS CONNECTED"));
            if s.sessions.is_empty() {
                ui.label(egui::RichText::new("nobody yet").weak());
            }
            egui::Grid::new("host_sessions").num_columns(5).striped(true).spacing([px(ui, 12.0), px(ui, 3.0)]).show(ui, |ui| {
                for x in &s.sessions {
                    ui.label(if x.player.is_empty() { "(picking a player)".to_string() } else { x.player.clone() });
                    ui.label(x.party.as_str());
                    ui.label(x.addr.ip().to_string());
                    ui.label(ago(x.last_seen));
                    if ui.small_button("disconnect").clicked() {
                        kick = Some(x.token.clone());
                    }
                    ui.end_row();
                }
            });
            let pending: Vec<_> = s.offers.iter().filter(|o| o.state == fallout_net::OfferState::Pending).collect();
            if !pending.is_empty() {
                ui.separator();
                ui.label(header(ui, "CHANGES MADE OFFLINE"));
                ui.label(egui::RichText::new("a player changed these while away (a level up, say): accepting replaces your copy").weak());
                for o in pending {
                    let review = self.review.as_ref().filter(|r| r.offer == o.id);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(format!("{} ({})", o.character, o.player)).strong());
                        if ui.button(if review.is_some() { "hide changes" } else { "see changes" }).clicked() {
                            look = Some(o.id);
                        }
                        if ui.button("accept").clicked() {
                            decide = Some((o.id, true));
                        }
                        if ui.button("reject").clicked() {
                            decide = Some((o.id, false));
                        }
                        ui.label(o.summary.as_str());
                    });
                    if let Some(r) = review {
                        ui.indent(("host_offer", o.id), |ui| review_ui(ui, &r.changes));
                    }
                }
            }
            ui.separator();
            egui::CollapsingHeader::new(header(ui, "LOG")).id_salt("host_log").show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(px(ui, 200.0)).stick_to_bottom(true).show(ui, |ui| {
                    for l in &s.log {
                        ui.label(l.as_str());
                    }
                });
            });
        }
        if let Some((id, name, on)) = toggle {
            host.set_hosted(&id, &name, on);
        }
        if let Some(id) = recode {
            host.new_code(&id);
        }
        if let Some(t) = kick {
            host.kick(&t);
        }
        if let Some(offer) = look {
            self.review = match self.review.take() {
                Some(r) if r.offer == offer => None,
                _ => Some(Review { offer, changes: host.offer_changes(runtime, offer), read: std::time::Instant::now() }),
            };
        }
        if let Some((id, accept)) = decide {
            self.review = self.review.take().filter(|r| r.offer != id);
            if let Err(e) = host.decide(runtime, id, accept) {
                self.message = Some((false, e));
            }
        }
        if stop {
            host.stop();
            self.host = None;
            self.message = Some((true, "stopped hosting".into()));
        }
        action
    }
}

fn review_ui(ui: &mut egui::Ui, changes: &Result<Vec<fallout_db::Change>, String>) {
    let changes = match changes {
        Ok(c) => c,
        Err(e) => {
            ui.colored_label(WARN, e.as_str());
            return;
        }
    };
    if changes.is_empty() {
        ui.label("no difference: it's the same as your copy");
        return;
    }
    ui.weak("your copy now -> after accepting; + is added, - is removed. What you changed yourself since they last played is undone too.");
    for c in changes {
        ui.label(egui::RichText::new(c.part).strong());
        for line in &c.lines {
            ui.label(format!("  {line}"));
        }
    }
}

// ------------------------------------------------------------------ join

pub struct JoinPage {
    pub session: Option<Session>,
    found: Vec<Found>,
    searched: bool,
    pick: Option<(usize, String)>,
    code: String,
    address: String,
    new_player: String,
    upload_pick: Option<String>,
    /// Getting the host's version: the app sets it.
    pub upgrade: crate::updates::Upgrade,
    /// What the picked one has from books the party doesn't use.
    outside: Option<(String, Vec<String>)>,
    local: Vec<CharacterSummary>,
    /// When `local` was read: characters are made and imported on other pages.
    local_read: Option<std::time::Instant>,
    injury_pick: String,
    message: Option<(bool, String)>,
    /// The store being visited.
    visit: Option<Visit>,
    /// Their own items, for the GM (8.17.0).
    workshop: Option<crate::workshop_page::WorkshopPage>,
    /// The stores window on a character's sheet, with its own visit and message.
    pub sheet_stores: bool,
    sheet_visit: Option<Visit>,
    sheet_message: Option<(bool, String)>,
    goods: Option<std::sync::Arc<fallout_core::store::Goods>>,
    /// `fallout_net::generation()` when they were read.
    goods_read: u64,
}

/// A player at a store, with one of their characters.
struct Visit {
    store_id: String,
    character_id: String,
    basket: Basket,
    note: String,
    /// The character as of the last sync.
    record: Option<fallout_core::CharacterRecord>,
    read: Option<std::time::Instant>,
}

impl Visit {
    fn new(store_id: &str, character_id: &str) -> Visit {
        Visit {
            store_id: store_id.into(),
            character_id: character_id.into(),
            basket: Basket::default(),
            note: String::new(),
            record: None,
            read: None,
        }
    }
}

impl Default for JoinPage {
    fn default() -> Self {
        JoinPage {
            session: None,
            found: Vec::new(),
            searched: false,
            pick: None,
            code: String::new(),
            address: String::new(),
            new_player: String::new(),
            upload_pick: None,
            upgrade: Default::default(),
            outside: None,
            local: Vec::new(),
            local_read: None,
            injury_pick: "Head".into(),
            message: None,
            visit: None,
            workshop: None,
            sheet_stores: false,
            sheet_visit: None,
            sheet_message: None,
            goods: None,
            goods_read: 0,
        }
    }
}

/// Their name with the origin, which the party's list has.
fn title(status: &fallout_net::Status, id: &str, name: &str) -> String {
    let origin = status.cards.iter().find(|c| c.id == id).map(|c| c.origin.as_str()).unwrap_or_default();
    fallout_db::titled(name, origin)
}

impl JoinPage {
    /// "playing in Book club (gm-pc)" for the main menu.
    pub fn summary(&self) -> Option<String> {
        let s = self.session.as_ref()?;
        let st = s.lock();
        if st.ended {
            return Some("the game you joined has ended".into());
        }
        Some(format!("playing in {} ({}){}", st.party, st.host, if st.connected { "" } else { ": reconnecting" }))
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> LanAction {
        let mut action = LanAction::None;
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::widgets::inverted(ui, "< main menu")).clicked() {
                action = LanAction::Back;
            }
            ui.heading("join a game");
        });
        match &self.message {
            Some((ok, t)) => {
                ui.colored_label(if *ok { OK } else { WARN }, t.as_str());
            }
            None => {
                ui.label(" ");
            }
        }
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        if self.session.is_none() {
            self.find_ui(ui, runtime, db);
            return action;
        }
        let picked = self.session.as_ref().map(|s| s.lock().player.is_some()).unwrap_or(false);
        if !picked {
            self.player_ui(ui, runtime);
            return action;
        }
        if let Some(a) = self.game_ui(ui, runtime, db) {
            action = a;
        }
        action
    }

    fn find_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        if !self.searched {
            self.search(runtime);
        }
        ui.horizontal(|ui| {
            ui.label(header(ui, "GAMES ON THIS NETWORK"));
            if ui.button("look again").clicked() {
                self.search(runtime);
            }
        });
        if self.found.is_empty() {
            ui.label(egui::RichText::new("no hosts answered; the GM needs to be hosting, on the same network").weak());
        }
        let mine = fallout_net::app_version();
        ui.weak(format!("this app is version {mine}; the host's has to be the same"));
        for (i, f) in self.found.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(f.announce.host.as_str()).strong());
                ui.label(egui::RichText::new(f.addr.ip().to_string()).weak());
                if f.announce.version == mine {
                    ui.colored_label(OK, format!("version {mine}"));
                }
            });
            if let Some(why) = fallout_net::mismatch(&f.announce.version, mine) {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(WARN, why);
                    let newer = fallout_net::version_number(&f.announce.version) > fallout_net::version_number(mine);
                    // (the host's, also when there's a newer one)
                    if let Some(page) = fallout_net::updates::page(&f.announce.version).filter(|_| newer) {
                        self.upgrade.ui(ui, runtime, &f.announce.version);
                        if ui.button("open its page").on_hover_text("on GitHub, to download it yourself").clicked() {
                            crate::updates::open(ui, &page);
                        }
                    }
                });
            }
            if f.announce.parties.is_empty() {
                ui.label(egui::RichText::new("   not hosting any parties yet").weak());
            }
            for p in &f.announce.parties {
                ui.horizontal(|ui| {
                    ui.add_space(px(ui, 18.0));
                    let on = self.pick.as_ref() == Some(&(i, p.id.clone()));
                    let same = f.announce.version == mine;
                    if ui.add_enabled(same, egui::SelectableLabel::new(on, p.name.as_str())).clicked() {
                        self.pick = Some((i, p.id.clone()));
                    }
                });
            }
        }
        ui.add_space(px(ui, 6.0));
        ui.horizontal_wrapped(|ui| {
            ui.label("not listed? connect by address");
            ui.add(egui::TextEdit::singleline(&mut self.address).hint_text("192.168.1.20").desired_width(px(ui, 180.0)));
            if ui.button("connect").on_hover_text("the GM's host screen shows the address").clicked() {
                match ask_address(runtime, &self.address) {
                    Ok(f) => {
                        let n = f.announce.parties.len();
                        match self.found.iter().position(|x| x.addr == f.addr) {
                            Some(i) => self.found[i] = f,
                            None => self.found.push(f),
                        }
                        self.message = Some((true, format!("found the host: {n} part{} hosted", if n == 1 { "y" } else { "ies" })));
                    }
                    Err(e) => self.message = Some((false, e)),
                }
            }
        });
        // (one with another version can't be joined: it says why above)
        let joinable = |i: &usize| self.found.get(*i).is_some_and(|f| f.announce.version == mine);
        if let Some((i, party_id)) = self.pick.clone().filter(|(i, _)| joinable(i)) {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("join code");
                ui.add(egui::TextEdit::singleline(&mut self.code).desired_width(px(ui, 100.0)).hint_text("ABC123"));
                if ui.button("join").clicked() {
                    if let Some(f) = self.found.get(i) {
                        match Session::join(runtime, db.clone(), f.addr, &party_id, &self.code) {
                            Ok(s) => {
                                self.session = Some(s);
                                self.message = Some((true, "joined: pick who you play as".into()));
                            }
                            Err(e) => self.message = Some((false, e)),
                        }
                    }
                }
            });
            ui.label(egui::RichText::new("the GM's host screen shows each party's join code").weak());
        }
    }

    fn search(&mut self, runtime: &Runtime) {
        self.searched = true;
        #[cfg(target_os = "android")]
        crate::android::lan(true);
        match discover(runtime, Duration::from_millis(1200), &[]) {
            Ok(f) => self.found = f,
            Err(e) => self.message = Some((false, format!("couldn't look for games: {e}"))),
        }
        #[cfg(target_os = "android")]
        crate::android::lan(false);
    }

    fn player_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime) {
        let Some(s) = self.session.as_mut() else { return };
        let (party, host, players) = {
            let st = s.lock();
            (st.party.clone(), st.host.clone(), st.players.clone())
        };
        ui.label(egui::RichText::new(format!("{party}, hosted by {host}")).strong());
        ui.label(header(ui, "WHO ARE YOU?"));
        let mut choose = None;
        for p in &players {
            if ui.button(p.name.as_str()).clicked() {
                choose = Some(p.id.clone());
            }
        }
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_player).hint_text("a new player").desired_width(px(ui, 200.0)));
            if ui.button("add me").clicked() {
                match s.new_player(runtime, &self.new_player) {
                    Ok(()) => self.new_player.clear(),
                    Err(e) => self.message = Some((false, e)),
                }
            }
        });
        if let Some(id) = choose {
            match s.choose(runtime, &id) {
                Ok(()) => self.message = Some((true, "your characters are copied here and kept in step".into())),
                Err(e) => self.message = Some((false, e)),
            }
        }
        if ui.add(crate::widgets::inverted(ui, "leave")).clicked() {
            s.leave(runtime);
            self.session = None;
        }
    }

    pub fn set_error(&mut self, e: String) {
        self.message = Some((false, e));
    }

    /// Brings a character that was just made for the joined game into it.
    pub fn bring(&mut self, runtime: &Runtime, id: &str) {
        self.local_read = None;
        let Some(s) = &self.session else { return };
        self.message = Some(match s.upload(runtime, id) {
            Ok(()) => (true, "your new character is in the game".into()),
            Err(e) => (false, format!("your new character is saved here, but isn't in the game yet ({e}): bring it in below")),
        });
    }

    /// Returns a character to open, make or finish.
    fn game_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> Option<LanAction> {
        let mut open = None;
        let mut leave = false;
        let s = self.session.as_ref()?;
        let st = s.lock().clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!(
                "{} in {}, hosted by {}",
                st.player.as_ref().map(|p| p.name.as_str()).unwrap_or(""),
                st.party,
                st.host
            ))
            .strong());
            if st.ended {
                ui.colored_label(WARN, "the session has ended (your copies are kept)");
            } else if st.connected {
                ui.colored_label(OK, match st.last_sync {
                    Some(t) => format!("in step ({})", ago(t)),
                    None => "connected".into(),
                });
            } else {
                ui.colored_label(WARN, format!("can't reach the host: {}", st.error.clone().unwrap_or_default()));
            }
            if ui.add(crate::widgets::inverted(ui, "leave")).clicked() {
                leave = true;
            }
        });
        let status = st.status.clone();
        if let (Some(status), true) = (&status, self.visit.is_some()) {
            self.visit_ui(ui, runtime, db, status, st.last_sync, false);
            if leave {
                self.leave(runtime);
            }
            return None;
        }
        if let (Some(status), Some(page), false) = (&status, &mut self.workshop, st.ended) {
            use crate::workshop_page::{Desk, Wish};
            let parties = [(st.party_id.clone(), st.party.clone())];
            match page.show(ui, runtime, db, Desk::Player { parties: &parties, requests: &status.requests }) {
                Wish::Back => self.workshop = None,
                Wish::Send(_, ask) => page.done(s.ask_item(runtime, &ask).map(|_| format!("sent {} to the GM", ask.draft.name.trim()))),
                Wish::Drop(id) => page.done(s.drop_item(runtime, &id).map(|_| "it's off the list".into())),
                Wish::Answer(..) | Wish::Save(..) | Wish::Delete(..) | Wish::None => {}
            }
            if leave {
                self.leave(runtime);
            }
            return None;
        }
        if self.local_read.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
            self.local = runtime.block_on(db.list_characters()).unwrap_or_default();
            self.local_read = Some(std::time::Instant::now());
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(header(ui, "YOUR CHARACTERS"));
            if let Some(status) = &status {
                ui.label(format!("party AP: {}", status.ap));
                if status.characters.is_empty() {
                    ui.label(egui::RichText::new("none in this party yet: make a new one, or bring one in below").weak());
                }
                for c in &status.characters {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(format!("open {}", title(status, &c.id, &c.name))).clicked() {
                            open = Some(LanAction::Open(c.id.clone()));
                        }
                        ui.label(format!("level {}", c.level));
                        if let Some(o) = status.offers.iter().find(|o| o.character_id == c.id && o.state == "pending") {
                            let _ = o;
                            ui.colored_label(WARN, "offline changes waiting for the GM");
                        }
                        // (it's copied here with the first sync)
                        let here = self.local.iter().any(|l| l.id == c.id && l.accepted);
                        if ui
                            .add_enabled(here && st.connected, egui::Button::new("new version").small())
                            .on_hover_text("a copy in character creation, to change the origin or anything else; it joins the game when you finish it, and this one stays as it is")
                            .clicked()
                        {
                            open = Some(LanAction::Again(c.id.clone()));
                        }
                    });
                }
            }
            for c in self.local.iter().filter(|c| !c.accepted && c.player_id == st.local_player_id && c.party_id == st.local_party_id) {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(format!("finish {}", c.title())).clicked() {
                        open = Some(LanAction::Finish(c.id.clone()));
                    }
                    ui.weak("not finished yet");
                });
            }
            if ui
                .add_enabled(st.connected, egui::Button::new("new character"))
                .on_hover_text("it joins the game when you finish it")
                .clicked()
            {
                open = Some(LanAction::Create { player: st.local_player_id.clone(), party: st.local_party_id.clone() });
            }
            ui.label(
                egui::RichText::new(
                    "changes you make are sent to the GM as you play; the GM's changes (damage, XP) come back here. \
                     If you both change a character at once, the GM's copy is kept. Changes made while not \
                     connected (a level up between sessions) go to the GM to accept when you next join.",
                )
                .weak(),
            );

            if let Some(status) = &status {
                ui.add_space(px(ui, 6.0));
                ui.label(header(ui, "STORES"));
                if status.shops.is_empty() {
                    ui.weak(NO_STORES);
                }
                for shop in &status.shops {
                    ui.horizontal_wrapped(|ui| {
                        let can = !status.characters.is_empty();
                        if ui.add_enabled(can, egui::Button::new(format!("visit {}", shop.name))).clicked() {
                            self.visit = Some(Visit::new(&shop.id, ""));
                        }
                        ui.weak(&shop.about);
                    });
                }
                trades_ui(ui, runtime, s, status, None, &mut self.message);
                for (i, place) in status.settlements.iter().enumerate() {
                    settlement_ui(ui, i, place);
                }
                vehicles_ui(ui, &status.vehicles);
                factions_ui(ui, &status.factions);
            }
            if let Some(status) = &status {
                ui.add_space(px(ui, 6.0));
                ui.label(header(ui, "YOUR OWN ITEMS"));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("make an item").on_hover_text("a weapon, some armor or anything else, for the GM to approve").clicked() {
                        self.workshop = Some(Default::default());
                    }
                    let waiting = status.requests.iter().filter(|q| q.state == fallout_db::AskState::Waiting).count();
                    if waiting > 0 {
                        ui.weak(format!("{waiting} waiting for the GM"));
                    }
                });
            }
            // bring in a character from this computer or phone
            ui.add_space(px(ui, 6.0));
            ui.label(header(ui, "BRING IN A CHARACTER"));
            let links = runtime.block_on(db.remote_links()).unwrap_or_default();
            let free: Vec<CharacterSummary> = self
                .local
                .iter()
                .filter(|c| c.accepted && !links.iter().any(|l| l.character_id == c.id))
                .cloned()
                .collect();
            ui.horizontal_wrapped(|ui| {
                let label = self
                    .upload_pick
                    .as_deref()
                    .and_then(|id| free.iter().find(|c| c.id == id))
                    .map(|c| format!("{}, level {}", c.title(), c.level))
                    .unwrap_or_else(|| "pick one of your characters".into());
                egui::ComboBox::from_id_salt("lan_upload").selected_text(label).width(px(ui, 260.0)).show_ui(ui, |ui| {
                    for c in &free {
                        ui.selectable_value(&mut self.upload_pick, Some(c.id.clone()), format!("{}, level {}", c.title(), c.level));
                    }
                });
                if ui.add_enabled(self.upload_pick.is_some(), egui::Button::new("bring into the game")).clicked() {
                    if let Some(id) = self.upload_pick.take() {
                        match s.upload(runtime, &id) {
                            Ok(()) => self.message = Some((true, "brought into the game".into())),
                            Err(e) => self.message = Some((false, e)),
                        }
                        self.local_read = None;
                    }
                }
            });
            if let Some(id) = &self.upload_pick {
                if self.outside.as_ref().is_none_or(|(looked, _)| looked != id) {
                    let found = runtime.block_on(async {
                        let record = db.load_character(id).await?;
                        db.outside_books(&record, &st.local_party_id).await
                    });
                    self.outside = Some((id.clone(), found.unwrap_or_default()));
                }
                if let Some((_, outside)) = &self.outside {
                    crate::widgets::outside_books(ui, outside);
                }
            }
            ui.label(
                egui::RichText::new("one you already have on this device (import a file from the main menu first); you keep your copy")
                    .weak(),
            );

            if let Some(status) = &status {
                // the party
                ui.add_space(px(ui, 6.0));
                ui.label(header(ui, "THE PARTY"));
                if crate::layout::narrow(ui) {
                    // ten columns don't fit a phone: two lines each
                    for c in &status.cards {
                        ui.horizontal_wrapped(|ui| {
                            let name = egui::RichText::new(c.name.as_str());
                            ui.label(if c.mine { name.strong().underline() } else { name.strong() });
                            ui.weak(format!("{}, {} {}", c.player, c.origin, c.level));
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(px(ui, 12.0));
                            let hp = egui::RichText::new(format!("HP {}/{}", c.hp, c.max_hp));
                            ui.label(if c.hp <= 0 { hp.color(WARN) } else { hp });
                            ui.label(format!("luck {}/{}  def {}  init {}", c.luck, c.max_luck, c.defense, c.initiative));
                            if c.rads > 0 {
                                ui.label(format!("rads {}", c.rads));
                            }
                            if c.injuries > 0 {
                                ui.colored_label(WARN, format!("injuries {}", c.injuries));
                            }
                        });
                    }
                } else {
                    egui::Grid::new("lan_party").striped(true).spacing([px(ui, 12.0), px(ui, 3.0)]).show(ui, |ui| {
                        for h in ["name", "player", "origin", "level", "HP", "luck", "def", "init", "rads", "injuries"] {
                            ui.label(header(ui, h));
                        }
                        ui.end_row();
                        for c in &status.cards {
                            let name = egui::RichText::new(c.name.as_str());
                            ui.label(if c.mine { name.strong() } else { name });
                            ui.label(c.player.as_str());
                            ui.label(c.origin.as_str());
                            ui.label(c.level.to_string());
                            let hp = egui::RichText::new(format!("{}/{}", c.hp, c.max_hp));
                            ui.label(if c.hp <= 0 { hp.color(WARN) } else { hp });
                            ui.label(format!("{}/{}", c.luck, c.max_luck));
                            ui.label(c.defense.to_string());
                            ui.label(c.initiative.to_string());
                            ui.label(c.rads.to_string());
                            ui.label(if c.injuries > 0 { c.injuries.to_string() } else { "-".into() });
                            ui.end_row();
                    }
                });
                }

                // companions
                if !status.companions.is_empty() {
                    ui.add_space(px(ui, 6.0));
                    ui.label(header(ui, "COMPANIONS AND ALLIES"));
                }
                for c in &status.companions {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let mut changed = c.clone();
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new(c.name.as_str()).strong());
                            ui.label(egui::RichText::new(format!("{} of {}", c.role, c.owner)).weak());
                            ui.separator();
                            ui.label("HP");
                            if ui.small_button("-").clicked() {
                                changed.hp = (c.hp - 1).max(0);
                            }
                            ui.label(egui::RichText::new(format!("{}/{}", c.hp, c.max_hp)).strong());
                            if ui.small_button("+").clicked() {
                                changed.hp = (c.hp + 1).min(c.max_hp);
                            }
                            if c.hp <= 0 {
                                ui.colored_label(WARN, "defeated");
                            }
                            ui.label("luck");
                            if ui.small_button("-").clicked() {
                                changed.luck = (c.luck - 1).max(0);
                            }
                            ui.label(c.luck.to_string());
                            if ui.small_button("+").clicked() {
                                changed.luck = c.luck + 1;
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("injuries");
                            for (k, inj) in c.injuries.iter().enumerate() {
                                if ui.small_button(format!("{inj} x")).clicked() {
                                    changed.injuries.remove(k);
                                }
                            }
                            let places = c.draft.hits().locations();
                            if !places.contains(&self.injury_pick.as_str()) {
                                self.injury_pick = places[0].into();
                            }
                            egui::ComboBox::from_id_salt(("lan_inj", &c.id)).selected_text(self.injury_pick.as_str()).show_ui(ui, |ui| {
                                for l in places {
                                    ui.selectable_value(&mut self.injury_pick, l.to_string(), l);
                                }
                            });
                            if ui.small_button("add").clicked() {
                                changed.injuries.push(self.injury_pick.clone());
                            }
                        });
                        egui::CollapsingHeader::new("stat block").id_salt(("lan_block", &c.id)).show(ui, |ui| {
                            block_ui(ui, &c.draft.to_block("party NPC"));
                        });
                        if changed != *c {
                            if let Err(e) = s.companion(runtime, &changed) {
                                self.message = Some((false, e));
                            }
                        }
                    });
                }
            }

            if !st.messages.is_empty() {
                ui.add_space(px(ui, 6.0));
                ui.label(header(ui, "WHAT HAPPENED"));
                for m in st.messages.iter().rev().take(10) {
                    ui.label(m.as_str());
                }
            }
        });
        if leave {
            self.leave(runtime);
        }
        open
    }

    fn leave(&mut self, runtime: &Runtime) {
        if let Some(mut s) = self.session.take() {
            s.leave(runtime);
        }
        self.visit = None;
        self.workshop = None;
        self.message = Some((true, "left the game; your copies are kept".into()));
        self.searched = false;
    }

    /// Opens the stores window for a sheet.
    pub fn open_stores(&mut self) {
        self.sheet_stores = true;
        self.sheet_visit = None;
        self.sheet_message = None;
    }

    /// The joined game's stores, in a window over this character's sheet.
    pub fn stores_window(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db, character_id: &str) {
        if !self.sheet_stores {
            return;
        }
        // what the GM opens, and what they say to a trade, shows up by itself
        ctx.request_repaint_after(Duration::from_secs(1));
        let screen = ctx.screen_rect().size();
        let room = crate::scale::px_ctx(ctx, 780.0).min(screen.y - crate::scale::px_ctx(ctx, 70.0));
        let mut close = false;
        egui::Window::new("stores")
            .id(egui::Id::new("sheet_stores"))
            .collapsible(false)
            .resizable(true)
            .default_size([crate::scale::px_ctx(ctx, 960.0).min(screen.x - 40.0), room])
            .max_height(room)
            .max_width(screen.x - 40.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                egui::TopBottomPanel::bottom("stores_close").show_separator_line(false).frame(egui::Frame::NONE.inner_margin(4.0)).show_inside(ui, |ui| {
                    close = ui.add(crate::widgets::inverted(ui, "close")).clicked();
                });
                egui::CentralPanel::default().frame(egui::Frame::NONE).show_inside(ui, |ui| self.stores_ui(ui, runtime, db, character_id));
            });
        if close {
            self.sheet_stores = false;
        }
    }

    fn stores_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, character_id: &str) {
        let st = self.session.as_ref().map(|s| s.lock().clone()).filter(|st| !st.ended && st.player.is_some());
        let Some((status, synced)) = st.and_then(|st| st.status.map(|s| (s, st.last_sync))) else {
            ui.label("stores are in the GM's game: use \"join a game\" on the main menu first, then come back here");
            return;
        };
        if !status.characters.iter().any(|c| c.id == character_id) {
            ui.label("this character isn't in the game you joined: bring them in on the \"join a game\" page first");
            return;
        }
        if let Some((ok, t)) = &self.sheet_message {
            ui.colored_label(if *ok { OK } else { WARN }, t.as_str());
        }
        if self.sheet_visit.is_some() {
            // the same page as in the game, with this window's visit
            std::mem::swap(&mut self.visit, &mut self.sheet_visit);
            std::mem::swap(&mut self.message, &mut self.sheet_message);
            self.visit_ui(ui, runtime, db, &status, synced, true);
            std::mem::swap(&mut self.visit, &mut self.sheet_visit);
            std::mem::swap(&mut self.message, &mut self.sheet_message);
            return;
        }
        egui::ScrollArea::vertical().id_salt("sheet_stores").auto_shrink([false, false]).show(ui, |ui| {
            if status.shops.is_empty() {
                ui.weak(NO_STORES);
            }
            for shop in &status.shops {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(format!("visit {}", shop.name)).clicked() {
                        self.sheet_visit = Some(Visit::new(&shop.id, character_id));
                        self.sheet_message = None;
                    }
                    ui.weak(&shop.about);
                });
            }
            if let Some(session) = &self.session {
                trades_ui(ui, runtime, session, &status, None, &mut self.sheet_message);
            }
        });
    }

    /// Shopping: pick goods and things to sell, then buy or ask the GM.
    fn visit_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, status: &fallout_net::Status, synced: Option<std::time::Instant>, on_sheet: bool) {
        if fallout_net::changed_after(fallout_net::ITEMS, self.goods_read) {
            self.goods = None;
        }
        let goods = match &self.goods {
            Some(g) => g.clone(),
            None => {
                let g = std::sync::Arc::new(runtime.block_on(db.load_goods()).unwrap_or_default());
                self.goods = Some(g.clone());
                self.goods_read = fallout_net::generation();
                g
            }
        };
        let (Some(visit), Some(session)) = (&mut self.visit, &self.session) else { return };
        let Some(shop) = status.shops.iter().find(|s| s.id == visit.store_id) else {
            self.visit = None;
            self.message = Some((false, "the store has closed".into()));
            return;
        };
        if !status.characters.iter().any(|c| c.id == visit.character_id) {
            visit.character_id = status.characters.first().map(|c| c.id.clone()).unwrap_or_default();
            visit.record = None;
        }
        // what they have, again after each sync
        if visit.record.is_none() || visit.read != synced {
            visit.record = runtime.block_on(db.load_character(&visit.character_id)).ok();
            visit.read = synced;
        }
        let mut back = false;
        let mut switch: Option<String> = None;
        let mut send = false;
        ui.horizontal_wrapped(|ui| {
            back = ui.add(crate::widgets::inverted(ui, if on_sheet { "< stores" } else { "< the game" })).clicked();
            // (on a sheet it's whose sheet it is)
            if !on_sheet {
                ui.label("as");
                let current = status.characters.iter().find(|c| c.id == visit.character_id).map(|c| title(status, &c.id, &c.name)).unwrap_or_default();
                crate::widgets::wrap_combo(ui, 200.0);
                egui::ComboBox::from_id_salt("shop_as").selected_text(current).width(px(ui, 200.0)).show_ui(ui, |ui| {
                    for c in &status.characters {
                        if ui.selectable_label(c.id == visit.character_id, title(status, &c.id, &c.name)).clicked() {
                            switch = Some(c.id.clone());
                        }
                    }
                });
            }
            ui.heading(&shop.name);
            ui.weak(&shop.about);
            if !shop.keeper.is_empty() {
                ui.weak(format!("run by {}", shop.keeper));
            }
        });
        if let Some(record) = &visit.record {
            let mine = owned(record, &goods);
            visit.basket.fit(shop, &mine);
            let totals = visit.basket.totals(shop, &mine);
            let collector = record.perks.iter().any(|(p, _)| *p == fallout_core::trade::CAP_COLLECTOR);
            let total = fallout_core::trade::settle(totals.0 - fallout_core::trade::sell_value(totals.1), 0, collector);
            let free = shop.free && visit.basket.only_buys();
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(format!("you have {} caps", record.caps)).strong());
                ui.weak(format!("the store has {}", shop.caps));
            });
            // always a line, so the goods don't move under the mouse
            ui.horizontal_wrapped(|ui| {
                if visit.basket.is_empty() {
                    ui.weak("nothing picked yet");
                } else {
                    ui.label(sum_text(totals));
                    let what = format!("{} {}{}", record.name, caps_text(total), if free { "" } else { " before haggling" });
                    ui.label(egui::RichText::new(what).strong());
                    if collector {
                        ui.weak("(Cap Collector)");
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if !free {
                    ui.add(egui::TextEdit::singleline(&mut visit.note).id_salt("shop_note").hint_text("a word to the GM").desired_width(px(ui, 280.0)));
                }
                let label = if free { "buy" } else { "ask to trade" };
                let enough = !free || total <= record.caps;
                let waits = status.offers.iter().any(|o| o.character_id == visit.character_id && o.state == "pending");
                send = ui.add_enabled(!visit.basket.is_empty() && enough && !waits, egui::Button::new(label)).clicked();
                if !enough {
                    ui.colored_label(WARN, "not enough caps");
                }
                if waits {
                    ui.colored_label(WARN, "offline changes wait for the GM: no trading until those are settled");
                }
                ui.weak(if shop.free { "buying goes through at once; selling waits for the GM" } else { "the GM plays it out and has the last word on the price" });
            });
            trades_ui(ui, runtime, session, status, Some(&shop.name), &mut self.message);
            ui.separator();
            egui::ScrollArea::vertical().id_salt("shop").auto_shrink([false, false]).show(ui, |ui| {
                basket_ui(ui, shop, &mine, "you", &mut visit.basket);
            });
        }
        if send {
            let (buy, sell) = visit.basket.parts();
            match session.trade(runtime, &visit.store_id, &visit.character_id, buy, sell, &visit.note) {
                Ok(t) => {
                    // one that waits has its own line below
                    self.message = (t.state == "approved").then(|| (true, format!("bought {}", t.summary.trim_start_matches("buy "))));
                    visit.basket = Basket::default();
                    visit.note.clear();
                    visit.record = None;
                }
                Err(e) => self.message = Some((false, e)),
            }
        }
        if let Some(id) = switch {
            visit.character_id = id;
            visit.basket = Basket::default();
            visit.record = None;
        }
        if back {
            self.visit = None;
        }
    }
}

/// The player's trades that wait, and how the last ones went.
fn trades_ui(
    ui: &mut egui::Ui,
    runtime: &Runtime,
    session: &Session,
    status: &fallout_net::Status,
    store: Option<&str>,
    message: &mut Option<(bool, String)>,
) {
    let here = |t: &&fallout_net::TradeStatus| store.is_none_or(|s| s == t.store);
    for t in status.trades.iter().filter(here).filter(|t| t.state == "pending") {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(WARN, "waiting for the GM");
            ui.label(format!("{} at {}: {}", t.character, t.store, t.summary));
            if ui.small_button("take it back").clicked() {
                if let Err(e) = session.cancel_trade(runtime, t.id) {
                    *message = Some((false, e));
                }
            }
        });
    }
    for t in status.trades.iter().filter(here).filter(|t| t.state != "pending").rev().take(3) {
        ui.colored_label(if t.state == "approved" { OK } else { WARN }, fallout_net::trade_line(t));
    }
}

/// The party's vehicles; the GM looks after them.
fn vehicles_ui(ui: &mut egui::Ui, vehicles: &[fallout_net::VehicleView]) {
    if vehicles.is_empty() {
        return;
    }
    ui.add_space(px(ui, 6.0));
    ui.label(header(ui, "VEHICLES"));
    for v in vehicles {
        let d = v.state.driven();
        let state = if v.state.wrecked { ", destroyed".to_string() } else { format!(", HP {}/{}, fuel {}/{}", v.state.health, d.vehicle.health, v.state.fuel, d.vehicle.max_fuel) };
        let title = format!("{} ({}){state}", v.name, v.owner.as_deref().unwrap_or("the party's"));
        egui::CollapsingHeader::new(title).id_salt(("player_vehicle", &v.id)).show(ui, |ui| {
            if !v.state.about.is_empty() {
                ui.label(&v.state.about);
            }
            crate::vehicles_page::block_ui(ui, &d.vehicle, "", None, Some(crate::vehicles_page::Doing { health: v.state.health, injuries: &v.state.injuries, driven: &d }));
            for m in &v.state.mods {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&m.name).strong());
                    ui.weak(m.text());
                });
            }
            ui.weak(format!("it can go {} more miles", v.state.reach(false)));
            ui.label(if v.trunk.is_empty() { "nothing in the trunk".to_string() } else { format!("in the trunk: {}", v.trunk.join(", ")) });
        });
    }
}

/// Where the party stands; the GM changes it.
fn factions_ui(ui: &mut egui::Ui, factions: &[fallout_net::FactionView]) {
    if factions.is_empty() {
        return;
    }
    let rank = |r: i32| fallout_core::settlement::REPUTATION[r.clamp(0, 5) as usize];
    ui.add_space(px(ui, 6.0));
    ui.horizontal_wrapped(|ui| {
        ui.label(header(ui, "REPUTATION"));
        ui.weak("when they know of you, you can ask to roll an attribute + your rank (0 to 5) instead of a skill");
    });
    for f in factions {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(&f.name).strong());
            ui.colored_label(crate::faction_page::rank_color(ui, f.rank), format!("{} {}", f.rank, rank(f.rank)));
            ui.weak(&f.meaning);
        });
        for (name, r, meaning) in &f.own {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(px(ui, 12.0));
                ui.label(name);
                ui.colored_label(crate::faction_page::rank_color(ui, *r), format!("{r} {}", rank(*r)));
                ui.weak(meaning);
            });
        }
        if !f.about.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(px(ui, 12.0));
                ui.label(&f.about);
            });
        }
    }
}

/// A settlement as the GM lets the players see it. There's nothing to click:
/// they say what they'd like to do, and the GM runs it.
fn settlement_ui(ui: &mut egui::Ui, i: usize, p: &fallout_net::SettlementView) {
    ui.add_space(px(ui, 6.0));
    ui.push_id(("settlement", i), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, &p.name.to_uppercase()));
            let led = if p.leader.is_empty() { String::new() } else { format!(", led by {}", p.leader) };
            ui.weak(format!("day {}{led}; you're {} here", p.day, p.reputation));
        });
        if !p.about.is_empty() {
            ui.label(&p.about);
        }
        ui.horizontal_wrapped(|ui| {
            for (name, value, short) in &p.numbers {
                let text = egui::RichText::new(format!("{name} {value}")).strong();
                ui.label(if *short { text.color(WARN) } else { text });
                ui.add_space(px(ui, 8.0));
            }
        });
        ui.label("what you could do there, one a day (tell the GM):");
        for a in &p.actions {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(px(ui, 12.0));
                ui.label(egui::RichText::new(&a.name).strong());
                ui.weak(&a.what);
                if !a.who.is_empty() {
                    ui.colored_label(OK, format!("today: {}", a.who.join(", ")));
                }
                if a.people > 0 {
                    ui.weak(format!("({} settler{} on it)", a.people, if a.people == 1 { "" } else { "s" }));
                }
            });
        }
        for line in &p.building {
            ui.weak(format!("under construction: {line}"));
        }
        if !p.tasks.is_empty() {
            egui::CollapsingHeader::new("odd jobs for friends").id_salt("tasks").show(ui, |ui| {
                for (name, attribute, what) in &p.tasks {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{name} ({attribute})"));
                        ui.weak(what);
                    });
                }
            });
        }
        egui::CollapsingHeader::new("what's there, and who").id_salt("there").show(ui, |ui| {
            let list = |items: &[String]| if items.is_empty() { "nothing".to_string() } else { items.join(", ") };
            ui.label(format!("built: {}", list(&p.built)));
            ui.label(format!("stockpile: {}", list(&p.stockpile)));
            for (name, about) in &p.residents {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(name).strong());
                    ui.weak(about);
                });
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, SocketAddr};

    fn open(rt: &Runtime, name: &str) -> Db {
        let from = std::env::var("FALLOUT_DB").expect("set FALLOUT_DB");
        let path = std::env::temp_dir().join(format!("fallout_join_{name}_{}.db", std::process::id()));
        std::fs::copy(from, &path).unwrap();
        rt.block_on(async {
            fallout_db::migrate(&path).await.unwrap();
            Db::open(&path).await.unwrap()
        })
    }

    /// Draws the page; returns what it asked for and every text with its place.
    fn frame(ctx: &egui::Context, page: &mut JoinPage, rt: &Runtime, db: &Db, events: Vec<egui::Event>) -> (LanAction, Vec<(String, egui::Pos2)>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 2000.0))),
            events,
            ..Default::default()
        };
        let mut action = LanAction::None;
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| action = page.show(ui, rt, db));
        });
        let texts = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect().center())),
                _ => None,
            })
            .collect();
        (action, texts)
    }

    fn click(ctx: &egui::Context, page: &mut JoinPage, rt: &Runtime, db: &Db, label: &str) -> LanAction {
        let (_, texts) = frame(ctx, page, rt, db, vec![]);
        let pos = texts.iter().find(|(t, _)| t == label).unwrap_or_else(|| panic!("no {label:?} in {texts:?}")).1;
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(ctx, page, rt, db, vec![egui::Event::PointerMoved(pos)]);
        frame(ctx, page, rt, db, vec![button(true)]);
        frame(ctx, page, rt, db, vec![button(false)]).0
    }

    /// Which version each side has, and only a host with the same one can be
    /// picked.
    #[test]
    #[ignore]
    fn another_version_cant_be_joined() {
        let rt = Runtime::new().unwrap();
        let db = open(&rt, "versions");
        let mine = fallout_net::app_version();
        let host = |n: u8, version: &str| Found {
            addr: SocketAddr::from(([10, 0, 0, n], 1)),
            announce: fallout_net::Announce {
                app: "fallout_2d20".into(),
                version: version.into(),
                host: format!("gm {n}"),
                port: 1,
                parties: vec![fallout_net::HostedInfo { id: format!("p{n}"), name: format!("party {n}") }],
            },
        };
        let found = vec![host(1, "999.0.0"), host(2, mine), host(3, "1.0.0"), host(4, "../evil")];
        let mut page = JoinPage { searched: true, found, ..Default::default() };
        let ctx = egui::Context::default();
        for n in [1, 3, 4] {
            click(&ctx, &mut page, &rt, &db, &format!("party {n}"));
            assert_eq!(page.pick, None);
        }
        click(&ctx, &mut page, &rt, &db, "party 2");
        assert_eq!(page.pick, Some((1, "p2".to_string())));
        let (_, texts) = frame(&ctx, &mut page, &rt, &db, vec![]);
        let count = |what: &str| texts.iter().filter(|(t, _)| t.replace('\n', " ").contains(what)).count();
        assert_eq!(count(&format!("this app is version {mine}")), 1, "{texts:?}");
        assert_eq!(count(&format!("the host has version 999.0.0, you have version {mine}: update this app to 999.0.0")), 1, "{texts:?}");
        assert_eq!(count(&format!("the host has version 1.0.0, you have version {mine}: the GM has to update")), 1, "{texts:?}");
        assert_eq!(count("both need the same version"), 1);
        // only the newer one is something to get
        assert_eq!((count("open its page"), count(if cfg!(windows) { "upgrade to version 999.0.0" } else { "open its page" })), (1, 1));
        assert_eq!(count("join code"), 2, "{texts:?}");
        // it's gone when the list changes under the pick
        page.found[1] = host(2, "999.0.0");
        let (_, texts) = frame(&ctx, &mut page, &rt, &db, vec![]);
        assert!(!texts.iter().any(|(t, _)| t == "join"), "{texts:?}");
    }

    /// The GM can read what a player changed offline before deciding.
    #[test]
    #[ignore]
    fn offline_changes_can_be_looked_at() {
        let rt = Runtime::new().unwrap();
        let (gm, pc) = (open(&rt, "gm_look"), open(&rt, "pc_look"));
        for c in rt.block_on(pc.list_characters()).unwrap() {
            rt.block_on(pc.delete_character(&c.id)).unwrap();
        }
        let c = rt.block_on(gm.list_characters()).unwrap().into_iter().find(|c| c.accepted && c.party_id != NIL_ID && c.player_id != NIL_ID).unwrap();
        let party = rt.block_on(gm.load_parties()).unwrap().into_iter().find(|p| p.id == c.party_id).unwrap();
        let host = Host::start(&rt, gm.clone(), "gm-pc", 0, 0).unwrap();
        host.set_hosted(&party.id, &party.name, true);
        let (code, port) = {
            let s = host.state.lock().unwrap();
            (s.hosted[0].code.clone(), s.port)
        };
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let mut s = Session::join(&rt, pc.clone(), addr, &party.id, &code).unwrap();
        s.choose(&rt, &c.player_id).unwrap();
        s.leave(&rt);
        let xp = rt.block_on(gm.load_character(&c.id)).unwrap().xp as i64;
        rt.block_on(pc.set_xp(&c.id, xp + 500)).unwrap();
        let mut s = Session::join(&rt, pc.clone(), addr, &party.id, &code).unwrap();
        s.choose(&rt, &c.player_id).unwrap();

        let mut page = HostPage { host: Some(host), ..Default::default() };
        let ctx = egui::Context::default();
        let mut draw = |events: Vec<egui::Event>| {
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 2000.0)));
            let out = ctx.run(egui::RawInput { screen_rect, events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    page.show(ui, &rt, &gm);
                });
            });
            let text = |s: &egui::epaint::ClippedShape| match &s.shape {
                egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect().center())),
                _ => None,
            };
            out.shapes.iter().filter_map(text).collect::<Vec<_>>()
        };
        let mut press = |label: &str| {
            draw(vec![]);
            let texts = draw(vec![]);
            let pos = texts.iter().find(|(t, _)| t == label).unwrap_or_else(|| panic!("no {label:?} in {texts:?}")).1;
            let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            draw(vec![egui::Event::PointerMoved(pos)]);
            draw(vec![button(true)]);
            draw(vec![button(false)]);
            draw(vec![]).into_iter().map(|(t, _)| t.trim().to_string()).collect::<Vec<_>>()
        };
        let line = format!("xp: {xp} -> {}", xp + 500);
        assert!(press("see changes").contains(&line));
        assert!(!press("hide changes").contains(&line));
        assert!(press("see changes").contains(&line));
        let after = press("accept");
        assert!(!after.contains(&line) && !after.iter().any(|t| t == "CHANGES MADE OFFLINE"), "{after:?}");
        assert_eq!(rt.block_on(gm.load_character(&c.id)).unwrap().xp as i64, xp + 500);
    }

    /// Joining as someone new: making a character from the page, and seeing
    /// ones made elsewhere without restarting the app.
    #[test]
    #[ignore]
    fn a_new_character_from_the_join_page() {
        let rt = Runtime::new().unwrap();
        let (gm, pc) = (open(&rt, "gm"), open(&rt, "pc"));
        let sample = rt.block_on(gm.list_characters()).unwrap().into_iter().find(|c| c.accepted).expect("a finished character");
        let origin = sample.origin.clone();
        let mut sample = rt.block_on(gm.load_character(&sample.id)).unwrap();
        let party = rt.block_on(gm.load_parties()).unwrap().into_iter().find(|p| p.id != fallout_db::NIL_ID).expect("a party");
        let host = Host::start(&rt, gm.clone(), "gm-pc", 0, 0).unwrap();
        host.set_hosted(&party.id, &party.name, true);
        let (code, port) = {
            let s = host.state.lock().unwrap();
            (s.hosted[0].code.clone(), s.port)
        };
        let mut session = Session::join(&rt, pc.clone(), SocketAddr::from((Ipv4Addr::LOCALHOST, port)), &party.id, &code).unwrap();
        session.new_player(&rt, "Newcomer").unwrap();
        let me = session.lock().players.iter().find(|p| p.name == "Newcomer").unwrap().id.clone();
        session.choose(&rt, &me).unwrap();
        let (lp, lparty) = {
            let s = session.lock();
            (s.local_player_id.clone(), s.local_party_id.clone())
        };
        let mut page = JoinPage { session: Some(session), ..Default::default() };
        let ctx = egui::Context::default();

        // the GM's bar has the code, and only while the party is hosted
        let bar = |codes: &[(String, String)]| {
            let (mut settings, mut state) = (crate::settings::Settings::default(), crate::topbar::TopbarState::default());
            let input = || egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))), ..Default::default() };
            let ctx = egui::Context::default();
            let _ = ctx.run(input(), |ctx| crate::topbar::show(ctx, &mut settings, &mut state, codes));
            let out = ctx.run(input(), |ctx| crate::topbar::show(ctx, &mut settings, &mut state, codes));
            out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect::<Vec<_>>()
        };
        let hosting = HostPage { host: Some(host), ..Default::default() };
        assert_eq!(hosting.codes(), [(party.name.clone(), code.clone())]);
        assert!(bar(&hosting.codes()).contains(&format!("join code {code}")));
        assert!(HostPage::default().codes().is_empty());
        assert!(!bar(&[]).iter().any(|t| t.contains("join code")));

        // "new character" is for them, in this party, past the setup page
        let LanAction::Create { player, party: p } = click(&ctx, &mut page, &rt, &pc, "new character") else { panic!("no new character") };
        assert_eq!((&player, &p), (&lp, &lparty));
        let mut c = crate::creation::Creation::start(&rt, &pc).unwrap();
        c.for_game(player, p);
        assert!(c.finished().is_none());

        // one that was started can be finished from here
        sample.player_id = lp.clone();
        sample.party_id = lparty.clone();
        sample.id = "11111111-1111-4111-8111-111111111111".into();
        sample.name = "Half Done".into();
        sample.accepted = false;
        rt.block_on(pc.insert_character(&sample)).unwrap();
        // and one made on another page can be brought in, though the list was
        // read before
        sample.id = "22222222-2222-4222-8222-222222222222".into();
        sample.name = "Made Elsewhere".into();
        sample.accepted = true;
        rt.block_on(pc.insert_character(&sample)).unwrap();
        assert!(!page.local.iter().any(|c| c.name == "Made Elsewhere"));
        std::thread::sleep(Duration::from_millis(1100));
        let LanAction::Finish(id) = click(&ctx, &mut page, &rt, &pc, &format!("finish Half Done ({origin})")) else { panic!("nothing to finish") };
        assert_eq!(id, "11111111-1111-4111-8111-111111111111");
        assert!(page.local.iter().any(|c| c.name == "Made Elsewhere"));

        // finished: it's in the GM's game as theirs, and on the page
        let record = rt.block_on(pc.load_character(&sample.id)).unwrap();
        let c = crate::creation::Creation::from_record(&rt, &pc, record).unwrap();
        page.bring(&rt, &c.finished().unwrap());
        assert!(page.message.as_ref().unwrap().0, "{:?}", page.message);
        let theirs = rt.block_on(gm.load_character(&sample.id)).unwrap();
        assert_eq!((theirs.player_id, theirs.party_id), (me, party.id));
        let (_, texts) = frame(&ctx, &mut page, &rt, &pc, vec![]);
        assert!(texts.iter().any(|(t, _)| *t == format!("open Made Elsewhere ({origin})")), "{texts:?}");
        // the stores window on their sheet: nothing, then a store the GM opens
        let draw = |page: &mut JoinPage, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 900.0))), events, ..Default::default() };
            let out = ctx.run(input, |ctx| page.stores_window(ctx, &rt, &pc, &sample.id));
            out.shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect().center())),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let press = |page: &mut JoinPage, label: &str| {
            draw(page, vec![]);
            let texts = draw(page, vec![]);
            let pos = texts.iter().find(|(t, _)| t == label).unwrap_or_else(|| panic!("no {label:?} in {texts:?}")).1;
            let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            draw(page, vec![egui::Event::PointerMoved(pos)]);
            draw(page, vec![button(true)]);
            draw(page, vec![button(false)]);
        };
        let has = |page: &mut JoinPage, text: &str| {
            draw(page, vec![]);
            draw(page, vec![]).iter().any(|(t, _)| t.contains(text))
        };
        assert!(!has(&mut page, "none open"));
        page.open_stores();
        assert!(has(&mut page, "none open"));
        let goods = rt.block_on(gm.load_goods()).unwrap();
        let stimpak = goods.list.iter().find(|g| g.name == "Stimpak").unwrap();
        let party_id = rt.block_on(gm.load_character(&sample.id)).unwrap().party_id;
        let mut store = fallout_db::Store::new(&party_id, "Test Shop", fallout_core::store::StoreKind::Medical, fallout_core::store::StoreSize::Shop);
        store.visible = true;
        store.free = true;
        store.stock = vec![fallout_core::store::Stock::of(stimpak, 5)];
        store.rev = rt.block_on(gm.save_store(&store)).unwrap();
        rt.block_on(gm.set_caps(&sample.id, 5000)).unwrap();
        page.session.as_ref().unwrap().sync_now(&rt);
        press(&mut page, "visit Test Shop");
        assert!(has(&mut page, "you have 5000 caps"));
        let stims = |db: &Db| rt.block_on(db.load_character(&sample.id)).unwrap().consumables.iter().filter(|(c, _)| *c == stimpak.id).map(|(_, n)| *n).sum::<u32>();
        let before = stims(&gm);
        page.sheet_visit.as_mut().unwrap().basket.buy.insert(store.stock[0].key(), 1);
        press(&mut page, "buy");
        assert!(page.sheet_message.as_ref().is_some_and(|m| m.0), "{:?}", page.sheet_message);
        assert_eq!((stims(&gm), stims(&pc)), (before + 1, before + 1));
        // the join page's own visit and message aren't touched
        assert!(page.visit.is_none());
        press(&mut page, "< stores");
        press(&mut page, "close");
        assert!(!page.sheet_stores);

        // an item of their own, for the GM (8.17.0)
        click(&ctx, &mut page, &rt, &pc, "make an item");
        click(&ctx, &mut page, &rt, &pc, "gear");
        click(&ctx, &mut page, &rt, &pc, "Bobby Pin");
        click(&ctx, &mut page, &rt, &pc, "new, from this one");
        click(&ctx, &mut page, &rt, &pc, "send to the GM");
        let sees = |page: &mut JoinPage, what: &str| frame(&ctx, page, &rt, &pc, vec![]).1.iter().any(|(t, _)| t.contains(what));
        assert!(sees(&mut page, "sent Bobby Pin (copy) to the GM") && sees(&mut page, "waits for the GM"));
        let q = rt.block_on(gm.waiting_item_requests()).unwrap().remove(0);
        rt.block_on(gm.save_item(&q.draft)).unwrap();
        rt.block_on(gm.answer_item_request(&q.id, Some(&q.draft), "fine")).unwrap();
        page.session.as_ref().unwrap().sync_now(&rt);
        assert!(sees(&mut page, "approved: you can add it") && sees(&mut page, "\"fine\""));
        click(&ctx, &mut page, &rt, &pc, "put away");
        assert!(!sees(&mut page, "YOU ASKED FOR"));
        click(&ctx, &mut page, &rt, &pc, "< back");

        // a second time isn't silent
        page.bring(&rt, &sample.id);
        assert!(!page.message.as_ref().unwrap().0);
        hosting.host.unwrap().stop();
    }
}
