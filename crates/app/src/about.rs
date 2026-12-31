use eframe::egui;

use crate::scale::px;

/// A small pop-up. `more` goes at the end.
pub fn show(ctx: &egui::Context, open: &mut bool, more: impl FnOnce(&mut egui::Ui)) {
    let shown = egui::Window::new("about")
        // (its size is remembered under the id: a new one for a new size)
        .id(egui::Id::new("about 8.26"))
        .default_width(408.0)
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
            more(ui);
        });
    crate::widgets::invert_close(ctx, shown.as_ref());
}
