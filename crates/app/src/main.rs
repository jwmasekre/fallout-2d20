// a windowed app: no console window behind it in release builds (debug
// builds keep the console for messages)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
mod background_page;
mod app;
mod campaign_page;
mod clinic_window;
mod conditions_window;
mod crafting_page;
mod convert;
mod creation;
mod files;
mod gear_windows;
mod crt;
mod items_window;
mod layout;
mod levelup_flow;
mod loot_page;
mod manage_page;
mod menu;
mod mods_window;
mod automatron;
mod dice_window;
mod encounter_page;
mod encounter_tables_page;
mod extended_page;
mod lan_page;
mod npc_builder;
mod party_roster;
mod npc_page;
mod options_panel;
mod owners_page;
mod perk_page;
mod books;
mod hints;
mod rules_page;
mod scale;
mod scavenging_page;
mod faction_page;
mod settlement_page;
mod review_page;
mod settings;
mod sheet_page;
mod settings_ui;
mod skills_page;
mod special_page;
mod store_page;
mod stats_page;
mod table_editor;
mod theme;
mod topbar;
mod trade_ui;
mod tui;
mod garage_page;
mod junk_ui;
mod gambling_page;
mod hazards_page;
mod travel_page;
mod vehicles_page;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result {
    // the terminal version (2.7.0)
    if std::env::args().skip(1).any(|a| a == tui::FLAG) {
        if let Err(e) = tui::run() {
            eprintln!("fallout_2d20: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let native_titlebar = settings::Settings::load().native_titlebar;
    let options = eframe::NativeOptions {
        // 4:3, ideal 1366x1024, minimum 800x600
        viewport: egui::ViewportBuilder::default()
            .with_title("fallout_2d20")
            // the app draws its own title bar unless the setting says otherwise
            .with_decorations(native_titlebar)
            .with_inner_size([1366.0, 1024.0])
            .with_min_inner_size([800.0, 600.0]),
        ..Default::default()
    };
    // crates/app/assets/icon.png, when there is one (see build.rs)
    #[cfg(app_icon)]
    let options = match eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon.png"))) {
        Ok(icon) => eframe::NativeOptions { viewport: options.viewport.with_icon(icon), ..options },
        Err(_) => options,
    };
    eframe::run_native(
        "fallout_2d20",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
