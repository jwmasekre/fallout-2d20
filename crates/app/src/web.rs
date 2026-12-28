//! The app in a browser (8.0.0): the player's pages, on a database in memory
//! that is filled from the web server and kept the same as the server's.
//!
//! What counts as a change, and what an answer means, is in
//! `fallout_net::player_sync`. This has the requests, what's kept in the
//! browser until the server has it, and the page around it.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use eframe::egui;
use fallout_db::Db;
use fallout_net::gm_sync::{GmSync, Wire};
use fallout_net::player_sync::{leftover, Leftover, PlayerSync, Refused, Reply, Unsent};
use fallout_net::web::{AppState, Me, Problem, RuleEdit};
use tokio::runtime::Runtime;
use wasm_bindgen::prelude::{wasm_bindgen, Closure};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_time::Instant;

use crate::builder::{Builder, Env, Page};
use crate::campaign_page::{CampaignAction, CampaignPage};
use crate::creation::{Creation, Exit};
use crate::manage_page::{ManageAction, ManagePage};
use crate::settings::Settings;
use crate::settings_ui::{self, Wants};
use crate::theme::{Palette, ThemeId};
use crate::shell::Shell;
use crate::topbar::{self, TopbarState};

const CANVAS: &str = "app";
/// Between looks at what was changed here, and at what's new on the server.
const LOOK: Duration = Duration::from_millis(400);
const NEWS: Duration = Duration::from_secs(5);
/// Signing out removes everything that starts with `fallout.`; the look of the
/// app is nobody's secret and stays.
const UNSENT: &str = "fallout.unsent";
const SETTINGS: &str = "fallout_settings";
/// The GM's pages, in the address.
const CAMPAIGN: &str = "campaign";
/// And the items people make themselves (8.17.0), or the GM's (8.19.0).
const ITEMS: &str = "items";
/// The GM's codex (8.20.0).
const CODEX: &str = "codex";
/// The loot tables (8.21.0).
const LOOT: &str = "loot";
/// The vehicle models and mods (8.22.0).
const VEHICLES: &str = "vehicles";
/// The campaign builder (8.23.0), with the campaign's id after it.
const BUILDER: &str = "builder";

/// Every query is answered at once (see `fallout_sqlx_web`), so `block_on`
/// never waits, which a browser wouldn't allow.
fn runtime() -> Runtime {
    tokio::runtime::Builder::new_current_thread().build().expect("a runtime")
}

fn window() -> web_sys::Window {
    web_sys::window().expect("a window")
}

fn words(e: JsValue) -> String {
    e.as_string().or_else(|| e.dyn_ref::<js_sys::Error>().map(|e| String::from(e.message()))).unwrap_or_else(|| format!("{e:?}"))
}

/// The main pointer is a finger.
pub fn touch() -> bool {
    let query = web_sys::window().and_then(|w| w.match_media("(pointer: coarse)").ok().flatten());
    query.is_some_and(|q| q.matches())
}

async fn sleep(time: Duration) {
    let wait = js_sys::Promise::new(&mut |done, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, time.as_millis() as i32);
    });
    let _ = JsFuture::from(wait).await;
}

fn hidden() -> bool {
    window().document().is_some_and(|d| d.hidden())
}

