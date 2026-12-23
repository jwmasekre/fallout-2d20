//! The application shell: screens, database connection, style, CRT pass.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui;

use crate::scale::px;

use crate::creation::{self, Creation};
use crate::crt;
use crate::manage_page::{ManageAction, ManagePage};
use crate::menu::{self, MenuAction};
use crate::settings::Settings;
use crate::settings_ui;
use crate::theme;
use crate::topbar::{self, TopbarState};
use crate::about;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    MainMenu,
    NewCharacter,
    ManageCharacters,
    ManageParties,
    ManagePlayers,
    Npcs,
    Vehicles,
    Loot,
    Hazards,
    Crafting,
    /// The GM's menu.
    GmTools,
    Campaign,
    Host,
    Join,
}

enum DbState {
    Missing(PathBuf),
    NeedsMigration(PathBuf),
    Ready(fallout_db::Db),
    Failed(String),
}

impl DbState {
    fn describe(&self) -> String {
        match self {
            DbState::Missing(p) => format!("database not found: {}", p.display()),
            DbState::NeedsMigration(p) => format!("database needs updating: {}", p.display()),
            DbState::Ready(_) => "database ready".to_string(),
            DbState::Failed(msg) => format!("database problem: {msg}"),
        }
    }
}

fn connect_db(runtime: &tokio::runtime::Runtime, path: PathBuf) -> DbState {
    if !path.exists() {
        return DbState::Missing(path);
    }
    match runtime.block_on(fallout_db::needs_migration(&path)) {
        Ok(true) => DbState::NeedsMigration(path),
        Ok(false) => match runtime.block_on(fallout_db::Db::open(&path)) {
            Ok(db) => DbState::Ready(db),
            Err(e) => DbState::Failed(e.to_string()),
        },
        Err(e) => DbState::Failed(e.to_string()),
    }
}

/// Backs the file up, migrates it and opens it.
fn migrate_db(runtime: &tokio::runtime::Runtime, path: PathBuf) -> DbState {
    if let Err(e) = fallout_db::backup(&path) {
        return DbState::Failed(format!("could not back up {}: {e}", path.display()));
    }
    match runtime.block_on(fallout_db::Db::open_and_migrate(&path)) {
        Ok(db) => DbState::Ready(db),
        Err(e) => DbState::Failed(e.to_string()),
    }
}

/// Whether a chosen file is one of the app's databases.
fn looks_right(runtime: &tokio::runtime::Runtime, path: &std::path::Path) -> Result<(), String> {
    let start = std::fs::read(path).map(|b| b.starts_with(b"SQLite format 3\0")).unwrap_or(false);
    if !start {
        return Err("that file isn't a database: look for fallout_2d20.db".into());
    }
    runtime.block_on(fallout_db::needs_migration(path)).map(|_| ()).map_err(|e| format!("could not use that file: {e}"))
}

/// Puts a chosen database where the app keeps its own. The one it replaces
/// stays beside it, until the next time.
fn put_in_place(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    let beside = |end: &str| {
        let mut name = to.as_os_str().to_os_string();
        name.push(end);
        PathBuf::from(name)
    };
    // copied first, so that running out of room leaves the old one working
    let new = beside(".new");
    std::fs::copy(from, &new)?;
    if to.exists() {
        std::fs::rename(to, beside(".previous"))?;
    }
    // changes of the old one that weren't folded in would spoil the new one
    for end in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(beside(end));
    }
    std::fs::rename(&new, to)?;
    // it's the app's own copy of what they chose
    let _ = std::fs::remove_file(from);
    Ok(())
}

pub struct App {
    settings: Settings,
    last_saved: String,
    screen: Screen,
    /// The open sheet came from manage campaign.
    sheet_from_gm: bool,
    crt_gl: Arc<Mutex<crt::GlState>>,
    runtime: tokio::runtime::Runtime,
    db: DbState,
    topbar: TopbarState,
    palette_name: String,
    applied_palette: Option<theme::Palette>,
    /// The font file and the letter spacing.
    applied_font: Option<(String, f32)>,
    applied_font_size: Option<f32>,
    /// Set once the window has been checked against the monitor.
    window_fitted: bool,
    /// Frames still to draw after a tap (a phone).
    settle: u8,
    /// See `platform::keep_momentum`.
    lifted: bool,
    /// Game data chosen on a phone that already has some: replace it?
    replacing: Option<PathBuf>,
    /// What came of choosing or saving the game data on a phone.
    data_note: Option<String>,
    /// Why their font isn't the one showing.
    font_note: Option<String>,
    npcs: crate::npc_page::NpcPage,
    loot: crate::loot_page::LootPage,
    vehicles: crate::vehicles_page::VehiclesPage,
    hazards: crate::hazards_page::HazardList,
    crafting: crate::crafting_page::CraftingPage,
    /// Crafting was opened from a character sheet, still open behind it.
    crafting_from_sheet: bool,
    dice: crate::dice_window::DiceWindow,
    players_page: crate::owners_page::OwnersPage,
    parties_page: crate::owners_page::OwnersPage,
    campaign: crate::campaign_page::CampaignPage,
    applied_native_titlebar: Option<bool>,
    focus_menu: bool,
    creation: Option<Creation>,
    manage: ManagePage,
    host_page: crate::lan_page::HostPage,
    join_page: crate::lan_page::JoinPage,
    trades: crate::trade_ui::TradeDesk,
    /// What happened when the terminal version was last opened.
    tui_note: Option<String>,
    rules: crate::rules_page::RulesPage,
}

