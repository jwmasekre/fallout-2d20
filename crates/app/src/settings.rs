//! Everything that persists between runs: theme, custom palettes, CRT
//! parameters, paths and font. Stored as JSON in the OS config directory.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::crt::CrtParams;
use crate::theme::{NamedPalette, Palette, ThemeId};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeId,
    /// The working custom palette (what the `custom` theme shows).
    pub custom_palette: Palette,
    /// False until the player edits the custom palette; until then selecting
    /// `custom` starts from whichever theme was active.
    pub custom_defined: bool,
    pub saved_palettes: Vec<NamedPalette>,
    pub crt_enabled: bool,
    pub crt: CrtParams,
    pub db_path: String,
    /// Empty = use egui's built-in monospace font.
    pub font_path: String,
    pub font_size: f32,
    /// Added after every letter, in hundredths of the font size (7.3.2).
    pub letter_spacing: f32,
    /// Use the operating system's title bar instead of the app's own.
    pub native_titlebar: bool,
    /// The terminal version uses the terminal's own colors instead of the
    /// theme's (2.7.0).
    pub tui_terminal_colors: bool,
    /// The rules reference is showing (3.1.0).
    pub rules_open: bool,
    /// It has a window of its own instead of the side of this one.
    pub rules_detached: bool,
    /// Hovering a number on the character sheet shows its rule (3.1.1).
    pub rule_hints: bool,
    /// The player's sourcebook PDFs (3.2.0).
    pub books: crate::books::BookSettings,
    /// The GM's web server (8.0.0).
    pub web: WebSettings,
    /// The party manage campaign was last on.
    pub campaign_party: String,
    /// Look for a newer version when the app starts (8.0.2).
    pub check_updates: bool,
}

/// Kept here and not in the database, which gets copied to other devices.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebSettings {
    pub on: bool,
    pub address: String,
    pub key: String,
    /// The ids of the parties that are online.
    pub parties: Vec<String>,
}

impl std::fmt::Debug for WebSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WebSettings {{ on: {}, address: {:?}, parties: {:?} }}", self.on, self.address, self.parties)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: ThemeId::Capital,
            custom_palette: ThemeId::NuclearShadow.builtin().expect("builtin theme"),
            custom_defined: false,
            saved_palettes: Vec::new(),
            // it costs battery, so a phone starts without it
            crt_enabled: !crate::platform::phone(),
            crt: CrtParams::default(),
            db_path: "fallout_2d20.db".to_string(),
            font_path: String::new(),
            font_size: if crate::platform::phone() { 14.0 } else { 16.0 },
            letter_spacing: 0.0,
            native_titlebar: false,
            tui_terminal_colors: false,
            rules_open: false,
            rules_detached: false,
            rule_hints: true,
            books: Default::default(),
            web: Default::default(),
            campaign_party: String::new(),
            check_updates: true,
        }
    }
}

/// Where a file named in the settings is. An absolute path is used as is.
/// A relative one (the default `fallout_2d20.db`) is looked for next to the
/// program first, then in the folder it was started from, so a release
/// started from a shortcut finds its database and `cargo run` from the
/// project folder still finds the one there. When it is in neither, the
/// path next to the program (where a release keeps it).
pub fn resolve(path: &str) -> PathBuf {
    let path = PathBuf::from(path.trim());
    // a phone app has one folder of its own
    #[cfg(target_os = "android")]
    if let Some(dir) = crate::android::files_dir() {
        return dir.join(path);
    }
    if path.is_absolute() || path.as_os_str().is_empty() {
        return path;
    }
    let beside_exe = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join(&path)));
    if let Some(p) = beside_exe.as_ref().filter(|p| p.exists()) {
        return p.clone();
    }
    if path.exists() {
        return path;
    }
    beside_exe.unwrap_or(path)
}

impl Settings {
    /// The database file (see `resolve`).
    pub fn db_file(&self) -> PathBuf {
        resolve(&self.db_path)
    }

    pub fn config_path() -> Option<PathBuf> {
        crate::platform::config_dir().map(|d| d.join("settings.json"))
    }

