//! The terminal version (2.7.0): character creation, character sheets and
//! levelling, drawn with ratatui. It runs with `--tui`, or from the GUI's
//! main menu with the backquote / tilde key, which opens it in a console
//! window of its own. The pages themselves are children of the GUI's page
//! modules (`creation::tui`, `levelup_flow::tui`, ...), so both front ends
//! share one set of rules and one set of saves.

pub mod ui;

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use fallout_db::{CharacterSummary, Db};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::{DefaultTerminal, Frame};
use tokio::runtime::Runtime;

use crate::creation::tui::CreationTui;
use crate::creation::{Creation, Exit};
use crate::rules_page::tui::RulesTui;
use crate::settings::Settings;
use ui::{Cursor, Item, Key, Look};

/// The command-line switch that starts the terminal version.
pub const FLAG: &str = "--tui";

enum DbState {
    Ready(Db),
    NeedsMigration(PathBuf),
    Problem(String),
}

fn connect(runtime: &Runtime, path: PathBuf) -> DbState {
    if !path.exists() {
        return DbState::Problem(format!("database not found: {}", path.display()));
    }
    match runtime.block_on(fallout_db::needs_migration(&path)) {
        Ok(true) => DbState::NeedsMigration(path),
        Ok(false) => match runtime.block_on(Db::open(&path)) {
            Ok(db) => DbState::Ready(db),
            Err(e) => DbState::Problem(e.to_string()),
        },
        Err(e) => DbState::Problem(e.to_string()),
    }
}

/// Backs the file up, migrates it and opens it (as the GUI does).
fn migrate(runtime: &Runtime, path: PathBuf) -> DbState {
    if let Err(e) = fallout_db::backup(&path) {
        return DbState::Problem(format!("could not back up {}: {e}", path.display()));
    }
    match runtime.block_on(Db::open_and_migrate(&path)) {
        Ok(db) => DbState::Ready(db),
        Err(e) => DbState::Problem(e.to_string()),
    }
}

