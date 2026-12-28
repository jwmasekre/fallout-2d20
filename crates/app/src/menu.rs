//! The main menu. Plain buttons, so Tab / Shift+Tab, the arrow keys, Space
//! and Enter all work through egui's built-in focus handling.

use eframe::egui;

use crate::scale::px;

use crate::app::Screen;

pub enum MenuAction {
    None,
    Go(Screen),
    Exit,
}

/// The front page.
const MAIN: [(&str, Option<Screen>); 7] = [
    ("new character", Some(Screen::NewCharacter)),
    ("manage characters", Some(Screen::ManageCharacters)),
    ("manage parties", Some(Screen::ManageParties)),
    ("manage players", Some(Screen::ManagePlayers)),
    ("gm tools", Some(Screen::GmTools)),
    ("join a game", Some(Screen::Join)),
    ("exit", None),
];

/// What the GM runs a game with (4.5.0).
const GM: [(&str, Option<Screen>); 9] = [
    ("manage campaign", Some(Screen::Campaign)),
    ("npc codex", Some(Screen::Npcs)),
    ("vehicles", Some(Screen::Vehicles)),
    ("custom items", Some(Screen::Workshop)),
    ("loot tables", Some(Screen::Loot)),
    ("traps and hazards", Some(Screen::Hazards)),
    ("crafting", Some(Screen::Crafting)),
    ("host a game", Some(Screen::Host)),
    ("main menu", Some(Screen::MainMenu)),
];

/// A phone has the player's side only (7.0.0).
const PHONE: [(&str, Option<Screen>); 3] = [
    ("new character", Some(Screen::NewCharacter)),
    ("characters", Some(Screen::ManageCharacters)),
    ("join a game", Some(Screen::Join)),
];

/// A phone's first page, before it has any game data. True when they want to
/// choose the file.
pub fn choose_data(ui: &mut egui::Ui, status: &str) -> bool {
    let mut choose = false;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(px(ui, 40.0));
            ui.label(egui::RichText::new("FALLOUT 2d20").heading().size(px(ui, 44.0)));
            ui.add_space(px(ui, 24.0));
        });
        ui.label("The app needs your game data: the file fallout_2d20.db from your computer.");
        ui.add_space(px(ui, 8.0));
        ui.label("Close the app on the computer first, copy the file to this phone (by cable, or through a cloud folder), then choose it here. The app keeps its own copy, so this is only needed once.");
        ui.add_space(px(ui, 20.0));
        ui.vertical_centered(|ui| {
            choose = ui.add_sized([px(ui, 320.0), px(ui, 52.0)], egui::Button::new("choose fallout_2d20.db")).clicked();
        });
        ui.add_space(px(ui, 20.0));
        ui.label(egui::RichText::new(status).small());
    });
    choose
}

pub fn show(ui: &mut egui::Ui, focus_first: &mut bool, db_status: &str, gm: bool, asked: usize) -> MenuAction {
    let items: &[(&str, Option<Screen>)] = if gm {
        &GM
    } else if crate::platform::phone() {
        &PHONE
    } else {
        &MAIN
    };
    let mut action = MenuAction::None;
    let room = ui.available_height();
    // scrolls when the window is too short for every button
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| ui.vertical_centered(|ui| {
        ui.add_space(((room - px(ui, 520.0)) * 0.5).clamp(8.0, room * 0.10));
        ui.label(egui::RichText::new("FALLOUT 2d20").heading().size(px(ui, 44.0)));
        ui.label(if gm { "gm tools" } else { "character creator" });
        ui.add_space(px(ui, 28.0));
        for (i, (label, target)) in items.iter().enumerate() {
            // items players ask for
            let waiting = asked > 0 && matches!(target, Some(Screen::Workshop | Screen::GmTools));
            let label = if waiting { format!("{label} ({asked} asked for)") } else { label.to_string() };
            let text = egui::RichText::new(label).size(px(ui, 20.0));
            // the way out is inverted, like every back and close button
            let look = match target {
                None | Some(Screen::MainMenu) => crate::widgets::inverted(ui, text),
                _ => egui::Button::new(text),
            };
            let button = ui.add_sized([px(ui, 320.0), px(ui, 46.0)], look);
            if i == 0 && *focus_first && !crate::platform::phone() {
                button.request_focus();
                *focus_first = false;
            }
            if button.clicked() {
                action = match target {
                    Some(screen) => MenuAction::Go(*screen),
                    None => MenuAction::Exit,
                };
            }
            ui.add_space(px(ui, 6.0));
        }
        ui.add_space(px(ui, 24.0));
        ui.label(egui::RichText::new(db_status).small());
    }));
    action
}
