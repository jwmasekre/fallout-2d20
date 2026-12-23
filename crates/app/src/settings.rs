//! Everything that persists between runs: theme, custom palettes, CRT
//! parameters, paths and font. Stored as JSON in the OS config directory.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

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
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: ThemeId::Capital,
            custom_palette: Palette::default(),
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
        Settings::config_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Settings::config_path() else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(path, json)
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

#[cfg(test)]
mod tests {
    use super::*;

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