/// The look the settings ask for.
pub fn look_for(settings: &Settings) -> Look {
    if settings.tui_terminal_colors {
        Look::terminal()
    } else {
        Look::from_palette(&settings.active_palette())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuAct {
    New,
    Characters,
    Colors,
    Update,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListAct {
    Open(usize),
    Back,
}

enum Screen {
    Menu,
    Characters(Vec<CharacterSummary>),
    Edit(Box<CreationTui>),
}

struct App {
    settings: Settings,
    runtime: Runtime,
    db: DbState,
    screen: Screen,
    cursor: Cursor,
    status: Option<String>,
    quit: bool,
    /// The rules reference, over whatever screen is up (F1).
    rules: Option<RulesTui>,
}

impl App {
    fn new() -> App {
        let settings = Settings::load();
        let runtime = Runtime::new().expect("tokio runtime");
        let db = connect(&runtime, settings.db_file());
        ui::set_look(look_for(&settings));
        App { settings, runtime, db, screen: Screen::Menu, cursor: Cursor::default(), status: None, quit: false, rules: None }
    }

    fn go(&mut self, screen: Screen) {
        self.screen = screen;
        self.cursor.reset();
    }

    fn db_line(&self) -> String {
        match &self.db {
            DbState::Ready(_) => format!("database: {}", self.settings.db_file().display()),
            DbState::NeedsMigration(p) => format!("database needs updating: {}", p.display()),
            DbState::Problem(m) => format!("database problem: {m}"),
        }
    }

    fn menu_rows(&self) -> Vec<Item<MenuAct>> {
        let mut out = vec![
            Item::styled("FALLOUT 2d20", ui::head()),
            Item::styled("character creator - terminal edition", ui::dim()),
            Item::blank(),
        ];
        let ready = matches!(self.db, DbState::Ready(_));
        if ready {
            out.push(Item::act("  new character", MenuAct::New));
            out.push(Item::act("  characters", MenuAct::Characters));
        }
        if let DbState::NeedsMigration(p) = &self.db {
            out.extend(ui::para(
                &format!(
                    "{} was made by an older version. Updating reshapes it for this one; a backup copy is saved next to it first.",
                    p.display()
                ),
                70,
                2,
                ui::warn(),
            ));
            out.push(Item::act("  update the database", MenuAct::Update));
        }
        let colors = if self.settings.tui_terminal_colors {
            "the terminal's own".to_string()
        } else {
            format!("the {} theme", self.settings.theme.label())
        };
        out.push(Item::act(format!("  colors: {colors}"), MenuAct::Colors));
        out.push(Item::act("  quit", MenuAct::Quit));
        out.push(Item::blank());
        out.push(Item::styled(self.db_line(), ui::dim()));
        out.extend(ui::para(
            "colors switches between the GUI's theme (picked in the GUI) and the terminal's own colors. \
             Managing parties, players and campaigns, the NPC codex and hosting stay in the GUI.",
            80,
            0,
            ui::dim(),
        ));
        out
    }

    fn list_rows(list: &[CharacterSummary]) -> Vec<Item<ListAct>> {
        let mut out = vec![
            Item::styled(format!("  {:<28}{:>5}  {:<22}{}", "name", "level", "origin", "player / party"), ui::dim()),
        ];
        if list.is_empty() {
            out.push(Item::styled("  no characters yet", ui::dim()));
        }
        for (i, c) in list.iter().enumerate() {
            let name = if c.name.trim().is_empty() { "(unnamed)".to_string() } else { c.name.clone() };
            let unfinished = if c.accepted { "" } else { "  (unfinished)" };
            let line = Line::from(vec![
                Span::styled(format!("  {:<28}", ui::clip(&name, 27)), ui::strong()),
                Span::raw(format!("{:>5}  {:<22}", c.level, ui::clip(&c.origin, 21))),
                Span::styled(format!("{} / {}{unfinished}", c.player, c.party), ui::dim()),
            ]);
            out.push(Item::act(line, ListAct::Open(i)));
        }
        out.push(Item::blank());
        out.push(Item::act(Line::styled("[ back ]", ui::accent()), ListAct::Back));
        out
    }

    fn key(&mut self, ev: KeyEvent) {
        if ev.modifiers.contains(KeyModifiers::CONTROL) && ev.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        self.status = None;
        let db = match &self.db {
            DbState::Ready(db) => Some(db.clone()),
            _ => None,
        };
        if let Some(rules) = self.rules.as_mut() {
            if rules.key(&ev) {
                self.rules = None;
            }
            return;
        }
        if ev.code == KeyCode::F(1) {
            self.rules = Some(RulesTui::new(&self.runtime, db.as_ref()));
            return;
        }
        match &mut self.screen {
            Screen::Edit(t) => {
                if let Some(db) = db.as_ref() {
                    if t.key(&ev, &self.runtime, db) == Exit::MainMenu {
                        self.go(Screen::Menu);
                    }
                }
            }
            Screen::Characters(list) => {
                if ev.code == KeyCode::Esc {
                    self.go(Screen::Menu);
                    return;
                }
                let items = App::list_rows(list);
                self.cursor.settle(&items);
                if self.cursor.key(&items, &ev) {
                    return;
                }
                if ui::row_key(&ev) != Some(Key::Activate) {
                    return;
                }
                match self.cursor.current(&items).copied() {
                    Some(ListAct::Back) => self.go(Screen::Menu),
                    Some(ListAct::Open(i)) => {
                        let (Some(db), Some(id)) = (db, list.get(i).map(|c| c.id.clone())) else {
                            return;
                        };
                        let opened = self
                            .runtime
                            .block_on(db.load_character(&id))
                            .and_then(|r| Creation::from_record(&self.runtime, &db, r));
                        match opened {
                            Ok(c) => self.go(Screen::Edit(Box::new(CreationTui::new(c)))),
                            Err(e) => self.status = Some(format!("could not open the character: {e}")),
                        }
                    }
                    None => {}
                }
            }
            Screen::Menu => {
                if matches!(ev.code, KeyCode::Esc | KeyCode::Char('q')) {
                    self.quit = true;
                    return;
                }
                let items = self.menu_rows();
                self.cursor.settle(&items);
                if self.cursor.key(&items, &ev) {
                    return;
                }
                if ui::row_key(&ev) != Some(Key::Activate) {
                    return;
                }
                match self.cursor.current(&items).copied() {
                    Some(MenuAct::Quit) => self.quit = true,
                    Some(MenuAct::Colors) => {
                        self.settings.tui_terminal_colors = !self.settings.tui_terminal_colors;
                        ui::set_look(look_for(&self.settings));
                        // keep the rest of the file as the GUI last wrote it
                        let mut on_disk = Settings::load();
                        on_disk.tui_terminal_colors = self.settings.tui_terminal_colors;
                        if let Err(e) = on_disk.save() {
                            self.status = Some(format!("could not save the settings: {e}"));
                        }
                    }
                    Some(MenuAct::Update) => {
                        if let DbState::NeedsMigration(p) = &self.db {
                            self.db = migrate(&self.runtime, p.clone());
                            self.cursor.reset();
                        }
                    }
                    Some(MenuAct::New) => {
                        let Some(db) = db else {
                            return;
                        };
                        match Creation::start(&self.runtime, &db) {
                            Ok(c) => self.go(Screen::Edit(Box::new(CreationTui::new(c)))),
                            Err(e) => self.status = Some(format!("could not load the creation data: {e}")),
                        }
                    }
                    Some(MenuAct::Characters) => {
                        let Some(db) = db else {
                            return;
                        };
                        match self.runtime.block_on(db.list_characters()) {
                            Ok(list) => self.go(Screen::Characters(list)),
                            Err(e) => self.status = Some(format!("could not list the characters: {e}")),
                        }
                    }
                    None => {}
                }
            }
        }
    }

    fn draw(&mut self, f: &mut Frame) {
        let area = f.area();
        f.render_widget(Block::default().style(ui::base()), area);
        let parts = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(3), Constraint::Length(2)])
            .split(area);
        let (title, hints, status) = match &self.screen {
            Screen::Menu => ("main menu".to_string(), "up/down: move   enter: choose   q: quit", None),
            Screen::Characters(_) => ("characters".to_string(), "up/down: move   enter: open   esc: back", None),
            Screen::Edit(t) => (t.title(), t.hints(), t.status()),
        };
        let (title, hints, status) = match &self.rules {
            Some(r) => ("rules".to_string(), r.hints(), None),
            None => (title, hints, self.status.clone().or(status)),
        };
        let header = Line::from(vec![
            Span::styled(" FALLOUT 2d20 ", ui::cursor()),
            Span::styled(format!("  {title}"), ui::strong()),
        ]);
        f.render_widget(Paragraph::new(header).style(ui::base()), parts[0]);
        let body = parts[1];
        match &mut self.screen {
            _ if self.rules.is_some() => {
                if let Some(r) = self.rules.as_mut() {
                    r.draw(f, body);
                }
            }
            Screen::Menu => {
                let items = self.menu_rows();
                let w = body.width.min(84);
                let rect = Rect { x: body.x + (body.width - w) / 2, width: w, ..body };
                self.cursor.settle(&items);
                self.cursor.render(f, rect, &items, "menu");
            }
            Screen::Characters(list) => {
                let items = App::list_rows(list);
                self.cursor.settle(&items);
                self.cursor.render(f, body, &items, "characters");
            }
            Screen::Edit(t) => t.draw(f, body),
        }
        let status_line = match status {
            Some(s) => Line::styled(format!(" {s}"), ui::warn()),
            None => Line::default(),
        };
        f.render_widget(
            Paragraph::new(vec![
                status_line,
                Line::styled(format!(" {hints}{}", if self.rules.is_none() { "   F1: rules" } else { "" }), ui::dim()),
            ]).style(ui::base()),
            parts[2],
        );
    }

    fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        while !self.quit {
            if let (Screen::Edit(t), DbState::Ready(db)) = (&mut self.screen, &self.db) {
                t.prepare(&self.runtime, db);
            }
            terminal.draw(|f| self.draw(f))?;
            // poll, so changes from a hosted game (and resizes) show up
            if event::poll(Duration::from_millis(500))? {
                match event::read()? {
                    Event::Key(ev) if ev.kind != KeyEventKind::Release => self.key(ev),
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

/// Runs the terminal version until the player quits.
pub fn run() -> io::Result<()> {
    #[cfg(windows)]
    console::ensure();
    let mut app = App::new();
    let mut terminal = ratatui::init();
    let result = app.run(&mut terminal);
    ratatui::restore();
    result
}

/// Starts the terminal version in a window of its own (the GUI's hidden
/// key). The GUI keeps running.
pub fn launch() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    spawn_terminal(&exe)
}

#[cfg(windows)]
fn spawn_terminal(exe: &std::path::Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // a console of its own (a release build has none to share)
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    std::process::Command::new(exe)
        .arg(FLAG)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn spawn_terminal(exe: &std::path::Path) -> Result<(), String> {
    let script = format!("tell application \"Terminal\" to do script \"'{}' {FLAG}\"", exe.display());
    std::process::Command::new("osascript")
        .args(["-e", &script, "-e", "tell application \"Terminal\" to activate"])
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn spawn_terminal(exe: &std::path::Path) -> Result<(), String> {
    let exe = exe.to_string_lossy().into_owned();
    // the user's terminal first, then the usual ones
    let mut candidates: Vec<(String, Vec<String>)> = Vec::new();
    if let Ok(t) = std::env::var("TERMINAL") {
        if !t.trim().is_empty() {
            candidates.push((t, vec!["-e".to_string(), exe.clone(), FLAG.to_string()]));
        }
    }
    for (t, a) in [
        ("x-terminal-emulator", "-e"),
        ("gnome-terminal", "--"),
        ("konsole", "-e"),
        ("xfce4-terminal", "-x"),
        ("alacritty", "-e"),
        ("kitty", ""),
        ("wezterm", "start"),
        ("xterm", "-e"),
    ] {
        let mut args: Vec<String> = Vec::new();
        if !a.is_empty() {
            args.push(a.to_string());
        }
        args.push(exe.clone());
        args.push(FLAG.to_string());
        candidates.push((t.to_string(), args));
    }
    let mut tried: Vec<String> = Vec::new();
    for (term, args) in candidates {
        match std::process::Command::new(&term).args(&args).spawn() {
            Ok(_) => return Ok(()),
            Err(_) => tried.push(term),
        }
    }
    Err(format!("no terminal found (tried {}); run it with {FLAG}", tried.join(", ")))
}

#[cfg(windows)]
mod console {
    //! A release build is a windowed program with no console: give the
    //! terminal version one.
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleWindow() -> *mut core::ffi::c_void;
        fn AllocConsole() -> i32;
    }

    pub fn ensure() {
        // SAFETY: plain Win32 calls with no arguments; a process that has a
        // console keeps it, one without gets a new one
        unsafe {
            if GetConsoleWindow().is_null() {
                AllocConsole();
            }
        }
    }
}
