//! The six themes and the palette -> egui style mapping.

use eframe::egui::{Color32, Stroke, Visuals};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeId {
    Capital,
    Mojave,
    Commonwealth,
    NuclearWinter,
    NuclearShadow,
    Custom,
}

impl ThemeId {
    pub const ALL: [ThemeId; 6] = [
        ThemeId::Capital,
        ThemeId::Mojave,
        ThemeId::Commonwealth,
        ThemeId::NuclearWinter,
        ThemeId::NuclearShadow,
        ThemeId::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeId::Capital => "capital",
            ThemeId::Mojave => "mojave",
            ThemeId::Commonwealth => "commonwealth",
            ThemeId::NuclearWinter => "nuclear winter",
            ThemeId::NuclearShadow => "nuclear shadow",
            ThemeId::Custom => "custom",
        }
    }

    /// `None` for custom: that palette lives in the settings.
    pub fn builtin(self) -> Option<Palette> {
        let p = |background, panel, text, dim_text, accent, border, tint| Palette {
            background,
            panel,
            text,
            dim_text,
            accent,
            border,
            tint,
        };
        match self {
            // green terminal
            ThemeId::Capital => Some(p(
                [0, 16, 0], [0, 32, 0], [51, 255, 51], [26, 160, 26],
                [102, 255, 102], [20, 110, 20], [60, 255, 60],
            )),
            // amber terminal
            ThemeId::Mojave => Some(p(
                [20, 12, 0], [36, 22, 0], [255, 176, 0], [170, 115, 0],
                [255, 204, 51], [120, 80, 0], [255, 176, 40],
            )),
            // classic blue / yellow
            ThemeId::Commonwealth => Some(p(
                [16, 38, 74], [24, 54, 102], [255, 225, 77], [200, 175, 60],
                [255, 205, 0], [70, 110, 170], [255, 230, 120],
            )),
            // light
            ThemeId::NuclearWinter => Some(p(
                [240, 242, 245], [255, 255, 255], [24, 28, 34], [100, 108, 120],
                [30, 100, 220], [180, 186, 196], [255, 255, 255],
            )),
            // dark
            ThemeId::NuclearShadow => Some(p(
                [18, 18, 20], [30, 30, 34], [224, 224, 228], [140, 140, 150],
                [74, 163, 255], [64, 64, 72], [255, 255, 255],
            )),
            ThemeId::Custom => None,
        }
    }
}

/// Every colour the UI uses. `tint` is the CRT phosphor colour.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Palette {
    pub background: [u8; 3],
    pub panel: [u8; 3],
    pub text: [u8; 3],
    pub dim_text: [u8; 3],
    pub accent: [u8; 3],
    pub border: [u8; 3],
    pub tint: [u8; 3],
}

impl Default for Palette {
    fn default() -> Self {
        ThemeId::NuclearShadow.builtin().expect("builtin theme")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedPalette {
    pub name: String,
    pub palette: Palette,
}

fn c(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Linear blend of two colours, `t` = 0 gives `a`, 1 gives `b`.
pub fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])]
}

fn luminance(rgb: [u8; 3]) -> f32 {
    (0.2126 * rgb[0] as f32 + 0.7152 * rgb[1] as f32 + 0.0722 * rgb[2] as f32) / 255.0
}

pub fn visuals(p: &Palette) -> Visuals {
    let mut v = if luminance(p.background) < 0.5 {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.override_text_color = Some(c(p.text));
    v.panel_fill = c(p.background);
    v.window_fill = c(p.panel);
    v.extreme_bg_color = c(p.panel);
    v.faint_bg_color = c(mix(p.background, p.panel, 0.5));
    v.hyperlink_color = c(p.accent);
    v.selection.bg_fill = c(mix(p.background, p.accent, 0.45));
    v.selection.stroke = Stroke::new(1.5_f32, c(p.accent));

    v.widgets.noninteractive.bg_fill = c(p.panel);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, c(p.border));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, c(p.dim_text));

    v.widgets.inactive.bg_fill = c(p.panel);
    v.widgets.inactive.weak_bg_fill = c(p.panel);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c(p.border));
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, c(p.text));

    v.widgets.hovered.bg_fill = c(mix(p.panel, p.accent, 0.25));
    v.widgets.hovered.weak_bg_fill = c(mix(p.panel, p.accent, 0.25));
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, c(p.accent));
    v.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, c(p.text));

    v.widgets.active.bg_fill = c(mix(p.panel, p.accent, 0.5));
    v.widgets.active.weak_bg_fill = c(mix(p.panel, p.accent, 0.5));
    v.widgets.active.bg_stroke = Stroke::new(1.5_f32, c(p.accent));
    v.widgets.active.fg_stroke = Stroke::new(2.0_f32, c(p.text));
    v
}

/// The phosphor colour as 0..1 floats, for the CRT shader.
pub fn tint_f32(p: &Palette) -> [f32; 3] {
    [
        p.tint[0] as f32 / 255.0,
        p.tint[1] as f32 / 255.0,
        p.tint[2] as f32 / 255.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_builtins_and_custom_has_none() {
        let built: Vec<_> = ThemeId::ALL.iter().filter_map(|t| t.builtin()).collect();
        assert_eq!(built.len(), 5);
        assert!(ThemeId::Custom.builtin().is_none());
        for i in 0..built.len() {
            for j in (i + 1)..built.len() {
                assert_ne!(built[i], built[j]);
            }
        }
    }

    #[test]
    fn mix_endpoints_and_middle() {
        assert_eq!(mix([0, 0, 0], [200, 100, 50], 0.0), [0, 0, 0]);
        assert_eq!(mix([0, 0, 0], [200, 100, 50], 1.0), [200, 100, 50]);
        assert_eq!(mix([0, 0, 0], [200, 100, 50], 0.5), [100, 50, 25]);
    }

    #[test]
    fn light_and_dark_choose_matching_base_visuals() {
        let dark = visuals(&ThemeId::Capital.builtin().unwrap());
        let light = visuals(&ThemeId::NuclearWinter.builtin().unwrap());
        assert!(dark.dark_mode);
        assert!(!light.dark_mode);
    }

    #[test]
    fn palette_round_trips_through_json() {
        let p = ThemeId::Mojave.builtin().unwrap();
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Palette>(&json).unwrap(), p);
    }
}