impl App {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> App {
        let settings = Settings::load();
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        let db = connect_db(&runtime, settings.db_file());
        let last_saved = serde_json::to_string(&settings).unwrap_or_default();
        App {
            settings,
            last_saved,
            screen: Screen::MainMenu,
            sheet_from_gm: false,
            crt_gl: Arc::new(Mutex::new(crt::GlState::Uninit)),
            runtime,
            db,
            topbar: TopbarState::default(),
            palette_name: String::new(),
            applied_palette: None,
            applied_font: None,
            applied_font_size: None,
            window_fitted: false,
            settle: 0,
            lifted: false,
            replacing: None,
            data_note: None,
            font_note: None,
            npcs: crate::npc_page::NpcPage::new(),
            loot: Default::default(),
            vehicles: Default::default(),
            hazards: Default::default(),
            crafting: Default::default(),
            crafting_from_sheet: false,
            dice: Default::default(),
            players_page: crate::owners_page::OwnersPage::new(crate::owners_page::OwnerKind::Players),
            parties_page: crate::owners_page::OwnersPage::new(crate::owners_page::OwnerKind::Parties),
            campaign: crate::campaign_page::CampaignPage::new(),
            applied_native_titlebar: None,
            focus_menu: true,
            creation: None,
            manage: ManagePage::new(),
            host_page: Default::default(),
            join_page: Default::default(),
            trades: Default::default(),
            tui_note: None,
            rules: Default::default(),
        }
    }

