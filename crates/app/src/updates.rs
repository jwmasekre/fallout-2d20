//! "8.0.3 is available" (8.0.2): looks once when the app starts, unless
//! that's turned off, and when asked to in the about window.

use std::sync::{Arc, Mutex};

use eframe::egui;
use fallout_net::app_version;
use fallout_net::updates::{release, Release};
use tokio::runtime::Runtime;

use crate::scale::px;

#[derive(Debug, Clone, Default)]
enum Found {
    #[default]
    Nothing,
    Looking,
    Release(Release),
    Failed(String),
}

#[derive(Default)]
pub struct Updates {
    found: Arc<Mutex<Found>>,
    started: bool,
    /// "not now" was clicked.
    hidden: bool,
}

/// How the name of this device's file ends.
fn file_end() -> &'static str {
    if crate::platform::phone() {
        "-android.apk"
    } else if cfg!(windows) {
        "-windows-update.zip"
    } else {
        // there's none to download: the page says what's new
        "-linux-update.zip"
    }
}

pub fn open(ui: &egui::Ui, url: &str) {
    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
}

impl Updates {
    /// Call every frame.
    pub fn keep(&mut self, ctx: &egui::Context, runtime: &Runtime, on: bool) {
        if !std::mem::replace(&mut self.started, true) && on {
            self.look(ctx, runtime);
        }
    }

    fn look(&mut self, ctx: &egui::Context, runtime: &Runtime) {
        *self.found.lock().unwrap_or_else(|e| e.into_inner()) = Found::Looking;
        self.hidden = false;
        let (found, ctx) = (self.found.clone(), ctx.clone());
        runtime.spawn(async move {
            let answer = release(None).await;
            *found.lock().unwrap_or_else(|e| e.into_inner()) = match answer {
                Ok(r) => Found::Release(r),
                Err(e) => Found::Failed(e),
            };
            ctx.request_repaint();
        });
    }

    fn found(&self) -> Found {
        self.found.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Above the menu, when there's a newer version. Not being able to look
    /// isn't worth a word there.
    pub fn notice(&mut self, ui: &mut egui::Ui) {
        match self.found() {
            Found::Release(r) if !self.hidden && r.newer_than(app_version()) => {
                release_ui(ui, &r);
                if ui.button("not now").clicked() {
                    self.hidden = true;
                }
                ui.separator();
            }
            _ => {}
        }
    }

    /// In the about window.
    pub fn about(&mut self, ui: &mut egui::Ui, runtime: &Runtime, on: &mut bool) {
        ui.separator();
        let found = self.found();
        let looking = matches!(found, Found::Looking);
        if ui.add_enabled(!looking, egui::Button::new("check for updates")).clicked() {
            self.look(ui.ctx(), runtime);
        }
        match &found {
            Found::Nothing => {}
            Found::Looking => {
                ui.label("looking...");
            }
            Found::Release(r) if r.newer_than(app_version()) => release_ui(ui, r),
            Found::Release(_) => {
                ui.label("this is the newest version");
            }
            Found::Failed(e) => {
                ui.label(format!("could not check: {e}"));
            }
        }
        ui.checkbox(on, "check when the app starts").on_hover_text("asks GitHub which version is the newest");
    }
}

fn release_ui(ui: &mut egui::Ui, r: &Release) {
    let file = r.file(file_end());
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(format!("version {} is available", r.version)).strong());
        ui.label(format!("(you have {})", app_version()));
        if let Some(url) = file {
            if ui.button("download").clicked() {
                open(ui, url);
            }
        }
        if ui.button(if file.is_some() { "what's new" } else { "open its page" }).clicked() {
            open(ui, &r.page);
        }
    });
    let how = if crate::platform::phone() {
        "open the downloaded file to install it: your characters stay"
    } else if file.is_some() {
        "close the app and unzip it into the app's folder: it has no database in it, so your characters stay"
    } else {
        "keep your own fallout_2d20.db when you replace the app: your characters are in it"
    };
    ui.weak(how);
    ui.weak("a GM and their players all need the same version to play on the LAN");
    ui.add_space(px(ui, 4.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn published(version: &str) -> Found {
        let at = format!("https://github.com/jwmasekre/fallout-2d20/releases/download/v{version}/new{}", file_end());
        Found::Release(Release::read(&format!(r#"{{"tag_name": "v{version}", "assets": [{{"name": "new{}", "browser_download_url": "{at}"}}]}}"#, file_end())).unwrap())
    }

    /// Draws the notice: its texts, and the addresses it opened.
    fn draw(ctx: &egui::Context, updates: &mut Updates, events: Vec<egui::Event>) -> (Vec<(String, egui::Pos2)>, Vec<String>) {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))), events, ..Default::default() };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| updates.notice(ui));
        });
        let texts = out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect().center())),
            _ => None,
        });
        let opened = out.platform_output.commands.iter().filter_map(|c| match c {
            egui::OutputCommand::OpenUrl(o) => Some(o.url.clone()),
            _ => None,
        });
        (texts.collect(), opened.collect())
    }

    #[test]
    fn only_a_newer_version_shows() {
        let (ctx, mut updates) = (egui::Context::default(), Updates::default());
        for quiet in [Found::Nothing, Found::Looking, Found::Failed("x".into()), published(app_version()), published("1.0.0")] {
            *updates.found.lock().unwrap() = quiet;
            assert!(draw(&ctx, &mut updates, vec![]).0.is_empty());
        }
        *updates.found.lock().unwrap() = published("999.0.1");
        let mut click = |label: &str| {
            draw(&ctx, &mut updates, vec![]);
            let (texts, _) = draw(&ctx, &mut updates, vec![]);
            let pos = texts.iter().find(|(t, _)| t == label).unwrap_or_else(|| panic!("no {label:?} in {texts:?}")).1;
            let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            draw(&ctx, &mut updates, vec![egui::Event::PointerMoved(pos)]);
            draw(&ctx, &mut updates, vec![button(true)]);
            draw(&ctx, &mut updates, vec![button(false)]).1
        };
        click("version 999.0.1 is available");
        assert!(click("download")[0].ends_with(&format!("/download/v999.0.1/new{}", file_end())));
        assert_eq!(click("what's new"), ["https://github.com/jwmasekre/fallout-2d20/releases/tag/v999.0.1"]);
        assert!(click("not now").is_empty());
        assert!(draw(&ctx, &mut updates, vec![]).0.is_empty());
    }
}