    /// Missing or unreadable files give the defaults.
    pub fn load() -> Settings {
        Settings::config_path().and_then(|p| Settings::read(&p)).unwrap_or_default()
    }

    fn read(path: &Path) -> Option<Settings> {
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
    }

    pub fn save(&self) -> std::io::Result<()> {
        Settings::config_path().map_or(Ok(()), |p| self.write(&p))
    }

    /// Put in place whole, so another program never reads half of it.
    fn write(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        // (a link stays a link)
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let new = path.with_extension(format!("{}.new", std::process::id()));
        let done = std::fs::write(&new, &json).and_then(|_| std::fs::rename(&new, &path));
        if done.is_err() {
            let _ = std::fs::remove_file(&new);
            return std::fs::write(path, json);
        }
        done
    }

    /// The palette the UI is using right now.
    pub fn active_palette(&self) -> Palette {
        self.theme.builtin().unwrap_or(self.custom_palette)
    }

    /// Switch theme. The first time `custom` is picked it starts as a copy of
    /// the theme that was active.
    pub fn select_theme(&mut self, new: ThemeId) {
        if new == self.theme {
            return;
        }
        if new == ThemeId::Custom && !self.custom_defined {
            self.custom_palette = self.active_palette();
        }
        self.theme = new;
    }
}

/// The settings file, which the main program, its terminal version and the
/// campaign builder all change, maybe at the same time (7.4.0). Each writes
/// only what was changed in it, and takes in what the others wrote.
pub struct SettingsFile {
    /// `None` keeps nothing.
    path: Option<PathBuf>,
    /// What the file said when it was last read or written.
    known: Settings,
    time: Option<SystemTime>,
}

/// Does to `onto` what was done to `before` to get `now`.
fn redo(before: &Value, now: &Value, onto: &mut Value) {
    let (Value::Object(b), Value::Object(n), Value::Object(o)) = (before, now, &mut *onto) else {
        *onto = now.clone();
        return;
    };
    for key in b.keys().filter(|k| !n.contains_key(*k)) {
        o.remove(key);
    }
    for (key, value) in n {
        match (b.get(key), o.get_mut(key)) {
            (Some(was), _) if was == value => {}
            (Some(was), Some(there)) => redo(was, value, there),
            _ => {
                o.insert(key.clone(), value.clone());
            }
        }
    }
}

impl SettingsFile {
    /// The file and what it says; the defaults when it's missing or can't be
    /// read.
    pub fn open(path: Option<PathBuf>) -> (SettingsFile, Settings) {
        let mut file = SettingsFile { path, known: Settings::default(), time: None };
        file.time = file.time_now();
        file.known = file.path.as_deref().and_then(Settings::read).unwrap_or_default();
        let settings = file.known.clone();
        (file, settings)
    }

    fn time_now(&self) -> Option<SystemTime> {
        std::fs::metadata(self.path.as_ref()?).ok()?.modified().ok()
    }

    /// Takes in what another program wrote since. What was changed here and
    /// isn't saved yet stays.
    pub fn refresh(&mut self, settings: &mut Settings) {
        let time = self.time_now();
        if time.is_none() || time == self.time {
            return;
        }
        let Some(theirs) = self.path.as_deref().and_then(Settings::read) else { return };
        self.time = time;
        let values = (serde_json::to_value(&self.known), serde_json::to_value(&*settings), serde_json::to_value(&theirs));
        if let (Ok(before), Ok(now), Ok(mut onto)) = values {
            redo(&before, &now, &mut onto);
            if let Ok(both) = serde_json::from_value(onto) {
                *settings = both;
            }
        }
        self.known = theirs;
    }