    fn apply_style(&mut self, ctx: &egui::Context) {
        let palette = self.settings.active_palette();
        if self.applied_palette != Some(palette) {
            ctx.set_visuals(theme::visuals(&palette));
            self.applied_palette = Some(palette);
        }
        let font = (self.settings.font_path.clone(), self.settings.letter_spacing);
        if self.applied_font.as_ref() != Some(&font) {
            self.font_note = apply_font_file(ctx, &font.0, font.1);
            self.applied_font = Some(font);
            // new fonts reset the text styles' sizes
            self.applied_font_size = None;
        }
        if self.applied_native_titlebar != Some(self.settings.native_titlebar) {
            // the window was created with the saved choice; only a change needs a command
            if self.applied_native_titlebar.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(self.settings.native_titlebar));
            }
            self.applied_native_titlebar = Some(self.settings.native_titlebar);
        }
        if self.applied_font_size != Some(self.settings.font_size) {
            apply_text_sizes(ctx, self.settings.font_size);
            self.applied_font_size = Some(self.settings.font_size);
        }
    }

    fn screen_ui(&mut self, ui: &mut egui::Ui) {
        match self.screen {
            Screen::MainMenu | Screen::GmTools => {
                // the hidden key: ` (or ~) opens the terminal version (2.7.0),
                // unless it's being typed into the rules search
                let typing = ui
                    .memory(|m| m.focused())
                    .is_some_and(|id| egui::TextEdit::load_state(ui.ctx(), id).is_some());
                #[cfg(not(target_os = "android"))]
                if !typing && ui.input(|i| i.key_pressed(egui::Key::Backtick)) {
                    self.tui_note = Some(match crate::tui::launch() {
                        Ok(()) => "opened the terminal version".to_string(),
                        Err(e) => format!("could not open the terminal version: {e}"),
                    });
                }
                let mut status = self.db.describe();
                if let Some(note) = &self.tui_note {
                    status.push_str(&format!("  |  {note}"));
                }
                for extra in [self.host_page.summary(), self.join_page.summary()].into_iter().flatten() {
                    status.push_str(&format!("  |  {extra}"));
                }
                if let Some(note) = &self.data_note {
                    status.push_str(&format!("  |  {note}"));
                }
                if crate::platform::phone() {
                    // back, on the front page, leaves the app
                    #[cfg(target_os = "android")]
                    if self.screen == Screen::MainMenu && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        crate::android::background();
                    }
                    if !matches!(self.db, DbState::Ready(_) | DbState::NeedsMigration(_)) {
                        if menu::choose_data(ui, &status) {
                            self.ask_data();
                        }
                        return;
                    }
                }
                let gm = self.screen == Screen::GmTools;
                if gm && !typing && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.screen = Screen::MainMenu;
                    self.focus_menu = true;
                    return;
                }
                match menu::show(ui, &mut self.focus_menu, &status, gm) {
                    MenuAction::None => {}
                    MenuAction::Go(screen) => {
                        if screen == Screen::NewCharacter {
                            self.creation = None;
                        }
                        if screen == Screen::Npcs {
                            self.npcs = crate::npc_page::NpcPage::new();
                        }
                        if screen == Screen::Vehicles {
                            self.vehicles = Default::default();
                        }
                        if screen == Screen::Campaign {
                            self.campaign = crate::campaign_page::CampaignPage::new();
                        }
                        if screen == Screen::ManagePlayers {
                            self.players_page = crate::owners_page::OwnersPage::new(crate::owners_page::OwnerKind::Players);
                        }
                        if screen == Screen::ManageParties {
                            self.parties_page = crate::owners_page::OwnersPage::new(crate::owners_page::OwnerKind::Parties);
                        }
                        if screen == Screen::ManageCharacters {
                            self.manage = ManagePage::new();
                        }
                        self.focus_menu = matches!(screen, Screen::MainMenu | Screen::GmTools);
                        self.screen = screen;
                    }
                    MenuAction::Exit => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                }
            }
            Screen::Npcs => self.npcs_ui(ui),
            Screen::Loot => self.loot_ui(ui),
            Screen::Vehicles => self.vehicles_ui(ui),
            Screen::Hazards => self.hazards_ui(ui),
            Screen::Crafting => self.crafting_ui(ui),
            Screen::Host | Screen::Join => self.lan_ui(ui),
            Screen::Campaign => self.campaign_ui(ui),
            Screen::NewCharacter => self.new_character_ui(ui),
            Screen::ManageCharacters => self.manage_ui(ui),
            Screen::ManageParties => self.owners_ui(ui, crate::owners_page::OwnerKind::Parties),
            Screen::ManagePlayers => self.owners_ui(ui, crate::owners_page::OwnerKind::Players),
        }
    }

    fn lan_ui(&mut self, ui: &mut egui::Ui) {
        use crate::lan_page::LanAction;
        let home = if self.screen == Screen::Host { Screen::GmTools } else { Screen::MainMenu };
        let DbState::Ready(db) = &self.db else {
            ui.heading("host or join a game");
            ui.label("the database is not ready:");
            ui.label(self.db.describe());
            if ui.add(crate::widgets::inverted(ui, "back")).clicked() {
                self.screen = home;
                self.focus_menu = true;
            }
            return;
        };
        let action = if self.screen == Screen::Host {
            self.host_page.show(ui, &self.runtime, db)
        } else {
            self.join_page.show(ui, &self.runtime, db)
        };
        match action {
            LanAction::None => {}
            LanAction::Back => {
                self.screen = home;
                self.focus_menu = true;
            }
            LanAction::Open(id) => {
                let opened = self
                    .runtime
                    .block_on(db.load_character(&id))
                    .and_then(|record| Creation::from_record(&self.runtime, db, record));
                if let Ok(c) = opened {
                    self.creation = Some(c);
                    self.screen = Screen::NewCharacter;
                }
            }
        }
    }

    fn campaign_ui(&mut self, ui: &mut egui::Ui) {
        use crate::campaign_page::CampaignAction;
        let DbState::Ready(db) = &self.db else {
            ui.heading("manage campaign");
            ui.label("the database is not ready:");
            ui.label(self.db.describe());
            if ui.add(crate::widgets::inverted(ui, "back")).clicked() {
                self.screen = Screen::GmTools;
                self.focus_menu = true;
            }
            return;
        };
        match self.campaign.show(ui, &self.runtime, db) {
            CampaignAction::None => {}
            CampaignAction::Back => {
                self.screen = Screen::GmTools;
                self.focus_menu = true;
            }
            CampaignAction::FromNpc(draft, party) => match Creation::from_npc(&self.runtime, db, *draft, Some(party)) {
                Ok(c) => {
                    self.creation = Some(c);
                    self.sheet_from_gm = true;
                    self.screen = Screen::NewCharacter;
                }
                Err(e) => self.campaign.set_error(e.to_string()),
            },
            CampaignAction::Open(id) => {
                let opened = self
                    .runtime
                    .block_on(db.load_character(&id))
                    .and_then(|record| Creation::from_record(&self.runtime, db, record));
                match opened {
                    Ok(c) => {
                        self.creation = Some(c);
                        self.sheet_from_gm = true;
                        self.screen = Screen::NewCharacter;
                    }
                    Err(e) => self.campaign.set_error(e.to_string()),
                }
            }
        }
    }

    fn owners_ui(&mut self, ui: &mut egui::Ui, kind: crate::owners_page::OwnerKind) {
        use crate::owners_page::{OwnerKind, OwnersAction};
        let DbState::Ready(db) = &self.db else {
            ui.heading("players and parties");
            ui.label("the database is not ready:");
            ui.label(self.db.describe());
            if ui.add(crate::widgets::inverted(ui, "back")).clicked() {
                self.screen = Screen::MainMenu;
                self.focus_menu = true;
            }
            return;
        };
        let page = match kind {
            OwnerKind::Players => &mut self.players_page,
            OwnerKind::Parties => &mut self.parties_page,
        };
        match page.show(ui, &self.runtime, db) {
            OwnersAction::None => {}
            OwnersAction::Back => {
                self.screen = Screen::MainMenu;
                self.focus_menu = true;
            }
            OwnersAction::Open(id) => {
                let opened = self
                    .runtime
                    .block_on(db.load_character(&id))
                    .and_then(|record| Creation::from_record(&self.runtime, db, record));
                match opened {
                    Ok(c) => {
                        self.creation = Some(c);
                        self.screen = Screen::NewCharacter;
                    }
                    Err(e) => match kind {
                        OwnerKind::Players => self.players_page.set_error(e.to_string()),
                        OwnerKind::Parties => self.parties_page.set_error(e.to_string()),
                    },
                }
            }
        }
    }

    fn loot_ui(&mut self, ui: &mut egui::Ui) {
        let DbState::Ready(db) = &self.db else {
            ui.heading("loot tables");
            ui.label("the database is not ready:");
            ui.label(self.db.describe());
            if ui.button("gm tools").clicked() {
                self.screen = Screen::GmTools;
                self.focus_menu = true;
            }
            return;
        };
        if !self.loot.show(ui, &self.runtime, db) {
            self.screen = Screen::GmTools;
            self.focus_menu = true;
        }
    }

    fn vehicles_ui(&mut self, ui: &mut egui::Ui) {
        let stay = match &self.db {
            DbState::Ready(db) => self.vehicles.show(ui, &self.runtime, db),
            _ => {
                ui.heading("vehicles");
                ui.label("the database is not ready:");
                ui.label(self.db.describe());
                !ui.button("gm tools").clicked()
            }
        };
        if !stay {
            self.screen = Screen::GmTools;
            self.focus_menu = true;
        }
    }

    fn hazards_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("traps and hazards");
        let room = ui.available_height() - crate::scale::px(ui, 90.0);
        self.hazards.show(ui, room.max(crate::scale::px(ui, 160.0)));
        ui.separator();
        if ui.add(crate::widgets::inverted(ui, "back")).clicked() {
            self.screen = Screen::GmTools;
            self.focus_menu = true;
        }
    }

    fn crafting_ui(&mut self, ui: &mut egui::Ui) {
        let from_sheet = self.crafting_from_sheet && self.creation.is_some();
        let stay = match &self.db {
            DbState::Ready(db) => {
                self.crafting.show(ui, &self.runtime, db, if from_sheet { "character sheet" } else { "gm tools" })
            }
            _ => {
                ui.heading("crafting");
                ui.label("the database is not ready:");
                ui.label(self.db.describe());
                !ui.button("gm tools").clicked()
            }
        };
        if !stay {
            self.crafting_from_sheet = false;
            self.screen = if from_sheet { Screen::NewCharacter } else { Screen::GmTools };
            self.focus_menu = !from_sheet;
        }
    }

    fn npcs_ui(&mut self, ui: &mut egui::Ui) {
        let DbState::Ready(db) = &self.db else {
            ui.heading("npc codex");
            ui.label("the database is not ready:");
            ui.label(self.db.describe());
            if ui.add(crate::widgets::inverted(ui, "back")).clicked() {
                self.screen = Screen::GmTools;
                self.focus_menu = true;
            }
            return;
        };
        match self.npcs.show(ui, &self.runtime, db) {
            crate::npc_page::NpcAction::None => {}
            crate::npc_page::NpcAction::Back => {
                self.screen = Screen::GmTools;
                self.focus_menu = true;
            }
            crate::npc_page::NpcAction::Character(draft) => match Creation::from_npc(&self.runtime, db, *draft, None) {
                Ok(c) => {
                    self.creation = Some(c);
                    self.sheet_from_gm = true;
                    self.screen = Screen::NewCharacter;
                }
                Err(e) => self.npcs.set_error(e.to_string()),
            },
        }
    }

    fn manage_ui(&mut self, ui: &mut egui::Ui) {
        let DbState::Ready(db) = &self.db else {
            ui.heading("manage characters");
            ui.label("the database is not ready:");
            ui.label(self.db.describe());
            if ui.add(crate::widgets::inverted(ui, "back")).clicked() {
                self.screen = Screen::MainMenu;
                self.focus_menu = true;
            }
            return;
        };
        match self.manage.show(ui, &self.runtime, db) {
            ManageAction::None => {}
            ManageAction::Back => {
                self.screen = Screen::MainMenu;
                self.focus_menu = true;
            }
            ManageAction::Npc(id) => {
                self.npcs = crate::npc_page::NpcPage::new();
                self.npcs.from_character(&self.runtime, db, &id);
                self.screen = Screen::Npcs;
            }
            ManageAction::Open(id) => {
                let opened = self.runtime.block_on(db.load_character(&id)).and_then(|record| {
                    Creation::from_record(&self.runtime, db, record)
                });
                match opened {
                    Ok(c) => {
                        self.creation = Some(c);
                        self.screen = Screen::NewCharacter;
                    }
                    Err(e) => self.manage.set_error(e.to_string()),
                }
            }
        }
    }

    fn new_character_ui(&mut self, ui: &mut egui::Ui) {
        let DbState::Ready(db) = &self.db else {
            ui.heading("new character");
            ui.label("the database is not ready:");
            ui.label(self.db.describe());
            if ui.add(crate::widgets::inverted(ui, "back")).clicked() {
                self.screen = Screen::MainMenu;
                self.focus_menu = true;
            }
            return;
        };
        if self.creation.is_none() {
            match Creation::start(&self.runtime, db) {
                Ok(c) => self.creation = Some(c),
                Err(e) => {
                    ui.heading("new character");
                    ui.label(format!("could not load the creation data: {e}"));
                    if ui.add(crate::widgets::inverted(ui, "back")).clicked() {
                        self.screen = Screen::MainMenu;
                        self.focus_menu = true;
                    }
                    return;
                }
            }
        }
        let exit = match self.creation.as_mut() {
            Some(c) => c.show(ui, &self.runtime, db),
            None => creation::Exit::Stay,
        };
        if exit == creation::Exit::Craft {
            if let Some(id) = self.creation.as_ref().and_then(|c| c.sheet_id()) {
                self.crafting.open_for(&self.runtime, db, &id);
                self.crafting_from_sheet = true;
                self.screen = Screen::Crafting;
            }
        }
        if exit == creation::Exit::MainMenu {
            self.leave_character();
        }
    }

    fn leave_character(&mut self) {
        self.creation = None;
        self.screen = if std::mem::take(&mut self.sheet_from_gm) { Screen::GmTools } else { Screen::MainMenu };
        self.focus_menu = true;
    }

    /// A phone's back gesture, where the page itself doesn't know Escape.
    fn phone_back(&mut self, ctx: &egui::Context) {
        let escape = |i: &mut egui::InputState| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
        let over = [
            &mut self.settings.rules_open,
            &mut self.topbar.palette_open,
            &mut self.topbar.about_open,
            &mut self.topbar.settings_open,
            &mut self.topbar.dice_open,
        ];
        // an open list closes by itself
        if ctx.memory(|m| m.any_popup_open()) {
            return;
        }
        if let Some(open) = over.into_iter().find(|o| **o) {
            if ctx.input_mut(escape) {
                *open = false;
            }
            return;
        }
        match self.screen {
            Screen::NewCharacter if ctx.input_mut(escape) => {
                if self.creation.as_mut().map_or(creation::Exit::MainMenu, |c| c.back()) == creation::Exit::MainMenu {
                    self.leave_character();
                }
            }
            Screen::Join if ctx.input_mut(escape) => {
                self.screen = Screen::MainMenu;
            }
            Screen::Crafting if ctx.input_mut(escape) => {
                self.crafting_from_sheet = false;
                self.screen = if self.creation.is_some() { Screen::NewCharacter } else { Screen::MainMenu };
            }
            _ => {}
        }
    }

    fn ask_data(&mut self) {
        self.data_note = None;
        crate::files::ask_file("database", "choose the game data", &crate::files::DATABASE, &self.settings.db_path);
    }

    /// A phone's answer to "choose a font" (7.3.3).
    fn picked_font(&mut self) {
        let Some(answer) = crate::files::picked("font") else { return };
        let kept = answer.and_then(|path| {
            // trying the phone version on a computer: use the file where it is
            if cfg!(not(target_os = "android")) {
                return Ok(path);
            }
            let home = crate::platform::config_dir().ok_or("the app has no folder of its own")?;
            let kept = crate::font::keep(std::path::Path::new(&path), &home);
            let _ = std::fs::remove_file(&path);
            kept
        });
        match kept {
            Ok(path) => {
                self.settings.font_path = path;
                // another file can have the same name
                self.applied_font = None;
            }
            Err(e) => self.font_note = Some(e),
        }
    }

    /// Drops what the pages read from the old database.
    fn forget_data(&mut self, ctx: &egui::Context) {
        self.rules.forget();
        self.loot.forget();
        self.crafting.forget();
        self.trades.forget();
        self.dice.forget(ctx);
    }

    /// The game data on a phone: a database chosen once, kept in the app's
    /// own folder (7.0.0).
    fn data_ui(&mut self, ctx: &egui::Context) {
        if let Some(note) = crate::files::handed_over() {
            self.data_note = Some(note);
        }
        match crate::files::picked("database") {
            Some(Ok(path)) => {
                let path = PathBuf::from(path);
                match looks_right(&self.runtime, &path) {
                    Err(e) => self.data_note = Some(e),
                    Ok(()) if self.settings.db_file().exists() => self.replacing = Some(path),
                    Ok(()) => self.install_data(ctx, &path),
                }
            }
            Some(Err(e)) => self.data_note = Some(e),
            None => {}
        }
        let Some(path) = self.replacing.clone() else { return };
        let mut choice = None;
        egui::Window::new("replace the game data?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(px(ui, 320.0));
                ui.label("The characters on this phone are part of its game data. They'll be gone from the app, replaced by the ones in the file you chose.");
                ui.label("To keep one, export it first and import it afterwards.");
                ui.horizontal(|ui| {
                    if ui.button("replace").clicked() {
                        choice = Some(true);
                    }
                    if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
                        choice = Some(false);
                    }
                });
            });
        if let Some(yes) = choice {
            self.replacing = None;
            if yes {
                self.install_data(ctx, &path);
            }
        }
    }

    fn install_data(&mut self, ctx: &egui::Context, from: &std::path::Path) {
        // trying the phone version on a computer: use the file where it is
        if cfg!(not(target_os = "android")) {
            self.settings.db_path = from.to_string_lossy().into_owned();
            self.forget_data(ctx);
            self.db = connect_db(&self.runtime, self.settings.db_file());
            return;
        }
        let to = self.settings.db_file();
        if let DbState::Ready(db) = &self.db {
            self.runtime.block_on(db.close());
        }
        self.creation = None;
        self.manage = ManagePage::new();
        self.join_page = Default::default();
        self.screen = Screen::MainMenu;
        let done = put_in_place(from, &to);
        self.data_note = done.err().map(|e| format!("could not use that file: {e}"));
        self.forget_data(ctx);
        self.db = connect_db(&self.runtime, to);
    }

    /// Hands them a copy of the whole database, for safekeeping or another
    /// device.
    fn save_data(&mut self) {
        let DbState::Ready(db) = &self.db else { return };
        let path = crate::files::outgoing("fallout_2d20.db");
        match self.runtime.block_on(db.copy_to(&path)) {
            Ok(()) => crate::files::hand_over(&path, "application/octet-stream"),
            Err(e) => self.data_note = Some(format!("could not save a copy: {e}")),
        }
    }

    /// The rules reference (3.1.0). Drawn before the page, so docked it
    /// takes its room from the side.
    fn rules_ui(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.settings.rules_open = !self.settings.rules_open;
        }
        let db = match &self.db {
            DbState::Ready(db) => Some(db.clone()),
            _ => None,
        };
        self.rules.show(ctx, &mut self.settings, &self.runtime, db.as_ref());
    }

    fn windows(&mut self, ctx: &egui::Context) {
        crate::books::notice_ui(ctx);
        self.dice.show(ctx, &mut self.topbar.dice_open);
        if let (DbState::Ready(db), Some(host)) = (&self.db, &self.host_page.host) {
            self.trades.show(ctx, &self.runtime, db, host);
        }
        if self.topbar.about_open {
            about::show(ctx, &mut self.topbar.about_open);
        }
        if self.topbar.settings_open {
            let crt_status = crt::status(&self.crt_gl);
            let db_status = match &self.data_note {
                Some(note) => format!("{}  |  {note}", self.db.describe()),
                None => self.db.describe(),
            };
            let wants = settings_ui::show(
                ctx,
                &mut self.topbar.settings_open,
                &mut self.settings,
                &db_status,
                &crt_status,
                self.font_note.as_deref(),
            );
            match wants {
                settings_ui::Wants::Nothing => {}
                settings_ui::Wants::Connect => {
                    self.forget_data(ctx);
                    self.db = connect_db(&self.runtime, self.settings.db_file());
                }
                settings_ui::Wants::OtherData => self.ask_data(),
                settings_ui::Wants::SaveData => self.save_data(),
                settings_ui::Wants::Palette => self.topbar.palette_open = true,
                settings_ui::Wants::About => self.topbar.about_open = true,
            }
        }
        if self.topbar.palette_open {
            settings_ui::palette_window(
                ctx,
                &mut self.topbar.palette_open,
                &mut self.settings,
                &mut self.palette_name,
            );
        }
        self.migration_prompt(ctx);
    }

    fn migration_prompt(&mut self, ctx: &egui::Context) {
        let path = match &self.db {
            DbState::NeedsMigration(p) => p.clone(),
            _ => return,
        };
        let mut choice: Option<bool> = None;
        egui::Window::new("database needs updating")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(px(ui, 520.0).min(ui.ctx().screen_rect().width() - px(ui, 40.0)));
                ui.label(format!("{} was made by an older version.", path.display()));
                ui.label("Updating adds what this version needs; your characters and custom entries stay. A backup copy is saved next to it first.");
                ui.add_space(px(ui, 8.0));
                ui.horizontal(|ui| {
                    if ui.button("update").clicked() {
                        choice = Some(true);
                    }
                    if ui.add(crate::widgets::inverted(ui, "not now")).clicked() {
                        choice = Some(false);
                    }
                });
            });
        match choice {
            Some(true) => {
                self.db = migrate_db(&self.runtime, path);
                self.forget_data(ctx);
            }
            Some(false) => {
                self.db = DbState::Failed("update skipped; use connect in settings to retry".to_string())
            }
            None => {}
        }
    }

    /// Writes settings when they change, but not mid-drag.
    fn persist(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let json = serde_json::to_string(&self.settings).unwrap_or_default();
        if json != self.last_saved {
            let _ = self.settings.save();
            self.last_saved = json;
        }
    }

    /// On a scaled display the 1366x1024 starting size can be bigger than the
    /// screen (1080p at 150% is 1280x720 points). Shrink it once to fit.
    fn fit_window(&mut self, ctx: &egui::Context) {
        if self.window_fitted || crate::platform::phone() {
            return;
        }
        let (inner, monitor) = ctx.input(|i| {
            let v = i.viewport();
            (v.inner_rect.map(|r| r.size()), v.monitor_size)
        });
        let (Some(inner), Some(monitor)) = (inner, monitor) else {
            return; // not known on the first frame; try again
        };
        self.window_fitted = true;
        if let Some(size) = fit_to_monitor(inner, monitor) {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
    }

    /// Software cursor, then the full-screen CRT pass on top of everything.
    fn draw_crt(&self, ctx: &egui::Context) {
        if !self.settings.crt_enabled {
            return;
        }
        let palette = self.settings.active_palette();

        // the OS cursor is not drawn through the shader, so draw our own
        // (a finger has none)
        ctx.set_cursor_icon(egui::CursorIcon::None);
        if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()).filter(|_| !crate::platform::phone()) {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("software_cursor"),
            ));
            let t = palette.text;
            let b = palette.background;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pos,
                    pos + egui::vec2(0.0, 17.0),
                    pos + egui::vec2(11.0, 12.0),
                ],
                egui::Color32::from_rgb(t[0], t[1], t[2]),
                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(b[0], b[1], b[2])),
            ));
        }

        let uniforms = crt::Uniforms {
            params: self.settings.crt,
            tint: theme::tint_f32(&palette),
            time: ctx.input(|i| i.time) as f32,
            pixels_per_point: ctx.pixels_per_point(),
        };
        let state = Arc::clone(&self.crt_gl);
        let callback = eframe::egui_glow::CallbackFn::new(move |info, painter| {
            let vp = info.viewport_in_pixels();
            crt::paint(
                &state,
                painter.gl(),
                (vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px),
                &uniforms,
            );
        });
        let layer = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Debug,
            egui::Id::new("crt_pass"),
        ));
        layer.add(egui::PaintCallback {
            rect: ctx.screen_rect(),
            callback: Arc::new(callback),
        });
        if self.settings.crt.roll_speed > 0.0 {
            ctx.request_repaint();
        }
    }
}

