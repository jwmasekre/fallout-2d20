//! The settings window and the custom palette editor.

use eframe::egui;

use crate::scale::px;

use crate::crt::CrtParams;
use crate::settings::Settings;
use crate::theme::{NamedPalette, ThemeId};

/// What they asked for that the settings can't do by themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wants {
    Nothing,
    /// (Re)connect to the database.
    Connect,
    /// A phone: choose other game data, or save a copy of it.
    OtherData,
    SaveData,
    Palette,
    About,
}

/// A phone's settings that a computer has elsewhere: the top bar has no room
/// for the theme, and paths mean nothing there.
fn phone_ui(ui: &mut egui::Ui, settings: &mut Settings, db_status: &str) -> Wants {
    let mut wants = Wants::Nothing;
    ui.horizontal_wrapped(|ui| {
        ui.label("theme");
        let mut chosen = settings.theme;
        egui::ComboBox::from_id_salt("phone_theme").selected_text(chosen.label()).show_ui(ui, |ui| {
            for theme in ThemeId::ALL {
                ui.selectable_value(&mut chosen, theme, theme.label());
            }
        });
        settings.select_theme(chosen);
        if settings.theme == ThemeId::Custom && ui.button("edit palette").clicked() {
            wants = Wants::Palette;
        }
    });
    ui.checkbox(&mut settings.crt_enabled, "crt effect (uses more battery)");
    ui.separator();
    if !crate::platform::web() {
        phone_data_ui(ui, db_status, &mut wants);
    }
    if ui.button("about").clicked() {
        wants = Wants::About;
    }
    wants
}

fn phone_data_ui(ui: &mut egui::Ui, db_status: &str, wants: &mut Wants) {
    ui.label("game data");
    ui.weak(db_status);
    ui.horizontal_wrapped(|ui| {
        if ui.button("save a copy...").clicked() {
            *wants = Wants::SaveData;
        }
        if ui.button("replace it...").clicked() {
            *wants = Wants::OtherData;
        }
    });
    ui.separator();
}

/// The font on a phone, which has no paths to type (7.3.3).
fn phone_font_ui(ui: &mut egui::Ui, settings: &mut Settings) {
    let own = settings.font_path.trim();
    let name = std::path::Path::new(own).file_name().map(|n| n.to_string_lossy().into_owned());
    ui.label(name.unwrap_or_else(|| "the built-in font".into()));
    ui.horizontal_wrapped(|ui| {
        if ui.button("choose a font...").clicked() {
            crate::files::ask_file("font", "choose a font", &crate::files::FONT, &settings.font_path);
        }
        if ui.add_enabled(!settings.font_path.is_empty(), egui::Button::new("use built in")).clicked() {
            settings.font_path.clear();
        }
    });
}

pub fn show(
    ctx: &egui::Context,
    open: &mut bool,
    settings: &mut Settings,
    db_status: &str,
    crt_status: &str,
    font_note: Option<&str>,
) -> Wants {
    let mut wants = Wants::Nothing;
    let phone = crate::platform::phone();
    let shown = egui::Window::new("settings")
        // (its size is remembered under the id: a new one for a new size)
        .id(egui::Id::new("settings 8.26"))
        .open(open)
        .default_width(crate::layout::window_width(ctx, 460.0))
        .default_height(588.0)
        .vscroll(true)
        .show(ctx, |ui| {
            if phone {
                wants = phone_ui(ui, settings, db_status);
            } else if !crate::platform::web() {
                egui::CollapsingHeader::new("paths").default_open(true).show(ui, |ui| {
                    ui.label("database file");
                    ui.text_edit_singleline(&mut settings.db_path);
                    ui.horizontal(|ui| {
                        if ui.button("browse...").clicked() {
                            if let Some(path) = crate::files::pick_file("choose the database", &crate::files::DATABASE, &settings.db_path) {
                                settings.db_path = path;
                            }
                        }
                        if ui.button("connect").clicked() {
                            wants = Wants::Connect;
                        }
                        ui.label(db_status);
                    });
                    ui.add_space(px(ui, 6.0));
                    ui.label("font file (empty = built in)");
                    ui.text_edit_singleline(&mut settings.font_path);
                    ui.horizontal(|ui| {
                        if ui.button("browse...").clicked() {
                            if let Some(path) = crate::files::pick_file("choose a font", &crate::files::FONT, &settings.font_path) {
                                settings.font_path = path;
                            }
                        }
                        if ui.button("use built in").clicked() {
                            settings.font_path.clear();
                        }
                    });
                });
            }

            egui::CollapsingHeader::new("font")
                .default_open(true)
                .show(ui, |ui| {
                    if phone && !crate::platform::web() {
                        phone_font_ui(ui, settings);
                    }
                    if let Some(note) = font_note {
                        ui.colored_label(egui::Color32::from_rgb(255, 190, 80), note);
                    }
                    slider(ui, egui::Slider::new(&mut settings.font_size, 10.0..=32.0).text("size"));
                    slider(ui, egui::Slider::new(&mut settings.letter_spacing, -10.0..=40.0).step_by(1.0).suffix("%").text("letter spacing"))
                        .on_hover_text("room between the letters, for a font that's packed too tightly (or too loosely); 0 is the font's own");
                });

            egui::CollapsingHeader::new("rules")
                .default_open(true)
                .show(ui, |ui| {
                    ui.checkbox(&mut settings.rule_hints, "rule hints (character sheet and weapons)")
                        .on_hover_text("hover a number for the rule behind it, click to open it in the rules (F1)");
                });

            if !crate::platform::player_only() || crate::platform::web() {
                egui::CollapsingHeader::new("sourcebook PDFs").show(ui, |ui| {
                    crate::books::settings_ui(ui, &mut settings.books);
                });
            }

            egui::CollapsingHeader::new("crt shader")
                .default_open(!phone)
                .show(ui, |ui| {
                    let c = &mut settings.crt;
                    let part = |ui: &mut egui::Ui, label: &str, value: &mut f32, max: f32| {
                        slider(ui, egui::Slider::new(value, 0.0..=max).text(label));
                    };
                    part(ui, "screen distortion", &mut c.distortion, 0.5);
                    part(ui, "scanline strength", &mut c.scanline_strength, 1.0);
                    part(ui, "vignette size", &mut c.vignette_size, 1.0);
                    part(ui, "vignette strength", &mut c.vignette_strength, 1.0);
                    part(ui, "roll speed", &mut c.roll_speed, 1.0);
                    part(ui, "tint strength", &mut c.tint_strength, 1.0);
                    part(ui, "chromatic aberration", &mut c.chromatic_aberration, 1.0);
                    if ui.button("reset crt").clicked() {
                        *c = CrtParams::default();
                    }
                    ui.label(format!("shader: {crt_status}"));
                });
        });
    crate::widgets::invert_close(ctx, shown.as_ref());
    wants
}

