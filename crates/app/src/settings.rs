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
    /// Use the operating system's title bar instead of the app's own.
    pub native_titlebar: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: ThemeId::Capital,
            custom_palette: Palette::default(),
            custom_defined: false,
            saved_palettes: Vec::new(),
            crt_enabled: true,
            crt: CrtParams::default(),
            db_path: "fallout_2d20.db".to_string(),
            font_path: String::new(),
            font_size: 16.0,
            native_titlebar: false,
        }
    }
}

impl Settings {
    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("fallout_2d20").join("settings.json"))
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
}