impl eframe::App for App {
    /// Pointer positions go through the screen distortion before egui sees
    /// them, so clicks land on what is drawn under the cursor.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        #[cfg(target_os = "android")]
        crate::android::feed(_ctx, raw_input);
        if crate::platform::phone() && crate::platform::keep_momentum(&mut self.lifted, &mut raw_input.events) {
            _ctx.request_repaint();
        }
        // the rules window is not drawn through the shader
        if raw_input.viewport_id != egui::ViewportId::ROOT {
            return;
        }
        let k = self.settings.crt.distortion;
        if !self.settings.crt_enabled || k == 0.0 {
            return;
        }
        let Some(screen) = raw_input.screen_rect else {
            return;
        };
        for event in raw_input.events.iter_mut() {
            match event {
                egui::Event::PointerMoved(pos) => *pos = crt::remap_pointer(*pos, screen, k),
                egui::Event::PointerButton { pos, .. } => *pos = crt::remap_pointer(*pos, screen, k),
                egui::Event::Touch { pos, .. } => *pos = crt::remap_pointer(*pos, screen, k),
                _ => {}
            }
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // hosting or playing: the other side's changes arrive in the
        // background, so look again every second
        if self.host_page.host.is_some() || self.join_page.session.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        self.fit_window(ctx);
        self.apply_style(ctx);
        topbar::show(ctx, &mut self.settings, &mut self.topbar);
        if crate::platform::phone() {
            self.data_ui(ctx);
            self.picked_font();
            self.phone_back(ctx);
            // a window finds its size over a few frames; no mouse moves on a
            // phone to draw them
            if ctx.input(|i| i.pointer.any_released() || !i.keys_down.is_empty()) {
                self.settle = 20;
            }
            if self.settle > 0 {
                self.settle -= 1;
                ctx.request_repaint();
            }
        }
        self.rules_ui(ctx);
        egui::CentralPanel::default().show(ctx, |ui| self.screen_ui(ui));
        self.windows(ctx);
        self.persist(ctx);
        self.draw_crt(ctx);
        #[cfg(target_os = "android")]
        crate::android::keyboard(ctx);
    }
}