/// Today's date where they are ("2026-12-23").
pub fn today() -> String {
    let d = js_sys::Date::new_0();
    format!("{:04}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date())
}

#[wasm_bindgen]
extern "C" {
    // in `crates/app/web/index.html`
    #[wasm_bindgen(js_name = openBook, catch)]
    fn show_book(address: &str, beside: bool) -> Result<(), JsValue>;
    #[wasm_bindgen(js_name = booksBeside, catch)]
    fn room_for_books() -> Result<bool, JsValue>;
}

pub fn open_book(address: &str, beside: bool) -> Result<Option<String>, String> {
    show_book(address, beside).map(|()| None).map_err(words)
}

/// Whether a book fits beside the app. Not on a phone: there it's always in a
/// new tab (8.25.1).
pub fn books_beside() -> bool {
    room_for_books().unwrap_or(false)
}

fn go(address: &str) {
    let _ = window().location().assign(address);
}

// ------------------------------------------------------------------ requests

fn prepare(method: &str, body: Option<&str>, account: &str) -> Result<web_sys::RequestInit, JsValue> {
    let headers = web_sys::Headers::new()?;
    headers.set("content-type", "application/json")?;
    if !account.is_empty() {
        // someone else may have signed in since, in another tab
        headers.set("x-account", account)?;
    }
    let init = web_sys::RequestInit::new();
    init.set_method(method);
    init.set_headers(&headers);
    if let Some(body) = body {
        init.set_body(&JsValue::from_str(body));
    }
    Ok(init)
}

/// The answer's body. Status 0: the server can't be reached.
async fn ask(method: &str, path: &str, body: Option<&str>, account: &str) -> Result<Vec<u8>, Refused> {
    let away = |e: JsValue| Refused { status: 0, error: words(e) };
    let init = prepare(method, body, account).map_err(away)?;
    init.set_signal(Some(&web_sys::AbortSignal::timeout_with_u32(30_000)));
    let answer: web_sys::Response = JsFuture::from(window().fetch_with_str_and_init(path, &init)).await.map_err(away)?.unchecked_into();
    let bytes = JsFuture::from(answer.array_buffer().map_err(away)?).await.map_err(away)?;
    let bytes = js_sys::Uint8Array::new(&bytes).to_vec();
    if answer.ok() {
        return Ok(bytes);
    }
    let error = serde_json::from_slice::<Problem>(&bytes).map(|p| p.error).unwrap_or_else(|_| format!("the server answered {}", answer.status()));
    // whatever stands in front of the server has no 404 or 409 of its own to
    // say about a character
    let status = if serde_json::from_slice::<Problem>(&bytes).is_ok() { answer.status() } else { 0 };
    Err(Refused { status, error })
}

async fn deliver(u: &Unsent, account: &str) -> Reply {
    let r = u.request();
    let bytes = ask(r.method, &r.path, r.body.as_deref(), account).await?;
    u.read(&String::from_utf8_lossy(&bytes)).map_err(|error| Refused { status: 0, error })
}

fn read<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, Refused> {
    serde_json::from_slice(bytes).map_err(|e| Refused { status: 0, error: format!("the server's answer makes no sense: {e}") })
}

// ------------------------------------------- what the browser keeps meanwhile

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

fn keys(prefix: &str) -> Vec<String> {
    let Some(s) = storage() else { return Vec::new() };
    let all = (0..s.length().unwrap_or(0)).filter_map(|i| s.key(i).ok().flatten());
    all.filter(|k| k.starts_with(prefix)).collect()
}

fn forget(key: &str) {
    if let Some(s) = storage() {
        let _ = s.remove_item(key);
    }
}

fn keep(key: &str, value: &str) -> bool {
    storage().is_some_and(|s| s.set_item(key, value).is_ok())
}

/// Sends what an earlier visit couldn't. What there is to say about it.
async fn send_leftovers(account: &str) -> Vec<String> {
    let mut notes = Vec::new();
    for key in keys(&format!("{UNSENT}.{account}.")) {
        let text = storage().and_then(|s| s.get_item(&key).ok().flatten()).unwrap_or_default();
        let Ok(mut u) = serde_json::from_str::<Unsent>(&text) else {
            forget(&key);
            continue;
        };
        // a change that became a copy has one more go
        for _ in 0..2 {
            match leftover(&u, &deliver(&u, account).await) {
                Leftover::Done(note) => {
                    notes.extend(note);
                    forget(&key);
                    break;
                }
                Leftover::Keep(note) => {
                    notes.extend(note);
                    break;
                }
                Leftover::Instead(copy, note) => {
                    keep(&key, &serde_json::to_string(&copy).unwrap_or_default());
                    notes.push(note);
                    u = copy;
                }
            }
        }
    }
    notes
}

/// The connection to the server, shared by the page and the background.
struct Link {
    sync: PlayerSync,
    db: Db,
    runtime: Runtime,
    /// Two open pages keep their changes apart.
    page: String,
    /// `total_changes()` when `unsent` was found.
    seen: Option<i64>,
    unsent: Vec<Unsent>,
    /// It couldn't be kept in the browser.
    full: bool,
    offline: bool,
    signed_out: bool,
    notes: Vec<String>,
    /// For a GM (8.14.0): what they run.
    gm: Option<Table>,
    /// In the campaign builder, not even in the database yet.
    typing: bool,
    /// Ask for news at once.
    look_now: bool,
    /// What became of a request about an item.
    item_reply: Option<Result<String, String>>,
}

/// How far the things a GM runs are sent.
#[derive(Default)]
struct Table {
    /// `total_changes()` when everything was looked at last.
    seen: Option<i64>,
    waiting: usize,
    refused: Vec<String>,
}

/// Requests with the GM's session.
struct Site(String);

impl Wire for Site {
    async fn ask(&self, method: &'static str, path: String, body: Option<String>) -> Result<Vec<u8>, Refused> {
        ask(method, &path, body.as_deref(), &self.0).await
    }
}

impl Link {
    fn changes(&self) -> Option<i64> {
        self.runtime.block_on(self.db.total_changes()).ok()
    }

    /// Changes that are only in this page: unlike characters, what a GM runs
    /// isn't kept in the browser.
    fn unsaved(&self) -> bool {
        self.gm.as_ref().is_some_and(|g| g.waiting > 0 || g.seen != self.changes())
    }

    fn prefix(&self) -> String {
        format!("{UNSENT}.{}.{}.", self.sync.account.id, self.page)
    }

    fn problem(&mut self, e: impl std::fmt::Display) {
        let text = format!("something went wrong: {e}");
        if !self.notes.contains(&text) {
            self.notes.push(text);
        }
    }

    /// Finds what was changed, and keeps it in the browser until it's sent.
    fn look(&mut self) {
        let changes = self.runtime.block_on(self.db.total_changes()).ok();
        if changes.is_some() && changes == self.seen {
            return;
        }
        self.seen = changes;
        let unsent = match self.runtime.block_on(self.sync.unsent()) {
            Ok(u) => u,
            Err(e) => return self.problem(e),
        };
        if unsent == self.unsent {
            return;
        }
        let prefix = self.prefix();
        self.full = false;
        for u in &unsent {
            self.full |= !keep(&format!("{prefix}{}", u.id), &serde_json::to_string(u).unwrap_or_default());
        }
        for key in keys(&prefix) {
            if !unsent.iter().any(|u| key[prefix.len()..] == u.id) {
                forget(&key);
            }
        }
        self.unsent = unsent;
    }

    fn answered(&mut self, u: &Unsent, reply: Reply) {
        match self.runtime.block_on(self.sync.answered(u, reply)) {
            Ok(note) => self.notes.extend(note),
            Err(e) => self.problem(e),
        }
        self.seen = None;
        self.look();
    }

    fn news(&mut self, state: AppState) {
        match self.runtime.block_on(self.sync.take(state)) {
            Ok(notes) => self.notes.extend(notes),
            Err(e) => self.problem(e),
        }
        self.seen = None;
        self.look();
    }

    fn went(&mut self, trouble: Option<&Refused>) {
        self.offline = trouble.is_some_and(|r| r.status != 401);
        self.signed_out = trouble.is_some_and(|r| r.status == 401);
    }

    fn sendable(&self) -> Vec<Unsent> {
        self.unsent.iter().filter(|u| self.sync.sendable(u)).cloned().collect()
    }

    /// The page may not come back: send what there is without waiting for an
    /// answer. It's kept as well, and sent again if there is a next time.
    fn leaving(&mut self) {
        self.look();
        for u in self.sendable() {
            let r = u.request();
            if let Ok(init) = prepare(r.method, r.body.as_deref(), &self.sync.account.id) {
                let _ = js_sys::Reflect::set(&init, &"keepalive".into(), &true.into());
                let sent = window().fetch_with_str_and_init(&r.path, &init);
                spawn_local(async move {
                    let _ = JsFuture::from(sent).await;
                });
            }
        }
    }
}

type Shared = Rc<RefCell<Link>>;

fn about_table(link: &Shared, ctx: &egui::Context, wish: crate::table_editor::TableWish) {
    use crate::table_editor::TableWish;
    match wish {
        TableWish::Save(e) => about_item(link, ctx, "PUT", "/api/gm/own-tables".into(), serde_json::to_string(&e).ok(), format!("saved {}", e.table.name().trim())),
        TableWish::Delete(t) => {
            let kind = if matches!(t, fallout_db::OwnTable::Loot(_)) { "loot" } else { "encounters" };
            about_item(link, ctx, "DELETE", format!("/api/gm/own-tables/{kind}/{}", t.id()), None, format!("deleted {}", t.name()));
        }
    }
}

/// Another rule for a party. It's here with the next news.
fn about_rule(link: &Shared, ctx: &egui::Context, party: &str, edit: RuleEdit) {
    let (link, ctx, path) = (link.clone(), ctx.clone(), format!("/api/gm/party-rules/{party}"));
    let account = link.borrow().sync.account.id.clone();
    spawn_local(async move {
        let reply = ask("PUT", &path, serde_json::to_string(&edit).ok().as_deref(), &account).await;
        let mut l = link.borrow_mut();
        l.look_now = true;
        if let Err(r) = reply {
            l.notes.push(if r.status == 0 { "can't reach the server: the party's rules are as they were".into() } else { r.error });
        }
        ctx.request_repaint();
    });
}

/// To the server, about an item they made or an npc; `item_reply` has what
/// became of it.
fn about_item(link: &Shared, ctx: &egui::Context, method: &'static str, path: String, body: Option<String>, says: String) {
    let (link, ctx) = (link.clone(), ctx.clone());
    let account = link.borrow().sync.account.id.clone();
    spawn_local(async move {
        let reply = ask(method, &path, body.as_deref(), &account).await;
        let mut l = link.borrow_mut();
        l.look_now = true;
        l.item_reply = Some(match reply {
            Ok(_) => Ok(says),
            Err(r) if r.status == 0 => Err("can't reach the server: try again in a moment".into()),
            Err(r) => Err(r.error),
        });
        ctx.request_repaint();
    });
}

/// Runs as long as the page is open. (Never holds the link while waiting.)
async fn keep_up(link: Shared, mut table: Option<GmSync>, ctx: egui::Context) {
    let mut asked = Instant::now();
    let mut wait = Instant::now();
    loop {
        sleep(LOOK).await;
        if link.borrow().signed_out {
            // nothing more can be sent; changes are still kept
            link.borrow_mut().look();
            continue;
        }
        let (work, account) = {
            let mut l = link.borrow_mut();
            l.look();
            (l.sendable(), l.sync.account.id.clone())
        };
        if Instant::now() < wait {
            continue;
        }
        let mut trouble = None;
        for u in &work {
            let reply = deliver(u, &account).await;
            trouble = reply.as_ref().err().filter(|r| r.for_now()).cloned();
            link.borrow_mut().answered(u, reply);
            if trouble.is_some() {
                break;
            }
        }
        let now = std::mem::take(&mut link.borrow_mut().look_now);
        let news = !hidden() && (now || asked.elapsed() >= NEWS);
        let mut ran = false;
        if let Some(t) = table.as_mut().filter(|_| trouble.is_none() && link.borrow().unsaved()) {
            ran = true;
            trouble = run_table(&link, t, &Site(account.clone()), news).await.err();
        }
        if trouble.is_none() && news {
            asked = Instant::now();
            let rev = link.borrow().sync.rev.clone();
            match ask("GET", &format!("/api/app?rev={rev}"), None, &account).await.and_then(|b| read::<Option<AppState>>(&b)) {
                Ok(Some(state)) => link.borrow_mut().news(state),
                Ok(None) => {}
                Err(r) => trouble = Some(r),
            }
            // (after the characters and parties it's about)
            if let Some(t) = table.as_mut().filter(|_| trouble.is_none()) {
                trouble = run_table(&link, t, &Site(account.clone()), true).await.err();
            }
        } else if trouble.is_none() && work.is_empty() && !ran {
            continue;
        }
        if trouble.is_some() {
            wait = Instant::now() + NEWS;
        }
        link.borrow_mut().went(trouble.as_ref());
        ctx.request_repaint();
    }
}

/// Sends what the GM changed and, with `news`, takes over what's new.
async fn run_table(link: &Shared, table: &mut GmSync, site: &Site, news: bool) -> Result<(), Refused> {
    let seen = link.borrow().changes();
    let mut done = table.send(site).await;
    if news && done.is_ok() {
        done = match table.news(site).await {
            Ok(more) => done.map(|notes| [notes, more].concat()),
            e => e,
        };
    }
    let waiting = table.waiting().await;
    let mut l = link.borrow_mut();
    let after = l.changes();
    let g = l.gm.get_or_insert_default();
    g.refused = table.refused().map(str::to_string).collect();
    match waiting {
        // (counted just now, so whatever was changed meanwhile is in it)
        Ok(n) => (g.waiting, g.seen) = (n, after),
        Err(_) => g.seen = seen,
    }
    for note in done? {
        if !l.notes.contains(&note) {
            l.notes.push(note);
        }
    }
    Ok(())
}

// ------------------------------------------------------------------- starting

/// Shows `text` where the app would have been.
fn say(text: &str) {
    if let Some(place) = window().document().and_then(|d| d.get_element_by_id("message")) {
        place.set_text_content(Some(text));
    }
}

pub fn start() {
    // a crash would otherwise look like a page that froze (eframe calls this
    // one after its own)
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&info.to_string().into());
        say("The app stopped working. Reload the page to go on: what you changed is kept.");
        if let Some(canvas) = window().document().and_then(|d| d.get_element_by_id(CANVAS)) {
            let _ = canvas.set_attribute("hidden", "");
        }
    }));
    spawn_local(async {
        say(&open().await.err().unwrap_or_default());
    });
}

