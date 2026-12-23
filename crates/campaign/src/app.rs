//! The window: which campaign and page are showing, and the connection.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use eframe::egui;
use fallout_app::books;
use fallout_app::scale::px;
use fallout_app::settings::Settings;
use fallout_app::shell::{self, connect_db, migrate_db, DbState, Shell};
use fallout_app::topbar::titlebar;
use fallout_db::PageRefs;
use serde::{Deserialize, Serialize};

use crate::open::{Env, Open};
use crate::parts::{OK, WARN};
use crate::{campaigns_page, cast_page, export_page, levels_page, map_page, outline_page, play_page};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Page {
    #[default]
    Campaigns,
    Outline,
    Levels,
    Map,
    Cast,
    Play,
    Export,
}

impl Page {
    const ALL: [(Page, &'static str); 7] = [
        (Page::Campaigns, "campaigns"),
        (Page::Outline, "outline"),
        (Page::Levels, "levels"),
        (Page::Map, "map"),
        (Page::Cast, "cast and places"),
        (Page::Play, "play"),
        (Page::Export, "export"),
    ];
}

/// The builder's own settings. The rest are the main program's, and only
/// read, so that the two can't undo each other's changes.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    campaign: Option<String>,
    page: Page,
    /// Instead of the main program's choice.
    crt: Option<bool>,
}

impl Config {
    fn path() -> Option<PathBuf> {
        Settings::config_path().map(|p| p.with_file_name("campaign_builder.json"))
    }

    fn load(path: Option<&Path>) -> Config {
        path.and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn save(&self, path: &Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }
}

#[derive(Default)]
struct Pages {
    campaigns: campaigns_page::CampaignsPage,
    outline: outline_page::OutlinePage,
    map: map_page::MapPage,
    cast: cast_page::CastPage,
    play: play_page::PlayPage,
    export: export_page::ExportPage,
}

pub struct BuilderApp {
    settings: Settings,
    settings_time: Option<SystemTime>,
    config: Config,
    last_config: Config,
    /// `None` keeps nothing (the tests).
    config_path: Option<PathBuf>,
    shell: Shell,
    runtime: tokio::runtime::Runtime,
    db: DbState,
    refs: Arc<PageRefs>,
    page: Page,
    pages: Pages,
    open: Option<Open>,
    focused: bool,
    trouble: Option<String>,
}

fn settings_time() -> Option<SystemTime> {
    Settings::config_path().and_then(|p| std::fs::metadata(p).ok()).and_then(|m| m.modified().ok())
}

/// The main program's settings, as they apply here. A book it doesn't have
/// yet may be in the same folder as the others.
fn read_settings(config: &Config) -> Settings {
    let mut s = Settings::load();
    if let Some(crt) = config.crt {
        s.crt_enabled = crt;
    }
    let folder = s.books.links.values().map(|l| l.path.trim()).find(|p| !p.is_empty()).and_then(|p| Path::new(p).parent()).map(Path::to_path_buf);
    if let Some(folder) = folder {
        for (id, path) in books::find_in(&folder) {
            if let Some(b) = books::book(id) {
                let link = s.books.link_mut(b);
                if link.path.trim().is_empty() {
                    link.path = path;
                }
            }
        }
    }
    s
}

impl BuilderApp {
    pub fn new() -> BuilderApp {
        let path = Config::path();
        let config = Config::load(path.as_deref());
        let settings = read_settings(&config);
        BuilderApp::with(settings, config, path)
    }

    fn with(settings: Settings, config: Config, config_path: Option<PathBuf>) -> BuilderApp {
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        let db = connect_db(&runtime, settings.db_file());
        let mut app = BuilderApp {
            settings,
            settings_time: settings_time(),
            last_config: config.clone(),
            page: Page::Campaigns,
            config,
            config_path,
            shell: Shell::default(),
            runtime,
            db,
            refs: Default::default(),
            pages: Default::default(),
            open: None,
            focused: true,
            trouble: None,
        };
        app.connected();
        app
    }

    /// The database is there: carry on where they left off.
    fn connected(&mut self) {
        let DbState::Ready(db) = &self.db else { return };
        let env = Env { runtime: &self.runtime, db };
        match self.runtime.block_on(db.load_page_refs()) {
            Ok(r) => self.refs = Arc::new(r),
            Err(e) => self.trouble = Some(e.to_string()),
        }
        self.pages.campaigns.reload(&env);
        // it may have been deleted since
        self.open = self.config.campaign.as_deref().and_then(|id| Open::new(&env, id).ok());
        self.page = if self.open.is_some() { self.config.page } else { Page::Campaigns };
    }