/// Installs the user's font (if any) ahead of egui's built-in ones. Says why
/// when it can't be used.
fn apply_font_file(ctx: &egui::Context, path: &str, letter_spacing: f32) -> Option<String> {
    let mut note = None;
    let mut fonts = egui::FontDefinitions::default();
    if !path.trim().is_empty() {
        // a relative font path is found like the database (next to the program first)
        let bytes = std::fs::read(crate::settings::resolve(path)).map_err(|e| format!("that font can't be read: {e}"));
        let bytes = bytes.and_then(|b| if crate::font::usable(&b) { Ok(b) } else { Err("that file isn't a font the app can use".into()) });
        note = bytes.as_ref().err().cloned();
        if let Ok(bytes) = bytes {
            fonts
                .font_data
                .insert("user_font".to_owned(), egui::FontData::from_owned(bytes).into());
            for family in [egui::FontFamily::Monospace, egui::FontFamily::Proportional] {
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, "user_font".to_owned());
            }
        }
    }
    if letter_spacing != 0.0 {
        for data in fonts.font_data.values_mut() {
            if let Some(wider) = crate::font::spread(&data.font, letter_spacing / 100.0) {
                std::sync::Arc::make_mut(data).font = wider.into();
            }
        }
    }
    ctx.set_fonts(fonts);
    note
}