/// Color pickers for the custom theme, plus named palettes to save and load.
pub fn palette_window(ctx: &egui::Context, open: &mut bool, settings: &mut Settings, name: &mut String) {
    let shown = egui::Window::new("custom palette")
        .open(open)
        .default_width(crate::layout::window_width(ctx, 340.0))
        .show(ctx, |ui| {
            let mut p = settings.custom_palette;
            let mut changed = false;
            {
                let mut row = |ui: &mut egui::Ui, label: &str, value: &mut [u8; 3]| {
                    ui.horizontal(|ui| {
                        changed |= ui.color_edit_button_srgb(value).changed();
                        ui.label(label);
                    });
                };
                row(ui, "background", &mut p.background);
                row(ui, "panel", &mut p.panel);
                row(ui, "text", &mut p.text);
                row(ui, "dim text", &mut p.dim_text);
                row(ui, "accent", &mut p.accent);
                row(ui, "border", &mut p.border);
                row(ui, "crt phosphor tint", &mut p.tint);
            }
            if changed {
                settings.custom_palette = p;
                settings.custom_defined = true;
                settings.theme = ThemeId::Custom;
            }

            ui.separator();
            ui.horizontal(|ui| {
                ui.text_edit_singleline(name);
                if ui.button("save as").clicked() && !name.trim().is_empty() {
                    let wanted = name.trim().to_string();
                    let palette = settings.custom_palette;
                    if let Some(existing) = settings.saved_palettes.iter_mut().find(|n| n.name == wanted) {
                        existing.palette = palette;
                    } else {
                        settings.saved_palettes.push(NamedPalette { name: wanted, palette });
                    }
                }
            });

            let mut load: Option<usize> = None;
            let mut delete: Option<usize> = None;
            for (i, saved) in settings.saved_palettes.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(&saved.name);
                    if ui.button("load").clicked() {
                        load = Some(i);
                    }
                    if ui.button("delete").clicked() {
                        delete = Some(i);
                    }
                });
            }
            if let Some(i) = load {
                settings.custom_palette = settings.saved_palettes[i].palette;
                settings.custom_defined = true;
                settings.theme = ThemeId::Custom;
            }
            if let Some(i) = delete {
                settings.saved_palettes.remove(i);
            }
        });
    crate::widgets::invert_close(ctx, shown.as_ref());
}

/// A slider with a line to slide along: the theme's own is the color of the
/// window it's on (8.26.0).
fn slider(ui: &mut egui::Ui, slider: egui::Slider) -> egui::Response {
    ui.scope(|ui| {
        let line = ui.visuals().widgets.inactive.bg_stroke.color;
        ui.visuals_mut().widgets.inactive.bg_fill = line;
        ui.spacing_mut().slider_rail_height = px(ui, 4.0);
        // the part up to the handle stands out
        ui.add(slider.trailing_fill(true))
    })
    .inner
}