    /// Back from the main program: its settings and characters may differ.
    fn came_back(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let back = focused && !self.focused;
        self.focused = focused;
        if !back {
            return;
        }
        let time = settings_time();
        if time != self.settings_time {
            self.settings_time = time;
            let before = self.settings.db_file();
            self.settings = read_settings(&self.config);
            if self.settings.db_file() != before {
                self.save();
                self.db = connect_db(&self.runtime, self.settings.db_file());
                self.open = None;
                self.connected();
                return;
            }
        }
        if let DbState::Ready(db) = &self.db {
            let env = Env { runtime: &self.runtime, db };
            self.pages.campaigns.reload(&env);
            if let Some(open) = &mut self.open {
                open.reload_codex(&env);
            }
        }
    }

    fn save(&mut self) {
        if let (DbState::Ready(db), Some(open)) = (&self.db, &mut self.open) {
            open.save(&Env { runtime: &self.runtime, db });
        }
    }

    fn top(&mut self, ctx: &egui::Context) {
        if !self.settings.native_titlebar {
            titlebar(ctx, "FALLOUT 2d20 CAMPAIGN BUILDER");
        }
        let DbState::Ready(db) = &self.db else { return };
        let env = Env { runtime: &self.runtime, db };
        egui::TopBottomPanel::top("pages").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (page, label) in Page::ALL {
                    let there = page == Page::Campaigns || self.open.is_some();
                    if ui.add_enabled(there, egui::Button::new(label).selected(self.page == page)).clicked() && self.page != page {
                        self.page = page;
                        match &mut self.open {
                            Some(o) => o.reload_codex(&env),
                            None => self.pages.campaigns.reload(&env),
                        }
                    }
                }
                ui.separator();
                if ui.checkbox(&mut self.settings.crt_enabled, "crt").changed() {
                    self.config.crt = Some(self.settings.crt_enabled);
                }
                if let Some(open) = &mut self.open {
                    ui.separator();
                    if ui.add_enabled(open.can_undo(), egui::Button::new("undo")).on_hover_text("takes back the last change that was saved").clicked() {
                        open.undo(&env);
                    }
                    if open.failed {
                        ui.colored_label(WARN, "not saved");
                        if ui.button("try again").clicked() {
                            open.save(&env);
                        }
                    } else {
                        ui.weak(if open.is_saved() { "saved" } else { "..." });
                    }
                }
            });
            if let Some(open) = &mut self.open {
                let mut close = false;
                if let Some((ok, text)) = &open.message {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(if *ok { OK } else { WARN }, text.as_str());
                        close = ui.small_button("ok").clicked();
                    });
                }
                if close {
                    open.message = None;
                }
            }
        });
    }

    fn no_database(&mut self, ui: &mut egui::Ui) {
        ui.heading("campaign builder");
        ui.label(self.db.describe());
        ui.label("The builder uses the same database as the main program. Keep both programs in one folder, or choose the database in the main program's settings.");
        ui.add_space(px(ui, 8.0));
        if ui.button("try again").clicked() {
            self.settings = read_settings(&self.config);
            self.db = connect_db(&self.runtime, self.settings.db_file());
            self.connected();
        }
    }

    fn page_ui(&mut self, ui: &mut egui::Ui) {
        let DbState::Ready(db) = &self.db else { return self.no_database(ui) };
        let env = Env { runtime: &self.runtime, db };
        if let Some(t) = &self.trouble {
            ui.colored_label(WARN, t.as_str());
        }
        let Some(open) = self.open.as_mut().filter(|_| self.page != Page::Campaigns) else {
            let now = self.open.as_ref().map(|o| o.o.campaign.id.clone());
            match self.pages.campaigns.show(ui, &env, now.as_deref()) {
                campaigns_page::Wants::Nothing => {}
                campaigns_page::Wants::Open(id) => {
                    if let Some(o) = &mut self.open {
                        o.save(&env);
                        if o.failed {
                            self.pages.campaigns.trouble("the campaign that's open could not be saved: see above".into());
                            return;
                        }
                    }
                    match Open::new(&env, &id) {
                        Ok(o) => {
                            self.open = Some(o);
                            self.page = Page::Outline;
                            let campaigns = std::mem::take(&mut self.pages.campaigns);
                            self.pages = Pages { campaigns, ..Default::default() };
                        }
                        Err(e) => self.pages.campaigns.trouble(e.to_string()),
                    }
                }
                campaigns_page::Wants::Deleted(id) => {
                    if now.as_deref() == Some(id.as_str()) {
                        self.open = None;
                    }
                }
            }
            return;
        };
        let go = match self.page {
            Page::Outline => {
                self.pages.outline.show(ui, open, &env);
                None
            }
            Page::Levels => levels_page::show(ui, open),
            Page::Map => self.pages.map.show(ui, open),
            Page::Cast => self.pages.cast.show(ui, open, &env),
            Page::Play => self.pages.play.show(ui, open),
            Page::Export => {
                self.pages.export.show(ui, open);
                None
            }
            Page::Campaigns => None,
        };
        // a page asks for a node to be opened
        if let Some(id) = go {
            self.pages.outline.reveal(open, &id);
            self.page = Page::Outline;
        }
        open.settle(ui.ctx(), &env);
    }
}

