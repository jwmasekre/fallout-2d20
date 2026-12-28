//! The application shell: screens, database connection, style, CRT pass.

use std::path::PathBuf;

use eframe::egui;

use crate::scale::px;

use crate::creation::{self, Creation};
use crate::manage_page::{ManageAction, ManagePage};
use crate::menu::{self, MenuAction};
use crate::settings::{Settings, SettingsFile};
use crate::settings_ui;
use crate::shell::{self, connect_db, migrate_db, DbState, Shell};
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
    /// The GM's own items.
    Workshop,
    Loot,
    Hazards,
    Crafting,
    /// The GM's menu.
    GmTools,
    Campaign,
    Host,
    Join,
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
    settings_file: SettingsFile,
    screen: Screen,
    /// The page the open sheet came from: leaving goes back there.
    sheet_from: Option<Screen>,
    /// The character being made is for the joined game: leaving goes back there.
    from_join: bool,
    /// ...and it still has to be brought in when it's finished.
    bring_in: bool,
    shell: Shell,
    runtime: tokio::runtime::Runtime,
    db: DbState,
    topbar: TopbarState,
    palette_name: String,
    /// Frames still to draw after a tap (a phone).
    settle: u8,
    /// See `platform::keep_momentum`.
    lifted: bool,
    /// Game data chosen on a phone that already has some: replace it?
    replacing: Option<PathBuf>,
    /// What came of choosing or saving the game data on a phone.
    data_note: Option<String>,
    npcs: crate::npc_page::NpcPage,
    loot: crate::loot_page::LootPage,
    vehicles: crate::vehicles_page::VehiclesPage,
    workshop: crate::workshop_page::WorkshopPage,
    /// Items players ask for: those asked here, at the table, and those on the
    /// web (true).
    asked: Vec<(bool, fallout_db::ItemRequest)>,
    asked_read: Option<std::time::Instant>,
    hazards: crate::hazards_page::HazardList,
    crafting: crate::crafting_page::CraftingPage,
    /// Crafting was opened from a character sheet, still open behind it.
    crafting_from_sheet: bool,
    dice: crate::dice_window::DiceWindow,
    players_page: crate::owners_page::OwnersPage,
    parties_page: crate::owners_page::OwnersPage,
    campaign: crate::campaign_page::CampaignPage,
    focus_menu: bool,
    creation: Option<Creation>,
    manage: ManagePage,
    host_page: crate::lan_page::HostPage,
    #[cfg(computer)]
    web: crate::web_page::WebPage,
    join_page: crate::lan_page::JoinPage,
    trades: crate::trade_ui::TradeDesk,
    #[cfg(computer)]
    web_trades: crate::trade_ui::TradeDesk,
    /// What happened when the terminal version was last opened.
    tui_note: Option<String>,
    rules: crate::rules_page::RulesPage,
    updates: crate::updates::Updates,
}

impl App {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> App {
        let (settings_file, settings) = SettingsFile::open(Settings::config_path());
        App::with(settings_file, settings)
    }

