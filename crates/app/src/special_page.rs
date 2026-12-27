//! The SPECIAL assignment page: pick an array (or custom points), assign
//! values, choose the Gifted attributes. All rules live in `fallout_core`.

use eframe::egui;

use crate::scale::px;
use fallout_core::special::{ASSIGN_MIN, GIFTED_PICKS};
use fallout_core::{final_value, Attribute, SpecialMode};
use fallout_db::SpecialRow;

/// The page's state and its rules.
pub use fallout_core::special::{SpecialDraft as SpecialPage, SpecialSaved as Snapshot};

fn mode_label(mode: SpecialMode) -> String {
    match mode.preset() {
        Some(values) => {
            let list: Vec<String> = values.iter().map(|v| v.to_string()).collect();
            format!("{} ({})", mode.label(), list.join(","))
        }
        None => mode.label().to_string(),
    }
}

pub fn show(page: &mut SpecialPage, ui: &mut egui::Ui, info: &[SpecialRow]) {
    ui.heading("special assignment");
    ui.add_space(px(ui, 8.0));

    ui.horizontal_wrapped(|ui| {
        for mode in SpecialMode::ALL {
            let selected = page.assignment.mode() == mode;
            if ui.radio(selected, mode_label(mode)).clicked() && !selected {
                page.assignment.set_mode(mode);
            }
        }
    });
    ui.add_space(px(ui, 6.0));

    if page.assignment.mode() == SpecialMode::Custom {
        ui.label(format!("Points remaining: {}", page.assignment.points_remaining()));
    } else {
        let values: Vec<String> = page
            .assignment
            .remaining_values()
            .iter()
            .map(|v| format!("[{v}]"))
            .collect();
        ui.label(format!("Available: {}", values.join(" ")));
    }
    ui.add_space(px(ui, 6.0));

    for a in Attribute::ALL {
        let row = info.iter().find(|r| r.id == a.id());
        attribute_row(page, ui, a, row);
    }

    if page.has_gifted {
        ui.separator();
        ui.label(egui::RichText::new("gifted: choose two attributes to raise by 1").strong());
        ui.horizontal_wrapped(|ui| {
            for a in Attribute::ALL {
                let mut on = page.gifted.contains(&a);
                let enabled = on || page.gifted.len() < GIFTED_PICKS;
                ui.add_enabled_ui(enabled, |ui| {
                    if ui.checkbox(&mut on, a.name()).changed() {
                        if on {
                            page.gifted.push(a);
                        } else {
                            page.gifted.retain(|x| *x != a);
                        }
                    }
                });
            }
        });
        ui.label(format!("{} of {} chosen", page.gifted.len(), GIFTED_PICKS));
    }

    ui.separator();
    if page.is_complete() {
        ui.label("all values assigned");
    } else if !page.assignment.is_complete() {
        ui.label("assign every attribute to continue");
    } else {
        ui.label("choose both gifted attributes to continue");
    }
}

fn attribute_row(page: &mut SpecialPage, ui: &mut egui::Ui, a: Attribute, row: Option<&SpecialRow>) {
    let limits = page.limits();
    let mods = page.mods();
    let name = row.map(|r| r.name.as_str()).unwrap_or(a.name());
    let description = row.map(|r| r.description.as_str()).unwrap_or("");

    ui.horizontal(|ui| {
        let label = ui.add_sized(
            [130.0, 22.0],
            egui::Label::new(egui::RichText::new(name).strong()).sense(egui::Sense::hover()),
        );
        if !description.is_empty() {
            label.on_hover_text(description);
        }

        let current = page.assignment.value(a);
        if page.assignment.mode() == SpecialMode::Custom {
            let value = current.unwrap_or(0);
            let can_decrease = value > ASSIGN_MIN;
            let can_increase = value < limits.assign_max(a) && page.assignment.points_remaining() > 0;
            if ui.add_enabled(can_decrease, egui::Button::new("-")).clicked() {
                page.assignment.decrease(a);
            }
            ui.label(egui::RichText::new(format!("{value:>2}")).monospace());
            if ui.add_enabled(can_increase, egui::Button::new("+")).clicked() {
                page.assignment.increase(a);
            }
        } else {
            let options = page.assignment.assignable_options(a);
            let mut picked: Option<i32> = None;
            let mut cleared = false;
            let text = current.map(|v| v.to_string()).unwrap_or_else(|| "-".to_string());
            egui::ComboBox::from_id_salt(("special_combo", a.index()))
                .selected_text(text)
                .width(px(ui, 56.0))
                .show_ui(ui, |ui| {
                    if ui.selectable_label(current.is_none(), "-").clicked() {
                        cleared = true;
                    }
                    for v in &options {
                        if ui.selectable_label(current == Some(*v), v.to_string()).clicked() {
                            picked = Some(*v);
                        }
                    }
                });
            if cleared {
                page.assignment.clear(a);
            }
            if let Some(v) = picked {
                let _ = page.assignment.assign(a, v);
            }
        }

        let result = match page.assignment.value(a) {
            Some(v) => {
                let value = final_value(v, a, &limits, &mods);
                format!("-> {} ({:+})", value, value - v)
            }
            None => "-> -".to_string(),
        };
        ui.label(egui::RichText::new(result).monospace());
        ui.label(egui::RichText::new(format!("max {}", limits.final_max(a))).weak());
    });
}

#[cfg(computer)]
#[path = "tui/page_special.rs"]
pub(crate) mod tui;
