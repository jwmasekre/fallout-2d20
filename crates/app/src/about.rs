use eframe::egui;

use crate::scale::px;

/// A small pop-up. The text is a placeholder until you fill it in.
pub fn show(ctx: &egui::Context, open: &mut bool) {
    let shown = egui::Window::new("about")
        .open(open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.heading("fallout_2d20");
            ui.label(format!("version {}", env!("CARGO_PKG_VERSION")));
            ui.add_space(px(ui, 8.0));
            ui.label("A character creator and manager for the 2d20 Fallout tabletop RPG.");
            ui.label("overall design by josh, work by claude");
        });
    crate::widgets::invert_close(ctx, shown.as_ref());
}
