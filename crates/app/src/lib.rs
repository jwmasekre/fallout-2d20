//! The egui front end. A library, so that the program (`main.rs`) and the
//! Android app (`android.rs`) can both start it.

#[cfg(target_os = "android")]
mod android;
mod about;
mod background_page;
mod app;
mod campaign_page;
mod clinic_window;
mod conditions_window;
mod crafting_page;
mod convert;
mod creation;
pub mod files;
mod font;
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
mod platform;
pub mod books;
mod hints;
mod rules_page;
pub mod scale;
mod scavenging_page;
mod faction_page;
mod settlement_page;
mod review_page;
pub mod settings;
pub mod shell;
mod sheet_page;
pub mod settings_ui;
mod skills_page;
mod special_page;
mod store_page;
mod stats_page;
mod table_editor;
pub mod theme;
pub mod topbar;
mod trade_ui;
#[cfg(not(target_os = "android"))]
mod tui;
mod garage_page;
mod junk_ui;
mod gambling_page;
mod hazards_page;
mod travel_page;
mod vehicles_page;
pub mod widgets;

#[cfg(not(target_os = "android"))]
use eframe::egui;

/// crates/app/assets/icon.png, when there is one (see build.rs)
#[cfg(not(target_os = "android"))]
pub fn with_icon(viewport: egui::ViewportBuilder) -> egui::ViewportBuilder {
    #[cfg(app_icon)]
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon.png"))) {
        return viewport.with_icon(icon);
    }
    viewport
}

/// Starts the app on a computer.
#[cfg(not(target_os = "android"))]
pub fn run() -> eframe::Result {
    // the terminal version (2.7.0)
    if std::env::args().skip(1).any(|a| a == tui::FLAG) {
        if let Err(e) = tui::run() {
            eprintln!("fallout_2d20: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let native_titlebar = settings::Settings::load().native_titlebar;
    let phone = platform::phone();
    let options = eframe::NativeOptions {
        // 4:3, ideal 1366x1024, minimum 800x600
        viewport: egui::ViewportBuilder::default()
            .with_title("fallout_2d20")
            // the app draws its own title bar unless the setting says otherwise
            .with_decorations(native_titlebar)
            .with_inner_size(if phone { [412.0, 860.0] } else { [1366.0, 1024.0] })
            .with_min_inner_size(if phone { [320.0, 320.0] } else { [800.0, 600.0] }),
        ..Default::default()
    };
    let options = eframe::NativeOptions { viewport: with_icon(options.viewport), ..options };
    eframe::run_native(
        "fallout_2d20",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