    /// Writes what was changed, if anything was.
    pub fn save(&mut self, settings: &mut Settings) -> std::io::Result<()> {
        if self.path.is_none() || *settings == self.known {
            return Ok(());
        }
        self.refresh(settings);
        if let Some(path) = &self.path {
            settings.write(path)?;
        }
        self.known = settings.clone();
        self.time = self.time_now();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_programs_keep_each_others_changes() {
        let dir = std::env::temp_dir().join(format!("fallout_settings_{}", std::process::id()));
        let path = dir.join("settings.json");
        let _ = std::fs::remove_dir_all(&dir);
        let open = || SettingsFile::open(Some(path.clone()));
        // so that the second write has a later time, however coarse the clock
        let wait = || std::thread::sleep(std::time::Duration::from_millis(30));
        let (mut one, mut a) = open();
        assert_eq!(a, Settings::default());
        one.save(&mut a).unwrap();
        assert!(!path.exists(), "nothing was changed, so nothing is written");
        a.font_size = 20.0;
        a.books.links.insert(1, crate::books::BookLink { path: "core.pdf".into(), offset: 2 });
        one.save(&mut a).unwrap();

        let (mut two, mut b) = open();
        assert_eq!(a, b);
        b.theme = ThemeId::Mojave;
        b.crt.distortion = 0.3;
        b.books.links.insert(5, crate::books::BookLink { path: "winter.pdf".into(), offset: 2 });
        wait();
        two.save(&mut b).unwrap();
        // the first doesn't know yet, and changes something else
        a.letter_spacing = 5.0;
        a.crt.roll_speed = 0.7;
        a.books.links.remove(&1);
        wait();
        one.save(&mut a).unwrap();
        for s in [&a, &open().1] {
            assert_eq!((s.theme, s.font_size, s.letter_spacing), (ThemeId::Mojave, 20.0, 5.0));
            assert_eq!((s.crt.distortion, s.crt.roll_speed), (0.3, 0.7));
            assert_eq!(s.books.links.keys().copied().collect::<Vec<_>>(), [5]);
        }
        // the second takes that in, and keeps what it hasn't saved
        b.crt_enabled = false;
        two.refresh(&mut b);
        assert_eq!((b.letter_spacing, b.crt_enabled, open().1.crt_enabled), (5.0, false, true));
        two.save(&mut b).unwrap();
        assert!(!open().1.crt_enabled);
        // half a file changes nothing
        wait();
        std::fs::write(&path, "{\"theme\":").unwrap();
        let before = b.clone();
        two.refresh(&mut b);
        assert_eq!(b, before);
        b.font_size = 12.0;
        two.save(&mut b).unwrap();
        assert_eq!(open().1, b);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing is left beside it");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn round_trip_and_partial_files() {
        let mut s = Settings::default();
        s.theme = ThemeId::Mojave;
        s.crt.distortion = 0.2;
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), s);
        // an older file with only some keys still loads, rest default
        let partial: Settings = serde_json::from_str(r#"{"theme":"Commonwealth"}"#).unwrap();
        assert_eq!(partial.theme, ThemeId::Commonwealth);
        assert!(partial.crt_enabled);
        assert_eq!(partial.font_size, 16.0);
        assert!(!partial.native_titlebar);
    }

    #[test]
    fn first_custom_selection_copies_the_active_theme() {
        let mut s = Settings::default();
        s.select_theme(ThemeId::NuclearWinter);
        s.select_theme(ThemeId::Custom);
        assert_eq!(s.custom_palette, ThemeId::NuclearWinter.builtin().unwrap());
        assert_eq!(s.active_palette(), s.custom_palette);
    }

    #[test]
    fn defined_custom_palette_is_kept() {
        let mut s = Settings::default();
        s.custom_palette.text = [1, 2, 3];
        s.custom_defined = true;
        s.select_theme(ThemeId::Custom);
        assert_eq!(s.custom_palette.text, [1, 2, 3]);
    }

    #[test]
    fn absolute_and_found_paths_resolve() {
        let abs = std::env::temp_dir().join("fallout_resolve_test.db");
        assert_eq!(resolve(abs.to_str().unwrap()), abs);
        assert_eq!(resolve(""), PathBuf::new());
        // not next to the test binary nor here: the path beside the program
        let missing = resolve("no_such_file_anywhere.db");
        assert!(missing.ends_with("no_such_file_anywhere.db"));
        assert!(missing.is_absolute());
        // found in the current folder
        let here = "fallout_resolve_here.db";
        std::fs::write(here, b"x").unwrap();
        assert_eq!(resolve(here), PathBuf::from(here));
        std::fs::remove_file(here).unwrap();
    }
}
