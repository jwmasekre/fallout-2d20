//! The campaign builder (7.4.0): writing a campaign for the main program's
//! parties, in the same database.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod campaigns_page;
mod cast_page;
mod export_page;
mod fight;
mod levels_page;
mod map_page;
mod open;
mod outline_page;
mod parts;
mod play_page;

use eframe::egui;

fn main() -> eframe::Result {
    let native_titlebar = fallout_app::settings::Settings::load().native_titlebar;
    let viewport = egui::ViewportBuilder::default()
        .with_title("fallout_2d20 campaign builder")
        .with_decorations(native_titlebar)
        .with_inner_size([1366.0, 1024.0])
        .with_min_inner_size([800.0, 600.0]);
    let options = eframe::NativeOptions { viewport: fallout_app::with_icon(viewport), ..Default::default() };
    eframe::run_native("fallout_campaign", options, Box::new(|_| Ok(Box::new(app::BuilderApp::new()))))
}