async fn open() -> Result<(), String> {
    let why = |r: Refused| match r.status {
        0 => "can't reach the server: are you online? Reload the page to try again.".to_string(),
        _ => r.error,
    };
    let me: Me = ask("GET", "/api/me", None, "").await.and_then(|b| read(&b)).map_err(why)?;
    let Some(user) = me.user else {
        go("/signin");
        return Err("sign in first".into());
    };
    let notes = send_leftovers(&user.id).await;
    let bytes = ask("GET", if user.gm { "/api/gm/game-data" } else { "/api/game-data" }, None, &user.id).await.map_err(why)?;
    let db = Db::from_bytes(&bytes).map_err(|e| format!("could not open the game data: {e}"))?;
    drop(bytes);
    let state = ask("GET", "/api/app", None, &user.id).await.and_then(|b| read::<Option<AppState>>(&b)).map_err(why)?;
    let sync = PlayerSync::open(db.clone(), state.unwrap_or_default()).await.map_err(|e| format!("could not open your characters: {e}"))?;
    let mut table = user.gm.then(|| GmSync::new(db.clone()));
    let page = fallout_db::new_id();
    let link = Link { typing: false, look_now: false, item_reply: None, gm: user.gm.then(Table::default), sync, db, runtime: runtime(), page, seen: None, unsent: Vec::new(), full: false, offline: false, signed_out: false, notes };
    let link: Shared = Rc::new(RefCell::new(link));
    if let Some(t) = &mut table {
        run_table(&link, t, &Site(user.id.clone()), true).await.map_err(why)?;
    }

    let document = window().document().ok_or("no page")?;
    let on_hide = {
        let link = link.clone();
        Closure::<dyn FnMut()>::new(move || {
            if hidden() {
                if let Ok(mut l) = link.try_borrow_mut() {
                    l.leaving();
                }
            }
        })
    };
    document.add_event_listener_with_callback("visibilitychange", on_hide.as_ref().unchecked_ref()).map_err(words)?;
    // for as long as the page is open
    on_hide.forget();

    let on_close = {
        let link = link.clone();
        Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
            // the browser asks whether to stay
            if link.try_borrow().is_ok_and(|l| l.typing || l.unsaved()) {
                e.prevent_default();
            }
        })
    };
    window().add_event_listener_with_callback("beforeunload", on_close.as_ref().unchecked_ref()).map_err(words)?;
    on_close.forget();

    let canvas = document.get_element_by_id(CANVAS).and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok()).ok_or("the page has no canvas")?;
    let start = move |cc: &eframe::CreationContext<'_>| -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
        spawn_local(keep_up(link.clone(), table, cc.egui_ctx.clone()));
        Ok(Box::new(WebApp::new(link)))
    };
    eframe::WebRunner::new().start(canvas, eframe::WebOptions::default(), Box::new(start)).await.map_err(words)
}

