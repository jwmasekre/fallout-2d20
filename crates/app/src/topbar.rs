//! The bar across the top: theme, CRT toggle, settings, about.

use eframe::egui;

use crate::settings::Settings;
use crate::theme::ThemeId;

/// Which of the pop-up windows are open.
#[derive(Debug, Default)]
pub struct TopbarState {
    pub settings_open: bool,
    pub dice_open: bool,
    pub about_open: bool,
    pub palette_open: bool,
}

/// Radio buttons need roughly this much room; below it the theme picker
/// becomes a dropdown.
const RADIO_MIN_WIDTH: f32 = 780.0; // layout pixels, scaled with the font

/// The app's own title bar: drag to move, double-click to maximize, and the
/// minimize / maximize / close buttons.
pub fn titlebar(ctx: &egui::Context, title: &str) {
    egui::TopBottomPanel::top("titlebar").show(ctx, |ui| {
        let rect = ui.max_rect();
        let drag = ui.interact(rect, ui.id().with("drag"), egui::Sense::click_and_drag());
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if drag.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(title).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(crate::widgets::inverted(ui, "x")).on_hover_text("close").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                let (label, hint) = if maximized { ("[-]", "restore") } else { ("[]", "maximize") };
                if ui.button(label).on_hover_text(hint).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                if ui.button("_").on_hover_text("minimize").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            });
        });
    });
}

/// A phone's bar: the theme and the rest are in the settings.
fn phone(ctx: &egui::Context, settings: &mut Settings, state: &mut TopbarState) {
    egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new("rules").selected(settings.rules_open)).clicked() {
                settings.rules_open = !settings.rules_open;
            }
            for (label, open) in [("dice", &mut state.dice_open), ("settings", &mut state.settings_open)] {
                if ui.add(egui::Button::new(label).selected(*open)).clicked() {
                    *open = !*open;
                }
            }
        });
    });
}

/// The theme, the CRT effect and the title bar.
pub fn look(ui: &mut egui::Ui, settings: &mut Settings, palette_open: &mut bool) {
    ui.label("theme:");
    let mut chosen = settings.theme;
    if ui.available_width() >= crate::scale::px(ui, RADIO_MIN_WIDTH) {
        for theme in ThemeId::ALL {
            if theme == ThemeId::Custom {
                // the label is a button that opens the palette editor
                ui.radio_value(&mut chosen, ThemeId::Custom, "");
                if ui.button("custom").clicked() {
                    chosen = ThemeId::Custom;
                    *palette_open = true;
                }
            } else {
                ui.radio_value(&mut chosen, theme, theme.label());
            }
        }
    } else {
        egui::ComboBox::from_id_salt("theme_combo")
            .selected_text(settings.theme.label())
            .show_ui(ui, |ui| {
                for theme in ThemeId::ALL {
                    ui.selectable_value(&mut chosen, theme, theme.label());
                }
            });
        if settings.theme == ThemeId::Custom && ui.button("edit palette").clicked() {
            *palette_open = true;
        }
    }
    settings.select_theme(chosen);

    ui.separator();
    ui.checkbox(&mut settings.crt_enabled, "crt");
    if crate::platform::web() {
        return;
    }
    ui.checkbox(&mut settings.native_titlebar, "title bar")
        .on_hover_text("system title bar: on, the operating system draws the title bar and window edges");
}

/// `codes`: the hosted parties with their join codes.
pub fn show(ctx: &egui::Context, settings: &mut Settings, state: &mut TopbarState, codes: &[(String, String)]) {
    if crate::platform::phone() {
        return phone(ctx, settings, state);
    }
    if !settings.native_titlebar && !crate::platform::web() {
        titlebar(ctx, "FALLOUT 2d20");
    }
    egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            look(ui, settings, &mut state.palette_open);
            ui.separator();
            if ui
                .add(egui::Button::new("rules").selected(settings.rules_open))
                .on_hover_text("the rules cheat sheet (F1)")
                .clicked()
            {
                settings.rules_open = !settings.rules_open;
            }
            if ui.add(egui::Button::new("dice").selected(state.dice_open)).on_hover_text("roll dice (F2)").clicked() {
                state.dice_open = !state.dice_open;
            }
            if ui.button("settings").clicked() {
                state.settings_open = !state.settings_open;
            }
            if ui.button("about").clicked() {
                state.about_open = !state.about_open;
            }
            if !codes.is_empty() {
                ui.separator();
            }
            for (party, code) in codes {
                let text = if codes.len() == 1 { format!("join code {code}") } else { format!("{party}: {code}") };
                ui.label(egui::RichText::new(text).strong()).on_hover_text(format!("players join {party} with this code"));
            }
        });
    });
}
