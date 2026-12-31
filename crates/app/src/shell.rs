//! What every program of this workspace shares around its pages (7.4.0): the
//! connection to the database, the style, the window's size and the CRT pass.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eframe::egui;

use crate::crt;
use crate::scale::px;
use crate::settings::Settings;
use crate::theme;

pub enum DbState {
    Missing(PathBuf),
    NeedsMigration(PathBuf),
    Ready(fallout_db::Db),
    Failed(String),
}

impl DbState {
    pub fn describe(&self) -> String {
        match self {
            DbState::Missing(p) => format!("database not found: {}", p.display()),
            DbState::NeedsMigration(p) => format!("database needs updating: {}", p.display()),
            DbState::Ready(_) => "database ready".to_string(),
            DbState::Failed(msg) => format!("database problem: {msg}"),
        }
    }
}

pub fn connect_db(runtime: &tokio::runtime::Runtime, path: PathBuf) -> DbState {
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
pub fn migrate_db(runtime: &tokio::runtime::Runtime, path: PathBuf) -> DbState {
    if let Err(e) = fallout_db::backup(&path) {
        return DbState::Failed(format!("could not back up {}: {e}", path.display()));
    }
    match runtime.block_on(fallout_db::Db::open_and_migrate(&path)) {
        Ok(db) => DbState::Ready(db),
        Err(e) => DbState::Failed(e.to_string()),
    }
}

/// The question before a database is updated: `Some(true)` for "update".
pub fn migration_window(ctx: &egui::Context, path: &Path, note: Option<&str>) -> Option<bool> {
    let mut choice: Option<bool> = None;
    egui::Window::new("database needs updating")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_max_width(px(ui, 520.0).min(ui.ctx().screen_rect().width() - px(ui, 40.0)));
            ui.label(format!("{} was made by an older version.", path.display()));
            ui.label("Updating adds what this version needs; your characters and custom entries stay. A backup copy is saved next to it first.");
            if let Some(note) = note {
                ui.label(note);
            }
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
    choice
}

/// Pointer positions go through the screen distortion before egui sees them,
/// so clicks land on what is drawn under the cursor.
pub fn aim(raw_input: &mut egui::RawInput, settings: &Settings) {
    // the rules window is not drawn through the shader
    if raw_input.viewport_id != egui::ViewportId::ROOT {
        return;
    }
    let k = settings.crt.distortion;
    if !settings.crt_enabled || k == 0.0 {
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

/// What has been applied to the window so far.
pub struct Shell {
    crt_gl: Arc<Mutex<crt::GlState>>,
    applied_palette: Option<theme::Palette>,
    /// The font file and the letter spacing.
    applied_font: Option<(String, f32)>,
    applied_font_size: Option<f32>,
    applied_native_titlebar: Option<bool>,
    /// Set once the window has been checked against the monitor.
    window_fitted: bool,
    away: bool,
    /// Why their font isn't the one showing.
    pub font_note: Option<String>,
}

impl Default for Shell {
    fn default() -> Shell {
        Shell {
            crt_gl: Arc::new(Mutex::new(crt::GlState::Uninit)),
            applied_palette: None,
            applied_font: None,
            applied_font_size: None,
            applied_native_titlebar: None,
            window_fitted: false,
            away: false,
            font_note: None,
        }
    }
}

impl Shell {
    pub fn crt_status(&self) -> String {
        crt::status(&self.crt_gl)
    }

    /// True once each time they come back from another window. The other
    /// program may have changed things meanwhile.
    pub fn came_back(&mut self, ctx: &egui::Context) -> bool {
        let away = !ctx.input(|i| i.viewport().focused.unwrap_or(true));
        std::mem::replace(&mut self.away, away) && !away
    }

    /// Another file can have the same name.
    pub fn read_font_again(&mut self) {
        self.applied_font = None;
    }

    pub fn apply_style(&mut self, ctx: &egui::Context, settings: &Settings) {
        let palette = settings.active_palette();
        if self.applied_palette != Some(palette) {
            ctx.set_visuals(theme::visuals(&palette));
            self.applied_palette = Some(palette);
        }
        let font = (settings.font_path.clone(), settings.letter_spacing);
        if self.applied_font.as_ref() != Some(&font) {
            self.font_note = apply_font_file(ctx, &font.0, font.1);
            self.applied_font = Some(font);
            // new fonts reset the text styles' sizes
            self.applied_font_size = None;
        }
        if self.applied_native_titlebar != Some(settings.native_titlebar) {
            // the window was created with the saved choice; only a change needs a command
            if self.applied_native_titlebar.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(settings.native_titlebar));
            }
            self.applied_native_titlebar = Some(settings.native_titlebar);
        }
        if self.applied_font_size != Some(settings.font_size) {
            apply_text_sizes(ctx, settings.font_size);
            self.applied_font_size = Some(settings.font_size);
        }
        crate::scale::fit_dropdowns(ctx);
    }

    /// On a scaled display the 1366x1024 starting size can be bigger than the
    /// screen (1080p at 150% is 1280x720 points). Shrink it once to fit.
    pub fn fit_window(&mut self, ctx: &egui::Context) {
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
    pub fn draw_crt(&self, ctx: &egui::Context, settings: &Settings) {
        if !settings.crt_enabled {
            return;
        }
        let palette = settings.active_palette();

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
            params: settings.crt,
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
        if settings.crt.roll_speed > 0.0 {
            ctx.request_repaint();
        }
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