/// Everything uses the monospace family for the terminal look.
fn apply_text_sizes(ctx: &egui::Context, size: f32) {
    use egui::{FontFamily, FontId, TextStyle};
    ctx.style_mut(|style| {
        let mono = |s: f32| FontId::new(s, FontFamily::Monospace);
        style.text_styles.insert(TextStyle::Heading, mono(size * 1.6));
        style.text_styles.insert(TextStyle::Body, mono(size));
        style.text_styles.insert(TextStyle::Button, mono(size));
        style.text_styles.insert(TextStyle::Monospace, mono(size));
        style.text_styles.insert(TextStyle::Small, mono(size * 0.8));
        crate::scale::scale_spacing(style, size);
    });
}

/// The window size to shrink to when it is bigger than the monitor (leaving
/// room for the title bar and taskbar), or `None` when it already fits.
fn fit_to_monitor(window: egui::Vec2, monitor: egui::Vec2) -> Option<egui::Vec2> {
    let room = egui::vec2(monitor.x * 0.96, monitor.y * 0.88);
    if window.x <= room.x && window.y <= room.y {
        return None;
    }
    Some(egui::vec2(window.x.min(room.x).max(800.0), window.y.min(room.y).max(600.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_game_data_replaces_the_old_and_its_leftovers() {
        let dir = std::env::temp_dir().join(format!("fallout_data_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (from, to) = (dir.join("picked.db"), dir.join("own.db"));
        for (name, text) in [("picked.db", "new"), ("own.db", "old"), ("own.db-wal", "x"), ("own.db-shm", "x")] {
            std::fs::write(dir.join(name), text).unwrap();
        }
        put_in_place(&from, &to).unwrap();
        let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["own.db", "own.db.previous"]);
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "new");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_window_that_fits_is_left_alone() {
        assert_eq!(fit_to_monitor(egui::vec2(1366.0, 1024.0), egui::vec2(2560.0, 1440.0)), None);
    }

    #[test]
    fn a_window_bigger_than_the_screen_shrinks_to_it() {
        // 1080p at 150% is 1280x720 points
        let size = fit_to_monitor(egui::vec2(1366.0, 1024.0), egui::vec2(1280.0, 720.0)).unwrap();
        assert!(size.x <= 1280.0 && size.y <= 720.0);
        assert!(size.x >= 800.0 && size.y >= 600.0);
    }

    #[test]
    fn it_never_goes_below_the_minimum() {
        let size = fit_to_monitor(egui::vec2(1366.0, 1024.0), egui::vec2(640.0, 480.0)).unwrap();
        assert_eq!(size, egui::vec2(800.0, 600.0));
    }
}