// ---------------------------------------------------------------------- files

thread_local! {
    /// Files they chose: (what for, name, contents).
    static CHOSEN: RefCell<Vec<(&'static str, Result<(String, String), String>)>> = const { RefCell::new(Vec::new()) };
}

/// Asks for a file; `chosen` has it once they picked one.
pub fn ask_file(key: &'static str, kinds: &[&str]) {
    let make = || -> Option<()> {
        let input: web_sys::HtmlInputElement = window().document()?.create_element("input").ok()?.dyn_into().ok()?;
        input.set_type("file");
        input.set_accept(&kinds.iter().map(|k| format!(".{k}")).collect::<Vec<_>>().join(","));
        let from = input.clone();
        let picked = Closure::once_into_js(move || {
            let Some(file) = from.files().and_then(|f| f.get(0)) else { return };
            spawn_local(async move {
                let text = JsFuture::from(file.text()).await;
                let text = text.map_err(words).map(|t| (file.name(), t.as_string().unwrap_or_default()));
                CHOSEN.with_borrow_mut(|c| c.push((key, text)));
            });
        });
        input.set_onchange(Some(picked.unchecked_ref()));
        input.click();
        Some(())
    };
    make();
}

pub fn chosen(key: &str) -> Option<Result<(String, String), String>> {
    CHOSEN.with_borrow_mut(|c| {
        let n = c.iter().position(|(k, _)| *k == key)?;
        Some(c.remove(n).1)
    })
}

/// Saves a file where the browser puts downloads.
pub fn download(name: &str, text: &str) -> Result<(), String> {
    let parts = js_sys::Array::of1(&JsValue::from_str(text));
    let kind = web_sys::BlobPropertyBag::new();
    kind.set_type("application/json");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &kind).map_err(words)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(words)?;
    let link: web_sys::HtmlAnchorElement =
        window().document().ok_or("no page")?.create_element("a").map_err(words)?.dyn_into().map_err(|_| "no link".to_string())?;
    link.set_href(&url);
    link.set_download(name);
    link.click();
    spawn_local(async move {
        // (not before the browser has read it)
        sleep(Duration::from_secs(60)).await;
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    Ok(())
}

// ------------------------------------------------------------------- the page

struct WebApp {
    settings: Settings,
    saved: Settings,
    /// The theme and own colors that the account has (8.25.2).
    themed: (ThemeId, Palette),
    shell: Shell,
    runtime: Runtime,
    db: Db,
    link: Shared,
    topbar: TopbarState,
    palette_name: String,
    manage: ManagePage,
    creation: Option<Creation>,
    /// The GM's pages (8.14.0), also while a character of the party is open.
    campaign: Option<CampaignPage>,
    workshop: Option<crate::workshop_page::WorkshopPage>,
    /// Also while a character made from an npc is open.
    codex: Option<crate::npc_page::NpcPage>,
    loot: Option<Box<crate::loot_page::LootPage>>,
    vehicles: Option<crate::vehicles_page::VehiclesPage>,
    builder: Option<Box<Builder>>,
    /// The party that's in the address, or the campaign being written.
    shown: Option<String>,
    crafting: crate::crafting_page::CraftingPage,
    crafting_open: bool,
    dice: crate::dice_window::DiceWindow,
    rules: crate::rules_page::RulesPage,
    /// `fallout_net::generation()` when the list was read.
    generation: u64,
    lifted: bool,
    /// Off to the site's own pages, once everything is sent.
    leaving: Option<Instant>,
    /// Where to.
    leaving_to: &'static str,
}

/// The theme the account has, from another device or the site's pages.
fn follow(settings: &mut Settings, account: &fallout_net::web::Account) {
    let Some(theme) = ThemeId::ALL.into_iter().find(|t| Some(t.label()) == account.theme.as_deref()) else { return };
    if theme == ThemeId::Custom {
        let Some(palette) = account.palette else { return };
        settings.custom_palette = palette;
        settings.custom_defined = true;
    }
    settings.theme = theme;
}

/// The account's theme is the one chosen here. Without an answer it's still
/// this browser's until the app opens again.
fn tell_theme(link: &Shared, (theme, palette): (ThemeId, Palette)) {
    let account = link.borrow().sync.account.id.clone();
    let palette = (theme == ThemeId::Custom).then_some(palette);
    let body = serde_json::json!({ "theme": theme.label(), "palette": palette }).to_string();
    spawn_local(async move {
        let _ = ask("PUT", "/api/account/theme", Some(&body), &account).await;
    });
}

impl WebApp {
    fn new(link: Shared) -> WebApp {
        let mut settings: Settings =
            storage().and_then(|s| s.get_item(SETTINGS).ok().flatten()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        follow(&mut settings, &link.borrow().sync.account);
        let db = link.borrow().db.clone();
        let manage = ManagePage::for_player(link.borrow().sync.player_id());
        let mut app = WebApp {
            saved: settings.clone(),
            themed: (settings.theme, settings.custom_palette),
            settings,
            shell: Shell::default(),
            runtime: runtime(),
            db,
            manage,
            link,
            topbar: TopbarState::default(),
            palette_name: String::new(),
            creation: None,
            campaign: None,
            workshop: None,
            codex: None,
            loot: None,
            vehicles: None,
            builder: None,
            shown: None,
            crafting: Default::default(),
            crafting_open: false,
            dice: Default::default(),
            rules: Default::default(),
            generation: fallout_net::generation(),
            lifted: false,
            leaving: None,
            leaving_to: "/",
        };
        // the site's pages link to a character, or to a new one
        let wanted = window().location().hash().unwrap_or_default();
        match wanted.trim_start_matches('#') {
            "" => {}
            "new" => app.make_new(),
            ITEMS => app.workshop = Some(Default::default()),
            CODEX => app.open_codex(),
            LOOT => app.open_loot(),
            VEHICLES => app.open_vehicles(),
            id => match (id.strip_prefix(CAMPAIGN), id.strip_prefix(BUILDER)) {
                (Some(party), _) => app.run_campaign(party.trim_start_matches('/')),
                (_, Some(campaign)) => app.open_builder(campaign.trim_start_matches('/')),
                _ => app.open(id),
            },
        }
        app
    }

    /// In the address, so that reloading the page opens the same one.
    fn note_address(&self, hash: &str) {
        if let Ok(h) = window().history() {
            let _ = h.replace_state_with_url(&JsValue::NULL, "", Some(&format!("/app/{hash}")));
        }
    }

    fn make_new(&mut self) {
        match Creation::start(&self.runtime, &self.db) {
            Ok(mut c) => {
                c.set_player(self.link.borrow().sync.player_id());
                self.creation = Some(c);
            }
            Err(e) => self.manage.set_error(e.to_string()),
        }
    }

    fn open(&mut self, id: &str) {
        let opened = self.runtime.block_on(self.db.load_character(id));
        match opened.and_then(|record| Creation::from_record(&self.runtime, &self.db, record)) {
            Ok(c) => {
                self.creation = Some(c);
                self.note_address(&format!("#{id}"));
            }
            Err(e) => self.manage.set_error(e.to_string()),
        }
    }

    /// Only a GM's browser has what these pages need.
    fn run_campaign(&mut self, party: &str) {
        if self.link.borrow().gm.is_some() {
            self.campaign = Some(CampaignPage::on(party));
            self.shown = None;
        }
    }

    /// Only for a GM, too.
    fn open_codex(&mut self) {
        if self.link.borrow().gm.is_some() {
            self.codex = Some(crate::npc_page::NpcPage::on_the_web());
            self.note_address(&format!("#{CODEX}"));
        }
    }

    fn open_loot(&mut self) {
        if self.link.borrow().gm.is_some() {
            self.loot = Some(Default::default());
            self.note_address(&format!("#{LOOT}"));
        }
    }

    fn open_vehicles(&mut self) {
        if self.link.borrow().gm.is_some() {
            self.vehicles = Some(crate::vehicles_page::VehiclesPage::on_the_web());
            self.note_address(&format!("#{VEHICLES}"));
        }
    }

    fn open_builder(&mut self, campaign: &str) {
        if self.link.borrow().gm.is_some() {
            let env = Env { runtime: &self.runtime, db: &self.db, web: true };
            self.builder = Some(Box::new(Builder::start(&env, Some(campaign), Page::Outline)));
            self.shown = None;
        }
    }

    /// Back from a character: to the party or the codex, or else to the list.
    fn back(&mut self) {
        self.creation = None;
        self.crafting_open = false;
        if self.codex.is_some() {
            return self.note_address(&format!("#{CODEX}"));
        }
        match &mut self.campaign {
            Some(c) => {
                c.returned(&self.runtime, &self.db);
                self.shown = None;
            }
            None => self.list(),
        }
    }

    fn list(&mut self) {
        self.campaign = None;
        self.workshop = None;
        self.codex = None;
        self.loot = None;
        self.vehicles = None;
        self.builder = None;
        self.link.borrow_mut().typing = false;
        self.creation = None;
        self.crafting_open = false;
        self.manage = ManagePage::for_player(self.link.borrow().sync.player_id());
        self.note_address("");
    }

    fn page(&mut self, ui: &mut egui::Ui) {
        // the open character is gone: deleted elsewhere, or now a copy
        let generation = fallout_net::generation();
        if generation != self.generation {
            self.generation = generation;
            let open = self.creation.as_ref().and_then(|c| c.sheet_id());
            if open.is_some_and(|id| self.runtime.block_on(self.db.load_character(&id)).is_err()) {
                self.back();
            }
            self.manage.forget();
            if let Some(b) = &mut self.builder {
                b.reload(&Env { runtime: &self.runtime, db: &self.db, web: true });
            }
        }
        if self.crafting_open {
            self.crafting_open = self.crafting.show(ui, &self.runtime, &self.db, "character sheet");
            return;
        }
        if let Some(c) = &mut self.creation {
            match c.show(ui, &self.runtime, &self.db) {
                Exit::Craft => {
                    if let Some(id) = c.sheet_id() {
                        self.crafting.open_for(&self.runtime, &self.db, &id);
                        self.crafting_open = true;
                    }
                }
                Exit::MainMenu => self.back(),
                Exit::Stay | Exit::Stores => {}
            }
            return;
        }
        if let Some(c) = &mut self.campaign {
            if let Some(reply) = self.link.borrow_mut().item_reply.take() {
                c.table_done(reply);
            }
            let action = c.show(ui, &self.runtime, &self.db);
            if let Some(wish) = c.table_wish() {
                about_table(&self.link, ui.ctx(), wish);
            }
            if let Some((party, rule, on)) = c.rule_wish() {
                about_rule(&self.link, ui.ctx(), &party, RuleEdit { rule, on });
            }
            let party = c.party().unwrap_or_default().to_string();
            if self.shown.as_ref() != Some(&party) {
                self.note_address(&format!("#{CAMPAIGN}/{party}"));
                self.shown = Some(party);
            }
            match action {
                CampaignAction::Open(id) => {
                    self.open(&id);
                    if self.creation.is_none() {
                        self.list();
                    }
                }
                CampaignAction::Back => self.list(),
                // (theirs until the GM gives it to a player, in the desktop app)
                CampaignAction::FromNpc(draft, party) => match Creation::from_npc(&self.runtime, &self.db, *draft, None) {
                    Ok(mut c) => {
                        c.set_player(self.link.borrow().sync.player_id());
                        c.set_party(party);
                        self.creation = Some(c);
                    }
                    Err(e) => {
                        if let Some(page) = &mut self.campaign {
                            page.set_error(e.to_string());
                        }
                    }
                },
                CampaignAction::None => {}
            }
            return;
        }
        if self.builder.is_some() {
            self.builder_ui(ui);
            return;
        }
        if self.workshop.is_some() {
            self.items_ui(ui);
            return;
        }
        if self.codex.is_some() {
            self.codex_ui(ui);
            return;
        }
        if let Some(page) = &mut self.loot {
            if let Some(reply) = self.link.borrow_mut().item_reply.take() {
                page.table_done(reply);
            }
            let stay = page.show(ui, &self.runtime, &self.db);
            if let Some(wish) = page.table_wish() {
                about_table(&self.link, ui.ctx(), wish);
            }
            if !stay {
                self.list();
            }
            return;
        }
        if let Some(page) = &mut self.vehicles {
            use crate::vehicles_page::ModelWish;
            if let Some(reply) = self.link.borrow_mut().item_reply.take() {
                page.done(reply);
            }
            let stay = page.show(ui, &self.runtime, &self.db);
            const MODELS: &str = "/api/gm/own-models";
            match page.wish() {
                Some(ModelWish::Save(e)) => about_item(&self.link, ui.ctx(), "PUT", MODELS.into(), serde_json::to_string(&e).ok(), format!("saved {}", e.model.name())),
                Some(ModelWish::Delete(m)) => about_item(&self.link, ui.ctx(), "DELETE", format!("{MODELS}/{}/{}", m.kind(), m.id()), None, format!("deleted {}", m.name())),
                None => {}
            }
            if !stay {
                self.list();
            }
            return;
        }
        let (mut new, mut run, mut codex, mut loot, mut vehicles, mut write) = (false, false, false, false, false, false);
        ui.horizontal_wrapped(|ui| {
            new = ui.button("new character").clicked();
            let (gm, asked) = (self.link.borrow().gm.is_some(), self.link.borrow().sync.asked.len());
            let (says, about) = match (gm, asked) {
                (false, _) => ("your own items".to_string(), "make a weapon, some armor or anything else, for your GM to approve"),
                (true, 0) => ("custom items".to_string(), "weapons, armor and anything else of your own"),
                (true, n) => (format!("custom items ({n} asked for)"), "your own, and what players ask for"),
            };
            if ui.button(says).on_hover_text(about).clicked() {
                self.workshop = Some(Default::default());
                self.note_address(&format!("#{ITEMS}"));
            }
            codex = gm && ui.button("npc codex").on_hover_text("the books' npcs, and your own").clicked();
            loot = gm && ui.button("loot tables").on_hover_text("roll on them, and make your own").clicked();
            vehicles = gm && ui.button("vehicles").on_hover_text("the books' models and mods, and your own").clicked();
            write = gm && ui.button("campaign builder").on_hover_text("write a campaign: its quests, fights, cast and what happened").clicked();
            if gm && ui.button("players and parties").on_hover_text("add and rename them, and choose whose a character is").clicked() {
                (self.leaving, self.leaving_to) = (Some(Instant::now()), "/players");
            }
            run = gm && ui.button("manage campaign").on_hover_text("the party, its NPCs, fights, storefronts, scavenging, settlements and factions").clicked();
        });
        if new {
            self.make_new();
        }
        if codex {
            self.open_codex();
            return;
        }
        if loot {
            self.open_loot();
            return;
        }
        if vehicles {
            self.open_vehicles();
            return;
        }
        if write {
            self.open_builder("");
            return;
        }
        if run {
            self.run_campaign("");
            return;
        }
        match self.manage.show(ui, &self.runtime, &self.db) {
            ManageAction::Open(id) => self.open(&id),
            ManageAction::Again(id) => {
                let record = self.runtime.block_on(self.db.load_character(&id));
                match record.and_then(|record| Creation::again(&self.runtime, &self.db, record)) {
                    Ok(c) => self.creation = Some(c),
                    Err(e) => self.manage.set_error(e.to_string()),
                }
            }
            ManageAction::Back => (self.leaving, self.leaving_to) = (Some(Instant::now()), "/"),
            _ => {}
        }
    }

    fn builder_ui(&mut self, ui: &mut egui::Ui) {
        let Some(b) = &mut self.builder else { return };
        let env = Env { runtime: &self.runtime, db: &self.db, web: true };
        let mut back = false;
        ui.horizontal_wrapped(|ui| {
            back = ui.button("back").clicked();
            ui.separator();
            b.tabs(ui, &env);
        });
        b.message(ui);
        ui.separator();
        b.show(ui, &env);
        if back {
            b.save(&env);
            // (it says why, if it can't be saved)
            back = !b.unsaved();
        }
        self.link.borrow_mut().typing = b.unsaved();
        let open = b.campaign().unwrap_or_default().to_string();
        if back {
            self.list();
        } else if self.shown.as_ref() != Some(&open) {
            self.note_address(&if open.is_empty() { format!("#{BUILDER}") } else { format!("#{BUILDER}/{open}") });
            self.shown = Some(open);
        }
    }

    fn codex_ui(&mut self, ui: &mut egui::Ui) {
        use crate::npc_page::NpcAction;
        let Some(page) = &mut self.codex else { return };
        if let Some(reply) = self.link.borrow_mut().item_reply.take() {
            page.done(reply);
        }
        match page.show(ui, &self.runtime, &self.db) {
            NpcAction::None => {}
            NpcAction::Back => self.list(),
            NpcAction::Save(all) => {
                let says = match all.as_slice() {
                    [one] => format!("saved {}", one.npc.name.trim()),
                    all => format!("saved {} npcs", all.len()),
                };
                about_item(&self.link, ui.ctx(), "PUT", "/api/gm/npcs".into(), serde_json::to_string(&all).ok(), says);
            }
            NpcAction::Delete(kind, id) => {
                let kind = if kind == fallout_db::NpcKind::Creature { "creature" } else { "character" };
                about_item(&self.link, ui.ctx(), "DELETE", format!("/api/gm/npcs/{kind}/{id}"), None, "deleted it".into());
            }
            // (the GM's own until it's given to a player)
            NpcAction::Character(draft) => match Creation::from_npc(&self.runtime, &self.db, *draft, None) {
                Ok(mut c) => {
                    c.set_player(self.link.borrow().sync.player_id());
                    self.creation = Some(c);
                }
                Err(e) => page.set_error(e.to_string()),
            },
        }
    }

    fn items_ui(&mut self, ui: &mut egui::Ui) {
        use crate::workshop_page::{Desk, Wish};
        let Some(page) = &mut self.workshop else { return };
        let (requests, asked, gm) = {
            let mut l = self.link.borrow_mut();
            if let Some(reply) = l.item_reply.take() {
                page.done(reply);
            }
            (l.sync.requests.clone(), l.sync.asked.clone(), l.gm.is_some())
        };
        let parties = self.runtime.block_on(self.db.load_parties()).unwrap_or_default();
        let parties: Vec<(String, String)> = parties.into_iter().filter(|p| p.id != fallout_db::NIL_ID).map(|p| (p.id, p.name)).collect();
        let desk = if gm { Desk::Gm { requests: &asked, web: true } } else { Desk::Player { parties: &parties, requests: &requests } };
        match page.show(ui, &self.runtime, &self.db, desk) {
            Wish::Back => self.list(),
            Wish::Send(party_id, ask) => {
                let says = format!("sent {} to the GM", ask.draft.name.trim());
                let body = serde_json::to_string(&fallout_net::web::NewItem { party_id, ask }).ok();
                about_item(&self.link, ui.ctx(), "POST", "/api/item-requests".into(), body, says);
            }
            Wish::Drop(id) => about_item(&self.link, ui.ctx(), "DELETE", format!("/api/item-requests/{id}"), None, "it's off the list".into()),
            Wish::Save(item, was) => {
                let says = format!("saved {}", item.name.trim());
                let body = serde_json::to_string(&fallout_net::web::ItemEdit { item: *item, was: was.map(|w| *w) }).ok();
                about_item(&self.link, ui.ctx(), "PUT", "/api/gm/items".into(), body, says);
            }
            Wish::Delete(kind, id) => about_item(&self.link, ui.ctx(), "DELETE", format!("/api/gm/items/{}/{id}", kind.table()), None, "deleted it".into()),
            Wish::Answer(id, approved, words) => {
                let q = asked.iter().find(|q| q.id == id);
                let says = q.map(|q| crate::workshop_page::answered(q, approved.as_ref())).unwrap_or_default();
                let body = serde_json::to_string(&fallout_net::web::ItemAnswer { approved, words }).ok();
                about_item(&self.link, ui.ctx(), "POST", format!("/api/gm/item-requests/{id}"), body, says);
            }
            Wish::None => {}
        }
    }

    /// Shown only when there's something to say.
    fn status(&mut self, ctx: &egui::Context) {
        let mut l = self.link.borrow_mut();
        let waiting = l.unsent.len();
        let mut lines: Vec<String> = l.sync.refused().map(str::to_string).collect();
        let table = l.gm.as_ref().map_or(0, |g| g.waiting);
        lines.extend(l.gm.iter().flat_map(|g| g.refused.iter().cloned()));
        if table > 0 && (l.offline || l.signed_out) {
            lines.push("what you changed in the campaign is only in this page: don't close it before it's saved".into());
        }
        if l.full && waiting > 0 {
            lines.push("this browser can't keep unsent changes: don't close the page before they're saved".into());
        }
        if l.offline {
            lines.push(match waiting {
                0 => "can't reach the server".into(),
                _ => "can't reach the server: your changes are kept in this browser, and sent when it's back".into(),
            });
        }
        if lines.is_empty() && l.notes.is_empty() && !l.signed_out {
            return;
        }
        let mut read = false;
        egui::TopBottomPanel::bottom("web_status").show(ctx, |ui| {
            for line in lines.iter().chain(&l.notes) {
                ui.colored_label(egui::Color32::from_rgb(255, 190, 80), line);
            }
            ui.horizontal_wrapped(|ui| {
                if l.signed_out {
                    ui.colored_label(egui::Color32::from_rgb(255, 190, 80), "you're signed out; changes stay in this browser");
                    if ui.button("sign in again").clicked() {
                        go("/signin");
                    }
                }
                read = !l.notes.is_empty() && ui.button("ok").clicked();
            });
        });
        if read {
            l.notes.clear();
        }
    }

    fn leave(&mut self, ctx: &egui::Context) {
        let Some(since) = self.leaving else { return };
        let mut l = self.link.borrow_mut();
        l.look();
        if (l.unsent.is_empty() && !l.unsaved()) || l.signed_out || since.elapsed() > Duration::from_secs(3) {
            self.leaving = None;
            go(self.leaving_to);
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    fn windows(&mut self, ctx: &egui::Context) {
        self.dice.show(ctx, &mut self.topbar.dice_open);
        if self.topbar.about_open {
            crate::about::show(ctx, &mut self.topbar.about_open, |_| {});
        }
        if self.topbar.settings_open {
            let crt = self.shell.crt_status();
            let note = self.shell.font_note.as_deref();
            match settings_ui::show(ctx, &mut self.topbar.settings_open, &mut self.settings, "", &crt, note) {
                Wants::Palette => self.topbar.palette_open = true,
                Wants::About => self.topbar.about_open = true,
                _ => {}
            }
        }
        if self.topbar.palette_open {
            settings_ui::palette_window(ctx, &mut self.topbar.palette_open, &mut self.settings, &mut self.palette_name);
        }
        if self.settings != self.saved && !ctx.input(|i| i.pointer.any_down()) {
            keep(SETTINGS, &serde_json::to_string(&self.settings).unwrap_or_default());
            self.saved = self.settings.clone();
            let now = (self.settings.theme, self.settings.custom_palette);
            if now.0 != self.themed.0 || (now.0 == ThemeId::Custom && now != self.themed) {
                self.themed = now;
                tell_theme(&self.link, now);
            }
        }
    }
}

impl eframe::App for WebApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if crate::platform::phone() && crate::platform::keep_momentum(&mut self.lifted, &mut raw_input.events) {
            ctx.request_repaint();
        }
        crate::shell::aim(raw_input, &self.settings);
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        crate::books::on_the_site(&mut self.settings.books, &self.link.borrow().sync.books);
        self.shell.apply_style(ctx, &self.settings);
        topbar::show(ctx, &mut self.settings, &mut self.topbar, &[]);
        self.status(ctx);
        self.rules.show(ctx, &mut self.settings, &self.runtime, Some(&self.db));
        egui::CentralPanel::default().show(ctx, |ui| self.page(ui));
        self.windows(ctx);
        self.leave(ctx);
        self.shell.draw_crt(ctx, &self.settings);
    }
}