impl eframe::App for BuilderApp {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        shell::aim(raw_input, &self.settings);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.draw(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save();
    }
}

impl BuilderApp {
    fn draw(&mut self, ctx: &egui::Context) {
        self.came_back(ctx);
        self.shell.fit_window(ctx);
        self.shell.apply_style(ctx, &self.settings);
        books::publish(ctx, &self.refs, &self.settings.books);
        self.top(ctx);
        egui::CentralPanel::default().show(ctx, |ui| self.page_ui(ui));
        books::notice_ui(ctx);
        if let DbState::NeedsMigration(path) = &self.db {
            let path = path.clone();
            let note = "Close the main program first, if it's open.";
            match shell::migration_window(ctx, &path, Some(note)) {
                Some(true) => {
                    self.db = migrate_db(&self.runtime, path);
                    self.connected();
                }
                Some(false) => self.db = DbState::Failed("update skipped".into()),
                None => {}
            }
        }
        self.config.page = self.page;
        self.config.campaign = self.open.as_ref().map(|o| o.o.campaign.id.clone()).or(self.config.campaign.take().filter(|_| !matches!(self.db, DbState::Ready(_))));
        if self.config != self.last_config {
            if let Some(path) = &self.config_path {
                self.config.save(path);
            }
            self.last_config = self.config.clone();
        }
        self.shell.draw_crt(ctx, &self.settings);
    }
}