    fn with(settings_file: SettingsFile, settings: Settings) -> App {
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        let db = connect_db(&runtime, settings.db_file());
        App {
            settings,
            settings_file,
            screen: Screen::MainMenu,
            sheet_from: None,
            from_join: false,
            bring_in: false,
            shell: Shell::default(),
            runtime,
            db,
            topbar: TopbarState::default(),
            palette_name: String::new(),
            settle: 0,
            lifted: false,
            replacing: None,
            data_note: None,
            npcs: crate::npc_page::NpcPage::new(),
            loot: Default::default(),
            vehicles: Default::default(),
            workshop: Default::default(),
            asked: Vec::new(),
            asked_read: None,
            hazards: Default::default(),
            crafting: Default::default(),
            crafting_from_sheet: false,
            dice: Default::default(),
            players_page: crate::owners_page::OwnersPage::new(crate::owners_page::OwnerKind::Players),
            parties_page: crate::owners_page::OwnersPage::new(crate::owners_page::OwnerKind::Parties),
            campaign: crate::campaign_page::CampaignPage::new(),
            focus_menu: true,
            creation: None,
            manage: ManagePage::new(),
            host_page: Default::default(),
            #[cfg(computer)]
            web: Default::default(),
            join_page: Default::default(),
            trades: Default::default(),
            #[cfg(computer)]
            web_trades: Default::default(),
            tui_note: None,
            rules: Default::default(),
            updates: Default::default(),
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
                #[cfg(computer)]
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
                #[cfg(computer)]
                if let Some(web) = self.web.summary() {
                    status.push_str(&format!("  |  {web}"));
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
                self.updates.notice(ui, &self.runtime);
                self.read_asked();
                match menu::show(ui, &mut self.focus_menu, &status, gm, self.asked.len()) {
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
                        if screen == Screen::Workshop {
                            self.workshop = Default::default();
                        }
                        if screen == Screen::Campaign {
                            self.campaign = crate::campaign_page::CampaignPage::on(&self.settings.campaign_party);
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
            Screen::Workshop => self.workshop_ui(ui),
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
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let action = self.host_page.show(ui, &self.runtime, db);
                    #[cfg(computer)]
                    {
                        self.web.show(ui, &self.runtime, db, &mut self.settings.web);
                        if matches!(action, LanAction::Back) {
                            self.web.forget();
                        }
                    }
                    action
                })
                .inner
        } else {
            self.join_page.upgrade = self.updates.upgrade.clone();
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
            LanAction::Create { player, party } => {
                let made = Creation::start(&self.runtime, db).map(|mut c| {
                    c.for_game(player, party);
                    c
                });
                self.make_for_game(made);
            }
            LanAction::Again(id) => {
                let made = self
                    .runtime
                    .block_on(db.load_character(&id))
                    .and_then(|record| Creation::again(&self.runtime, db, record));
                self.make_for_game(made);
            }
            LanAction::Finish(id) => {
                let opened = self
                    .runtime
                    .block_on(db.load_character(&id))
                    .and_then(|record| Creation::from_record(&self.runtime, db, record));
                self.make_for_game(opened);
            }
        }
    }

    fn make_for_game(&mut self, creation: Result<Creation, fallout_db::DbError>) {
        match creation {
            Ok(mut c) => {
                c.lock();
                self.creation = Some(c);
                self.from_join = true;
                self.bring_in = true;
                self.screen = Screen::NewCharacter;
            }
            Err(e) => self.join_page.set_error(e.to_string()),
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
        let action = self.campaign.show(ui, &self.runtime, db);
        if let Some(party) = self.campaign.party().filter(|p| *p != self.settings.campaign_party) {
            self.settings.campaign_party = party.to_string();
        }
        match action {
            CampaignAction::None => {}
            CampaignAction::Back => {
                self.screen = Screen::GmTools;
                self.focus_menu = true;
            }
            CampaignAction::FromNpc(draft, party) => match Creation::from_npc(&self.runtime, db, *draft, Some(party)) {
                Ok(c) => {
                    self.creation = Some(c);
                    self.sheet_from = Some(self.screen);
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
                        self.sheet_from = Some(self.screen);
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
                        self.sheet_from = Some(self.screen);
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

    /// What players ask for, looked at every few seconds.
    fn read_asked(&mut self) {
        let DbState::Ready(db) = &self.db else { return };
        if crate::platform::player_only() || self.asked_read.is_some_and(|t| t.elapsed().as_secs() < 3) {
            return;
        }
        self.asked_read = Some(std::time::Instant::now());
        self.asked = self.runtime.block_on(db.waiting_item_requests()).unwrap_or_default().into_iter().map(|q| (false, q)).collect();
        #[cfg(computer)]
        if let Some(web) = self.web.sync() {
            self.asked.extend(web.state().requests.into_iter().map(|q| (true, q)));
        }
    }

    fn answer_item(&mut self, id: &str, item: Option<&fallout_db::ItemDraft>, words: &str) -> Result<String, String> {
        let DbState::Ready(db) = &self.db else { return Err("the database is not ready".into()) };
        let Some((on_web, q)) = self.asked.iter().find(|(_, q)| q.id == id).cloned() else { return Err("the player took it back".into()) };
        #[cfg(not(computer))]
        let _ = on_web;
        #[cfg(computer)]
        if on_web {
            let web = self.web.sync().ok_or("the web server isn't connected")?;
            web.answer_item(&self.runtime, id, item, words)?;
            return Ok(crate::workshop_page::answered(&q, item));
        }
        self.runtime.block_on(db.answer_item_request(id, item, words)).map_err(|e| e.to_string())?;
        Ok(crate::workshop_page::answered(&q, item))
    }

    fn workshop_ui(&mut self, ui: &mut egui::Ui) {
        use crate::workshop_page::{Desk, Wish};
        self.read_asked();
        let requests: Vec<_> = self.asked.iter().map(|(_, q)| q.clone()).collect();
        let stay = match &self.db {
            DbState::Ready(db) => match self.workshop.show(ui, &self.runtime, db, Desk::Gm { requests: &requests, web: false }) {
                Wish::Back => false,
                Wish::Answer(id, item, words) => {
                    let done = self.answer_item(&id, item.as_ref(), &words);
                    if done.is_ok() {
                        self.asked.retain(|(_, q)| q.id != id);
                    }
                    self.workshop.done(done.map_err(|e| if item.is_some() { format!("{e} (the item itself is saved)") } else { e }));
                    true
                }
                _ => true,
            },
            _ => {
                ui.heading("custom items");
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
            crate::npc_page::NpcAction::None | crate::npc_page::NpcAction::Save(_) | crate::npc_page::NpcAction::Delete(..) => {}
            crate::npc_page::NpcAction::Back => {
                self.screen = Screen::GmTools;
                self.focus_menu = true;
            }
            crate::npc_page::NpcAction::Character(draft) => match Creation::from_npc(&self.runtime, db, *draft, None) {
                Ok(c) => {
                    self.creation = Some(c);
                    self.sheet_from = Some(self.screen);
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
        let action = self.manage.show(ui, &self.runtime, db);
        match action {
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
            ManageAction::Open(ref id) | ManageAction::Again(ref id) => {
                let opened = self.runtime.block_on(db.load_character(id)).and_then(|record| match action {
                    ManageAction::Again(_) => Creation::again(&self.runtime, db, record),
                    _ => Creation::from_record(&self.runtime, db, record),
                });
                match opened {
                    Ok(c) => {
                        self.creation = Some(c);
                        self.sheet_from = Some(self.screen);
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
            Some(c) => {
                c.stores = !matches!(self.sheet_from, Some(Screen::Campaign | Screen::Npcs));
                c.home = match self.sheet_from {
                    _ if self.from_join => "back to the game",
                    Some(Screen::Campaign) => "manage campaign",
                    Some(Screen::Npcs) => "npc codex",
                    Some(Screen::ManageParties) => "manage parties",
                    Some(Screen::ManagePlayers) => "manage players",
                    Some(Screen::ManageCharacters) => "manage characters",
                    _ => "main menu",
                };
                c.show(ui, &self.runtime, db)
            }
            None => creation::Exit::Stay,
        };
        if self.bring_in {
            if let Some(id) = self.creation.as_ref().and_then(|c| c.finished()) {
                self.bring_in = false;
                self.join_page.bring(&self.runtime, &id);
            }
        }
        if exit == creation::Exit::Stores {
            self.join_page.open_stores();
        }
        if let Some(id) = self.creation.as_ref().and_then(|c| c.sheet_id()) {
            self.join_page.stores_window(ui.ctx(), &self.runtime, db, &id);
        }
        if exit == creation::Exit::Craft {
            self.join_page.sheet_stores = false;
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
        self.join_page.sheet_stores = false;
        self.bring_in = false;
        let from_join = std::mem::take(&mut self.from_join);
        let from = self.sheet_from.take();
        self.screen = if from_join { Screen::Join } else { from.unwrap_or(Screen::MainMenu) };
        // the page is as they left it, but the character may not be
        match (self.screen, &self.db) {
            (Screen::Campaign, DbState::Ready(db)) => self.campaign.returned(&self.runtime, db),
            (Screen::ManageParties, _) => self.parties_page.refresh(),
            (Screen::ManagePlayers, _) => self.players_page.refresh(),
            (Screen::ManageCharacters, _) => self.manage.forget(),
            _ => {}
        }
        self.focus_menu = self.screen == Screen::MainMenu;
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
            &mut self.join_page.sheet_stores,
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
            if cfg!(computer) {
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
                self.shell.read_font_again();
            }
            Err(e) => self.shell.font_note = Some(e),
        }
    }

    /// Drops what the pages read from the old database.
    fn forget_data(&mut self, ctx: &egui::Context) {
        self.rules.forget();
        self.loot.forget();
        self.crafting.forget();
        self.trades.forget();
        #[cfg(computer)]
        self.web_trades.forget();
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
        if cfg!(computer) {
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
        self.sheet_from = None;
        self.from_join = false;
        self.bring_in = false;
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
            self.trades.show(ctx, &self.runtime, db, crate::trade_ui::Counter::Lan(host));
        }
        // one at a time: those at the table first
        #[cfg(computer)]
        if self.host_page.host.as_ref().is_none_or(|h| h.pending_trades().is_empty()) {
            if let (DbState::Ready(db), Some(web)) = (&self.db, self.web.sync()) {
                self.web_trades.show(ctx, &self.runtime, db, crate::trade_ui::Counter::Web(web));
            }
        }
        if self.topbar.about_open {
            let (updates, runtime, on) = (&mut self.updates, &self.runtime, &mut self.settings.check_updates);
            about::show(ctx, &mut self.topbar.about_open, |ui| updates.about(ui, runtime, on));
        }
        if self.topbar.settings_open {
            let crt_status = self.shell.crt_status();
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
                self.shell.font_note.as_deref(),
            );
            match wants {
                settings_ui::Wants::Nothing => {}
                settings_ui::Wants::Connect => {
                    self.forget_data(ctx);
                    self.data_note = None;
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
        match shell::migration_window(ctx, &path, None) {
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
        let _ = self.settings_file.save(&mut self.settings);
    }

    /// Takes in what was changed in the campaign builder's settings. Another
    /// database waits for them: a page may be in the middle of something.
    fn settings_elsewhere(&mut self, ctx: &egui::Context) {
        if !self.shell.came_back(ctx) {
            return;
        }
        let before = self.settings.db_file();
        self.settings_file.refresh(&mut self.settings);
        if self.settings.db_file() != before {
            self.data_note = Some("the campaign builder uses another database now: connect to use it here too".into());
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
        shell::aim(raw_input, &self.settings);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // hosting or playing: the other side's changes arrive in the
        // background, so look again every second
        if self.host_page.host.is_some() || self.join_page.session.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        #[cfg(computer)]
        {
            let db = match &self.db {
                DbState::Ready(db) => Some((db, self.settings.db_file())),
                _ => None,
            };
            self.web.keep(ctx, &self.runtime, db, &mut self.settings.web);
        }
        self.updates.keep(ctx, &self.runtime, self.settings.check_updates);
        // (nobody loses a game or a half-made character to a restart)
        let resting = matches!(self.screen, Screen::MainMenu | Screen::GmTools | Screen::Join);
        let playing = self.host_page.host.is_some() || self.join_page.session.is_some() || self.creation.is_some();
        self.updates.upgrade.keep(ctx, !resting || playing);
        self.settings_elsewhere(ctx);
        self.shell.fit_window(ctx);
        self.shell.apply_style(ctx, &self.settings);
        topbar::show(ctx, &mut self.settings, &mut self.topbar, &self.host_page.codes());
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
        self.shell.draw_crt(ctx, &self.settings);
        #[cfg(target_os = "android")]
        crate::android::keyboard(ctx);
    }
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

    /// The program without a window.
    struct User {
        app: App,
        ctx: egui::Context,
        text: Vec<(String, egui::Pos2)>,
        tall: f32,
    }

    impl User {
        fn frame(&mut self, events: Vec<egui::Event>) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1500.0, self.tall))),
                events,
                ..Default::default()
            };
            let app = &mut self.app;
            let out = self.ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.screen_ui(ui));
            });
            self.text = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect().center())),
                    _ => None,
                })
                .collect();
        }

        fn sees(&mut self, text: &str) -> bool {
            self.frame(vec![]);
            self.frame(vec![]);
            self.text.iter().any(|(t, _)| t.contains(text))
        }

        /// Clicks the last text that starts like this.
        fn click(&mut self, label: &str) {
            self.frame(vec![]);
            self.frame(vec![]);
            let at = self.text.iter().rev().find(|(t, _)| t == label).or(self.text.iter().rev().find(|(t, _)| t.starts_with(label)));
            let pos = at.unwrap_or_else(|| panic!("no {label:?} in {:?}", self.text)).1;
            let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            self.frame(vec![egui::Event::PointerMoved(pos)]);
            self.frame(vec![button(true)]);
            self.frame(vec![button(false)]);
            self.frame(vec![]);
        }

        fn db(&self) -> fallout_db::Db {
            match &self.app.db {
                DbState::Ready(db) => db.clone(),
                other => panic!("{}", other.describe()),
            }
        }
    }

    /// Vehicle models and mods, the same way (8.22.0).
    #[test]
    #[ignore]
    fn vehicles_of_their_own() {
        use crate::vehicles_page::ModelWish;
        use fallout_core::vehicle::Vehicle;
        use fallout_db::OwnModel;
        let path = std::env::temp_dir().join(format!("fallout_vehicles_{}.db", std::process::id()));
        std::fs::copy(std::env::var("FALLOUT_DB").expect("set FALLOUT_DB"), &path).unwrap();
        tokio::runtime::Runtime::new().unwrap().block_on(fallout_db::migrate(&path)).unwrap();
        let (file, mut settings) = SettingsFile::open(None);
        settings.db_path = path.to_string_lossy().into_owned();
        let mut u = User { app: App::with(file, settings), ctx: egui::Context::default(), text: Vec::new(), tall: 6000.0 };
        let db = u.db();
        let own = |u: &User| u.app.runtime.block_on(db.own_models()).unwrap();
        let model = u.app.runtime.block_on(db.vehicles()).unwrap().remove(0).vehicle;
        u.app.screen = Screen::Vehicles;
        u.app.vehicles.web = true;
        u.click(&model.name);
        u.click("copy and edit");
        u.click("save and close");
        let Some(ModelWish::Save(first)) = u.app.vehicles.wish() else { panic!("nothing to save") };
        assert!(first.was.is_none() && own(&u).is_empty() && u.sees("sending..."));
        u.app.vehicles.done(Err("no answer".into()));
        assert!(u.sees("no answer") && u.sees("save and close"));
        // saved without closing: from then on it's a change to that one
        u.click("save");
        assert!(matches!(u.app.vehicles.wish(), Some(ModelWish::Save(e)) if e == first));
        u.app.vehicles.done(Ok("saved it".into()));
        u.app.runtime.block_on(db.save_model_over(&first.model, None)).unwrap();
        fallout_net::mark_changed(fallout_net::MODELS);
        assert!(u.sees("saved it") && u.sees("save and close"));
        u.click("save and close");
        assert!(matches!(u.app.vehicles.wish(), Some(ModelWish::Save(e)) if e.was.as_ref() == Some(&first.model)));
        u.app.vehicles.done(Ok("saved it".into()));
        assert!(!u.sees("save and close") && u.sees("edit"));
        u.click("delete");
        u.click("yes, delete");
        assert!(matches!(u.app.vehicles.wish(), Some(ModelWish::Delete(m)) if m == first.model));
        u.app.vehicles.done(Err("no answer".into()));

        // at the desktop, where the web changed it meanwhile
        u.app.vehicles.web = false;
        let OwnModel::Vehicle { id, vehicle } = own(&u).remove(0) else { panic!() };
        let vehicle = Vehicle { name: "Rustbucket".into(), ..vehicle };
        u.app.runtime.block_on(db.put_model(&OwnModel::Vehicle { id: id.clone(), vehicle: vehicle.clone() })).unwrap();
        fallout_net::mark_changed(fallout_net::MODELS);
        u.click("Rustbucket");
        u.click("edit");
        let there = OwnModel::Vehicle { id, vehicle: Vehicle { health: 77, ..vehicle.clone() } };
        u.app.runtime.block_on(db.put_model(&there)).unwrap();
        u.click(&vehicle.name);
        u.frame(vec![egui::Event::Text("!".into())]);
        u.click("save and close");
        let OwnModel::Vehicle { vehicle: now, .. } = own(&u).remove(0) else { panic!() };
        assert!(now.name.contains('!') && now.health == 77, "{now:?}");
        u.click("delete");
        u.click("yes, delete");
        assert!(own(&u).is_empty() && u.sees("deleted"));

        // and a mod
        u.click("vehicle mods");
        u.click("copy and edit");
        u.click("save");
        assert!(matches!(own(&u).as_slice(), [OwnModel::Mod { .. }]) && u.sees("saved"));
        u.click("delete");
        assert!(own(&u).is_empty());
        drop(u);
        let _ = std::fs::remove_file(path);
    }

    /// Loot tables: in a browser the server saves; on the desktop what the web
    /// changed on an open one stays.
    #[test]
    #[ignore]
    fn loot_tables_of_their_own() {
        use crate::table_editor::TableWish;
        use fallout_db::OwnTable;
        let path = std::env::temp_dir().join(format!("fallout_loot_{}.db", std::process::id()));
        std::fs::copy(std::env::var("FALLOUT_DB").expect("set FALLOUT_DB"), &path).unwrap();
        tokio::runtime::Runtime::new().unwrap().block_on(fallout_db::migrate(&path)).unwrap();
        let (file, mut settings) = SettingsFile::open(None);
        settings.db_path = path.to_string_lossy().into_owned();
        let mut u = User { app: App::with(file, settings), ctx: egui::Context::default(), text: Vec::new(), tall: 6000.0 };
        let db = u.db();
        let own = |u: &User| u.app.runtime.block_on(db.gm_tables()).unwrap().every_own();
        u.app.screen = Screen::Loot;
        u.app.loot.web = true;
        u.click("copy and edit");
        u.click("save");
        let Some(TableWish::Save(first)) = u.app.loot.table_wish() else { panic!("nothing to save") };
        assert!(first.was.is_none() && own(&u).is_empty() && u.sees("sending..."));
        u.app.loot.table_done(Err("no answer".into()));
        assert!(u.sees("no answer") && u.sees("a new table"));
        u.click("save");
        assert!(matches!(u.app.loot.table_wish(), Some(TableWish::Save(e)) if e == first));
        u.app.loot.table_done(Ok("saved it".into()));
        u.app.runtime.block_on(db.save_table_over(&first.table, None)).unwrap();
        fallout_net::mark_changed(fallout_net::TABLES);
        assert!(u.sees("saved it") && u.sees("YOUR OWN") && u.sees("edit"));

        // at the desktop
        u.app.loot.web = false;
        u.click("edit");
        let OwnTable::Loot(t) = own(&u).remove(0) else { panic!() };
        u.app.runtime.block_on(db.save_loot_table(&fallout_core::loot::LootTable { note: "from the web".into(), ..t.clone() })).unwrap();
        u.click(&t.name);
        u.frame(vec![egui::Event::Text("!".into())]);
        u.click("save");
        let OwnTable::Loot(now) = own(&u).remove(0) else { panic!() };
        assert!(now.name.contains('!') && now.note == "from the web" && now.rows == t.rows, "{now:?}");
        u.click("edit");
        u.click("delete");
        u.click("yes, delete it");
        assert!(own(&u).is_empty() && u.sees("deleted") && !u.sees("YOUR OWN"));
        drop(u);
        let _ = std::fs::remove_file(path);
    }

    /// Reading a magazine and a book, on the sheet.
    #[test]
    #[ignore]
    fn reading_publications() {
        let path = std::env::temp_dir().join(format!("fallout_reading_{}.db", std::process::id()));
        std::fs::copy(std::env::var("FALLOUT_DB").expect("set FALLOUT_DB"), &path).unwrap();
        tokio::runtime::Runtime::new().unwrap().block_on(fallout_db::migrate(&path)).unwrap();
        let (file, mut settings) = SettingsFile::open(None);
        settings.db_path = path.to_string_lossy().into_owned();
        // (so everything on the sheet is in the window)
        let mut u = User { app: App::with(file, settings), ctx: egui::Context::default(), text: Vec::new(), tall: 9000.0 };
        let db = u.db();
        let sample = u.app.runtime.block_on(db.list_characters()).unwrap().into_iter().find(|c| c.accepted).unwrap();
        let mut r = u.app.runtime.block_on(db.load_character(&sample.id)).unwrap();
        (r.id, r.name, r.player_id, r.consumables) = ("55555555-5555-4555-8555-555555555555".into(), "Book Worm".into(), fallout_db::NIL_ID.into(), vec![(231, 1)]);
        r.reading = Vec::new();
        r.perks.retain(|(id, _)| ![188, 226].contains(id));
        r.xp = fallout_core::derived::xp_for_level(r.level + 1);
        u.app.runtime.block_on(db.insert_character(&r)).unwrap();
        let read = |u: &User| u.app.runtime.block_on(db.load_character(&r.id)).unwrap().reading;

        u.app.creation = Some(crate::creation::Creation::from_record(&u.app.runtime, &db, r.clone()).unwrap());
        u.app.screen = Screen::NewCharacter;
        assert!(u.sees("Boxing Times") && u.sees("publications read: 0"));
        u.click("use");
        assert_eq!(read(&u), [(226, r.level)]);
        assert!(u.sees("its perk can be learned at the next level up"));
        u.click("publications read: 1");
        assert!(u.sees("something they've read already"));
        u.click("remove");
        assert!(read(&u).is_empty() && u.sees("nothing read yet"));
        u.click("add");
        assert_eq!(read(&u).len(), 1);
        u.click("close");
        assert!(!u.sees("something they've read already"));

        // the level up has a box for what they can take of it: a magazine, but
        // not a book for a higher level
        let level_up = |u: &mut User, perk: i64| {
            let mut r = r.clone();
            r.reading = vec![(perk, r.level)];
            u.app.runtime.block_on(db.replace_character(&r)).unwrap();
            u.app.creation = Some(crate::creation::Creation::from_record(&u.app.runtime, &db, r).unwrap());
            u.click("level up");
            let skill = u.text.iter().find(|(t, _)| t.contains("(max ")).unwrap().0.clone();
            u.click(&skill);
            u.click("next >");
        };
        let offered = |u: &User| u.text.iter().filter(|(t, _)| t == "[eligible]").count();
        assert!(r.level < 6);
        level_up(&mut u, 226);
        assert!(u.sees("only publications") && offered(&u) > 1);
        u.click("only publications");
        assert_eq!(offered(&u), 1);
        level_up(&mut u, 188);
        assert!(u.sees("only flagged") && !u.sees("only publications") && offered(&u) > 1);
        let _ = std::fs::remove_file(path);
    }

    /// A weapon of the GM's own, from one of the book's.
    #[test]
    #[ignore]
    fn making_a_weapon() {
        use fallout_db::{ItemKind, What};
        let path = std::env::temp_dir().join(format!("fallout_workshop_{}.db", std::process::id()));
        std::fs::copy(std::env::var("FALLOUT_DB").expect("set FALLOUT_DB"), &path).unwrap();
        tokio::runtime::Runtime::new().unwrap().block_on(fallout_db::migrate(&path)).unwrap();
        let (file, mut settings) = SettingsFile::open(None);
        settings.db_path = path.to_string_lossy().into_owned();
        let mut u = User { app: App::with(file, settings), ctx: egui::Context::default(), text: Vec::new(), tall: 6000.0 };
        let db = u.db();
        let own = |u: &User| -> Vec<_> { u.app.runtime.block_on(db.item_lines(ItemKind::Weapon)).unwrap().into_iter().filter(|l| l.id < 0).collect() };
        u.app.screen = Screen::GmTools;
        u.click("custom items");
        // every kind opens, and a new one of each can be looked at
        for kind in ItemKind::ALL {
            u.click(kind.many());
            u.click("new, from scratch");
            assert!(u.sees("NO NAME YET") && u.sees("give it a name"), "{}", kind.many());
            u.click("save");
            assert!(u.sees("NO NAME YET"));
            u.click("cancel");
        }
        u.click("weapons");
        u.click("10mm Pistol");
        assert!(u.sees("10MM PISTOL") && !u.sees("edit") && !u.sees("delete"));
        u.click("new, from this one");
        u.click("10mm Pistol (copy)");
        let all = egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
        // (the field reads the key's modifiers from the event)
        u.frame(vec![all, egui::Event::Text("Old Faithful".into())]);
        assert!(u.sees("OLD FAITHFUL"));
        u.click("Vicious");
        // a slot goes, with its mods, and a mod is picked for another
        u.click("Grip");
        let slot = u.text.iter().find(|(t, _)| t.starts_with("Receiver: ") && t.ends_with(" chosen")).unwrap().0.clone();
        u.click(&slot);
        // (it opens a little at a time)
        for _ in 0..40 {
            u.frame(vec![]);
        }
        u.click("none of these");
        u.click("Hardened");
        assert!(u.sees("Receiver: 1 chosen"));
        // leaving asks first
        u.click("cancel");
        assert!(u.sees("leave without saving?"));
        u.click("stay");
        u.click("save");
        assert!(u.sees("saved Old Faithful") && u.sees("Old Faithful  (custom)"));
        let made = own(&u);
        assert_eq!(made.len(), 1);
        let draft = u.app.runtime.block_on(db.item_draft(ItemKind::Weapon, made[0].id)).unwrap();
        let What::Weapon(w) = &draft.what else { panic!("not a weapon") };
        assert!(draft.name == "Old Faithful" && draft.secret && w.effects.iter().any(|(e, _)| *e == 8));
        assert!(w.slots.contains(&1) && !w.slots.contains(&4));
        let mods = u.app.runtime.block_on(db.load_item_details()).unwrap().weapon_mod_slots[&made[0].id].clone();
        assert!(mods.iter().find(|s| s.slot_id == 1).unwrap().mods.len() == 1 && !mods.iter().any(|s| s.slot_id == 4));

        // gone again, once it's sure
        u.click("delete");
        u.click("keep");
        assert_eq!(own(&u).len(), 1);
        u.click("delete");
        u.click("yes, delete");
        assert!(own(&u).is_empty() && u.sees("deleted Old Faithful"));

        // two that a player asks for: one is changed and approved, one isn't
        let rt = tokio::runtime::Runtime::new().unwrap();
        let party = rt.block_on(db.load_parties()).unwrap().into_iter().find(|p| p.id != fallout_db::NIL_ID).unwrap();
        let player = rt.block_on(db.load_players()).unwrap().into_iter().find(|p| p.id != fallout_db::NIL_ID).unwrap();
        for name in ["Aunt's Gun", "Doomsday"] {
            let draft = fallout_db::ItemDraft { name: name.into(), ..fallout_db::ItemDraft::blank(ItemKind::Weapon) };
            rt.block_on(db.ask_item(&party.id, &player.id, &fallout_db::ItemAsk { id: name.into(), draft, note: "please".into() })).unwrap();
        }
        u.app.asked_read = None;
        u.frame(vec![]);
        assert!(u.sees("PLAYERS ASK FOR") && u.sees("Doomsday"));
        // (the last one)
        u.click("look at it");
        assert!(u.sees("DOOMSDAY"));
        u.click("decline");
        assert!(u.sees("declined Doomsday") && u.sees("PLAYERS ASK FOR"));
        u.click("look at it");
        assert!(u.sees("AUNT'S GUN") && u.sees("approve") && u.sees(&party.name), "{:?}", u.text);
        u.click("Vicious");
        u.click("approve");
        assert!(u.sees(&format!("approved Aunt's Gun for {}", player.username)), "{:?}", u.text);
        let made = own(&u);
        assert_eq!(made.len(), 1);
        let item = rt.block_on(db.item_draft(ItemKind::Weapon, made[0].id)).unwrap();
        assert!(item.party == Some(party.id.clone()) && !item.secret);
        assert!(!u.sees("PLAYERS ASK FOR"));
        let states: Vec<_> = rt.block_on(db.item_requests_of(&player.id)).unwrap().into_iter().map(|q| (q.id, q.state)).collect();
        use fallout_db::AskState;
        assert!(states.contains(&("Aunt's Gun".into(), AskState::Approved)) && states.contains(&("Doomsday".into(), AskState::Declined)));
        assert_eq!(own(&u).len(), 1);
        u.click("< gm tools");
        assert!(u.app.screen == Screen::GmTools);
        let _ = std::fs::remove_file(path);
    }

    /// A GM's evening on a copy of the database in FALLOUT_DB: the party is
    /// remembered, sheets lead back to where they were opened, whoever joins
    /// can be added to an open fight, and shooting uses ammunition.
    #[test]
    #[ignore]
    fn running_a_fight() {
        let path = std::env::temp_dir().join(format!("fallout_fight_{}.db", std::process::id()));
        std::fs::copy(std::env::var("FALLOUT_DB").expect("set FALLOUT_DB"), &path).unwrap();
        tokio::runtime::Runtime::new().unwrap().block_on(fallout_db::migrate(&path)).unwrap();
        let (file, mut settings) = SettingsFile::open(None);
        settings.db_path = path.to_string_lossy().into_owned();
        let mut u = User { app: App::with(file, settings), ctx: egui::Context::default(), text: Vec::new(), tall: 1100.0 };
        let db = u.db();
        let run = |u: &User, what: &str, id: &str| -> fallout_core::CharacterRecord {
            u.app.runtime.block_on(db.load_character(id)).unwrap_or_else(|e| panic!("{what}: {e}"))
        };
        let parties: Vec<_> = u.app.runtime.block_on(db.load_parties()).unwrap().into_iter().filter(|p| p.id != fallout_db::NIL_ID).collect();
        let sample = u.app.runtime.block_on(db.list_characters()).unwrap().into_iter().find(|c| c.accepted && c.party_id != fallout_db::NIL_ID).unwrap();
        // not the one it opens on by itself
        let other = parties.iter().find(|p| p.id != parties[0].id).expect("two parties").clone();
        let mut hero = run(&u, "sample", &sample.id);
        (hero.id, hero.name, hero.party_id) = ("33333333-3333-4333-8333-333333333333".into(), "First Hero".into(), other.id.clone());
        hero.weapons = vec![fallout_core::WeaponItem { weapon_id: 2, ..Default::default() }];
        hero.ammo = vec![(2, 20)];
        hero.current_health = hero.current_health.max(1);
        u.app.runtime.block_on(db.insert_character(&hero)).unwrap();

        // the party they picked is the one it opens on the next time
        u.app.screen = Screen::GmTools;
        u.click("manage campaign");
        assert_eq!(u.app.campaign.party(), Some(parties[0].id.as_str()));
        u.click(&parties[0].name);
        u.click(&other.name);
        assert_eq!(u.app.settings.campaign_party, other.id);
        u.click("< gm tools");
        u.click("manage campaign");
        assert_eq!(u.app.campaign.party(), Some(other.id.as_str()));

        // a sheet, and back; the change made meanwhile shows
        u.click("First Hero");
        assert_eq!(u.app.screen, Screen::NewCharacter);
        u.app.runtime.block_on(db.set_caps(&hero.id, 4321)).unwrap();
        u.click("x");
        assert_eq!(u.app.screen, Screen::Campaign);
        assert!(u.sees("caps 4321"));
        // from the parties page too
        u.app.screen = Screen::ManageParties;
        u.click(&other.name);
        u.click("First Hero");
        assert_eq!(u.app.screen, Screen::NewCharacter);
        u.click("x");
        assert_eq!(u.app.screen, Screen::ManageParties);
        u.app.screen = Screen::Campaign;

        // someone joins while the fight is open
        u.click("encounters");
        u.click("create");
        assert!(u.sees("First Hero") && !u.sees("Late Comer"));
        let mut late = hero.clone();
        (late.id, late.name) = ("44444444-4444-4444-8444-444444444444".into(), "Late Comer".into());
        u.app.runtime.block_on(db.insert_character(&late)).unwrap();
        fallout_net::mark_changed(&late.id);
        assert!(u.sees("Late Comer"));
        // and an NPC with a gun
        let (foe, gun) = u
            .app
            .runtime
            .block_on(async {
                for n in db.list_npcs().await? {
                    let d = db.npc_draft(n.kind, &n.id).await?;
                    if let Some(a) = d.attacks.iter().find(|a| a.range.is_some() && a.tn.is_some() && a.rate.unwrap_or(0) > 0).cloned() {
                        return Ok::<_, fallout_db::DbError>(Some((d, a)));
                    }
                }
                Ok(None)
            })
            .unwrap()
            .unwrap();
        let fight = u.app.runtime.block_on(db.encounters(&other.id)).unwrap().remove(0);
        u.app.runtime.block_on(db.add_npcs(&fight.id, foe, "Test Foe", 1)).unwrap();
        u.click("factions");
        u.click("encounters");
        u.click("Late Comer");
        u.click("add characters");
        u.click("nobody (straight to round 1)");
        u.click("Late Comer");
        u.click("start combat");
        assert!(u.sees("LATE COMER'S TURN"));

        // shooting: one round for the attack, more with the damage
        let left = |u: &User| run(u, "late", &late.id).ammo.iter().find(|(a, _)| *a == 2).map_or(0, |(_, n)| *n);
        u.click("[10mm Pistol]");
        u.click("roll to hit");
        assert_eq!(left(&u), 19);
        u.click("roll to hit");
        assert_eq!(left(&u), 19, "once an attack");
        u.click("roll damage");
        assert_eq!(left(&u), 19);
        assert!(u.sees("1 round used"));
        u.click("new attack");
        // damage alone is a whole attack
        u.click("roll damage");
        assert_eq!(left(&u), 18);
        u.click("new attack");
        u.click("use up ammo");
        u.click("roll to hit");
        assert_eq!(left(&u), 18, "not when it's off");

        // the NPC shoots back, and the damage is ready to apply
        u.click("next turn >");
        if !u.sees("TEST FOE'S TURN") {
            u.click("next turn >");
        }
        u.click(&format!("[{}]", gun.name));
        assert!(!u.sees("use up ammo"));
        u.click("nobody picked");
        u.click("Late Comer");
        u.click("roll to hit");
        u.click("roll damage");
        assert!(u.sees("for Late Comer: check the location") && u.sees("hit location"));
        let _ = std::fs::remove_file(path);
    }
}