/// The whole program without a window, on a copy of a real database:
///
///     FALLOUT_DB=/path/to/fallout_2d20.db cargo test -p fallout_campaign -- --ignored
#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Pos2, Rect};
    use fallout_core::campaign::{Kind, LogKind, Status};

    struct User {
        ctx: egui::Context,
        app: BuilderApp,
        time: f64,
        /// Every piece of text on the screen, and where.
        text: Vec<(String, Rect)>,
        db: PathBuf,
    }

    fn texts(shape: &egui::Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
        match shape {
            egui::Shape::Text(t) => {
                let r = t.visual_bounding_rect();
                if clip.intersects(r) {
                    out.push((t.galley.text().to_string(), r.intersect(clip)));
                }
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, clip, out)),
            _ => {}
        }
    }

    impl User {
        fn new(name: &str) -> User {
            let from = std::env::var("FALLOUT_DB").expect("set FALLOUT_DB to the path of fallout_2d20.db");
            let db = std::env::temp_dir().join(format!("fallout_builder_test_{name}.db"));
            for side in ["", "-wal", "-shm"] {
                let _ = std::fs::remove_file(format!("{}{side}", db.display()));
            }
            std::fs::copy(from, &db).unwrap();
            let settings = Settings { db_path: db.to_string_lossy().into_owned(), crt_enabled: false, ..Default::default() };
            let app = BuilderApp::with(settings, Config::default(), None);
            let mut u = User { ctx: egui::Context::default(), app, time: 0.0, text: Vec::new(), db };
            u.frames(3);
            u
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 0.05;
            let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1366.0, 2400.0));
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(self.time), events, ..Default::default() };
            let app = &mut self.app;
            let out = self.ctx.run(input, |ctx| app.draw(ctx));
            self.text.clear();
            for s in &out.shapes {
                texts(&s.shape, s.clip_rect, &mut self.text);
            }
        }

        fn frames(&mut self, n: usize) {
            (0..n).for_each(|_| self.frame(vec![]));
        }

        fn sees(&self, text: &str) -> bool {
            self.text.iter().any(|(t, _)| t.contains(text))
        }

        fn press(&mut self, at: Pos2) {
            let b = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            self.frame(vec![Event::PointerMoved(at)]);
            self.frame(vec![b(true)]);
            self.frame(vec![b(false)]);
            self.frames(3);
        }

        /// The nth thing on the screen with exactly this text.
        fn click_nth(&mut self, text: &str, n: usize) {
            let found: Vec<Rect> = self.text.iter().filter(|(t, _)| t.trim() == text).map(|(_, r)| *r).collect();
            let r = found.get(n).unwrap_or_else(|| panic!("no \"{text}\" ({n}) on the screen: {:#?}", self.text.iter().map(|t| &t.0).collect::<Vec<_>>()));
            self.press(r.center());
        }

        fn click(&mut self, text: &str) {
            self.click_nth(text, 0);
        }

        /// In the box under or beside the text.
        fn write(&mut self, label: &str, by: egui::Vec2, words: &str) {
            let at = self.text.iter().find(|(t, _)| t.trim() == label).unwrap_or_else(|| panic!("no {label}")).1;
            self.press(at.left_center() + by);
            self.frame(vec![Event::Text(words.into())]);
            self.frame(vec![Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
            // long enough to be saved
            self.frames(20);
        }

        fn db(&self) -> fallout_db::Db {
            let DbState::Ready(db) = &self.app.db else { panic!("not connected") };
            db.clone()
        }

        fn open(&self) -> &Open {
            self.app.open.as_ref().expect("a campaign is open")
        }

        /// As the database has it.
        fn stored(&self) -> fallout_core::campaign::Outline {
            self.app.runtime.block_on(self.db().campaign_outline(&self.open().o.campaign.id)).unwrap()
        }
    }

    impl Drop for User {
        fn drop(&mut self) {
            if let DbState::Ready(db) = &self.app.db {
                self.app.runtime.block_on(db.close());
            }
            let _ = std::fs::remove_file(&self.db);
            // and the backup made before updating it
            let backup = format!("{}.bak-", self.db.file_name().unwrap().to_string_lossy());
            for f in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
                if f.file_name().to_string_lossy().starts_with(&backup) {
                    let _ = std::fs::remove_file(f.path());
                }
            }
        }
    }

    #[test]
    #[ignore]
    fn a_campaign_from_start_to_play() {
        let mut u = User::new("whole");
        if u.sees("needs updating") {
            assert!(u.sees("Close the main program first"));
            u.click("update");
        }
        assert!(u.sees("none yet"));
        // a party to link it to
        let characters = u.app.runtime.block_on(u.db().list_characters()).unwrap();
        let party = characters.iter().find(|c| c.accepted && c.party_id != fallout_db::NIL_ID).expect("a party with characters");
        let size = characters.iter().filter(|c| c.accepted && c.party_id == party.party_id).count() as i64;

        u.write("name", egui::vec2(260.0, 0.0), "The test");
        u.click("not yet");
        u.click(&party.party);
        u.click("the gathering storm");
        u.click("start");
        assert_eq!((u.open().o.campaign.name.as_str(), u.open().o.campaign.characters), ("The test", size));
        assert_eq!(u.app.page, Page::Outline);

        // every page draws
        for (page, label) in Page::ALL.into_iter().skip(1) {
            u.click(label);
            assert_eq!(u.app.page, page);
        }

        // answer a question, and it's saved
        u.click("outline");
        u.click("A place to stay");
        assert!(u.sees("characters will be roughly level"));
        u.write("goal:", egui::vec2(20.0, 45.0), "find the well");
        let quest = u.stored().nodes.iter().find(|n| n.title == "A place to stay").unwrap().clone();
        assert_eq!(quest.slot("goal"), "find the well");
        assert!(u.open().is_saved());
        u.click("undo");
        u.frames(20);
        assert_eq!(u.stored().node(&quest.id).unwrap().slot("goal"), "");

        // a fight: what fits, measured, and sent
        let scene = u.open().o.subtree(&quest.id).into_iter().find(|i| u.open().o.node(i).unwrap().kind == Kind::Scene).unwrap();
        let mut open = u.app.open.take().unwrap();
        u.app.pages.outline.reveal(&mut open, &scene);
        u.app.open = Some(open);
        u.frames(3);
        // (the first "add"s are the cast's, when there's any)
        let first = u.text.iter().filter(|(t, _)| t == "add").count();
        assert!(first > 5, "{first}");
        u.click("add");
        u.frames(20);
        let foe = u.stored().node(&scene).unwrap().fight.foes[0].clone();
        assert!(foe.in_codex() && foe.xp > 0);
        assert!(u.sees("XP: a simple fight") || u.sees("XP: an average fight"));
        u.click("send the fight to the main program");
        let list = u.app.runtime.block_on(u.db().encounters(&party.party_id)).unwrap();
        let sent = list.iter().find(|e| e.notes.contains("The test")).expect("sent");
        assert_eq!(u.app.runtime.block_on(u.db().combatants(&sent.id)).unwrap()[0].name, foe.name);

        // fill what's missing, from the levels page
        u.click("levels");
        let before = u.open().pace.gaps.len();
        assert!(before > 0);
        u.click("add side quests for it");
        u.frames(20);
        assert!(u.open().pace.gaps.len() < before);
        assert!(u.sees("give it a story") || u.sees("give them a story"));

        // play it
        u.click("play");
        assert!(u.sees("session 1") && u.sees("nothing more until") == false);
        u.click("start");
        let quest = |u: &User| u.open().o.nodes.iter().find(|n| n.title == "A place to stay").unwrap().status;
        assert_eq!(quest(&u), Status::Active);
        u.click("done");
        u.frames(20);
        assert_eq!(quest(&u), Status::Done);
        let o = u.stored();
        assert_eq!(o.log.iter().filter(|l| l.kind == LogKind::Status).count(), 2);
        assert!(o.log.iter().all(|l| l.date == u.open().today));

        u.click("export");
        assert!(u.sees("# The test"));
        // and it's in the list
        u.click("campaigns");
        assert!(u.sees("the gathering storm, from level"));
        u.click("delete");
        u.click("delete for good");
        assert!(u.app.open.is_none() && u.sees("none yet"));
    }

    #[test]
    #[ignore]
    fn links_are_drawn_on_the_map() {
        let mut u = User::new("map");
        if u.sees("needs updating") {
            u.click("update");
        }
        u.write("name", egui::vec2(260.0, 0.0), "The map");
        u.click("tales");
        u.click("start");
        u.click("map");
        // (one of the quests has links inside it)
        let inside = u.open().o.links.clone();
        let at = |u: &User, title: &str| u.text.iter().find(|(t, _)| t.starts_with(title)).unwrap_or_else(|| panic!("{title}")).1;
        // from the right edge of the first to the second
        let ids: Vec<String> = ["The first tale", "The second tale"].iter().map(|t| u.open().o.nodes.iter().find(|n| n.title == *t).unwrap().id.clone()).collect();
        let (a, b) = (at(&u, "The first tale"), at(&u, "The second tale"));
        let zoom = (b.min.y - a.min.y) / 104.0;
        let handle = a.min + egui::vec2(200.0 - 8.0, 36.0 - 6.0) * zoom;
        let button = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        u.frame(vec![Event::PointerMoved(handle)]);
        u.frame(vec![button(handle, true)]);
        for k in 1..=6 {
            u.frame(vec![Event::PointerMoved(handle + (b.center() - handle) * (k as f32 / 6.0))]);
        }
        u.frame(vec![button(b.center(), false)]);
        u.frames(20);
        let links: Vec<_> = u.stored().links.into_iter().filter(|l| inside.iter().all(|i| i.id != l.id)).collect();
        assert_eq!(links.iter().map(|l| (l.from.clone(), l.to.clone())).collect::<Vec<_>>(), [(ids[0].clone(), ids[1].clone())]);
        // dragging a box moves it
        let a = at(&u, "The third tale").center();
        u.frame(vec![Event::PointerMoved(a)]);
        u.frame(vec![button(a, true)]);
        for k in 1..=6 {
            u.frame(vec![Event::PointerMoved(a + egui::vec2(20.0 * k as f32, 0.0))]);
        }
        u.frame(vec![button(a + egui::vec2(120.0, 0.0), false)]);
        u.frames(20);
        assert!(u.stored().nodes.iter().find(|n| n.title == "The third tale").unwrap().place.unwrap().0 > 0.2);
        u.click("remove");
        u.frames(20);
        assert_eq!(u.stored().links.len(), inside.len());
    }
}
