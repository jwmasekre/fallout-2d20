//! Specific junk (5.3.0): the sheet's junk section, and saying what generic
//! junk is.

use std::collections::BTreeMap;

use eframe::egui;
use fallout_core::crafting::split_misc;
use fallout_core::junk::{self, Known, Material};
use fallout_core::{CharacterRecord, Rng};

use crate::hints::hint;
use crate::scale::px;
use crate::sheet_page::{stepper, SheetAction};
use crate::table_editor::search_menu;
use crate::widgets::header;

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
pub(crate) const RARITY: [&str; 3] = ["common", "uncommon", "rare"];

/// "4 common, 1 rare", or nothing.
pub(crate) fn generic_text(r: &CharacterRecord) -> Option<String> {
    let list: Vec<String> = RARITY.iter().enumerate().map(|(i, n)| (r.generic_junk(i), n)).filter(|(n, _)| *n > 0).map(|(n, name)| format!("{n} {name}")).collect();
    (!list.is_empty()).then(|| list.join(", "))
}

/// The junk section of the sheet, when the party plays with specific junk.
pub(crate) fn section(ui: &mut egui::Ui, r: &CharacterRecord, note: Option<&str>) -> Option<SheetAction> {
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        hint(ui.label(header(ui, "junk")), &["junk_find", "salvage", "luck_junk"]);
        if ui.button("craft").on_hover_text("what they can make with these").clicked() {
            action = Some(SheetAction::Craft);
        }
        let list: Vec<(String, Material)> = Material::all().map(|m| (format!("{} ({})", m.name(), RARITY[m.rarity()]), m)).collect();
        let key = egui::Id::new("sheet_add_material");
        let mut find: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
        if let Some(m) = search_menu(ui, "add material", &mut find, &list) {
            action = Some(SheetAction::Material(m, 1));
        }
        ui.data_mut(|d| d.insert_temp(key, find));
    });
    for (slot, label) in RARITY.iter().enumerate() {
        let here: Vec<(&Material, &u32)> = r.materials.iter().filter(|(m, _)| m.rarity() == slot).collect();
        let spare = r.generic_junk(slot);
        if here.is_empty() && spare == 0 {
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            hint(ui.label(format!("{label}:")), &[["mat_common", "mat_uncommon", "mat_rare"][slot]]);
            for (m, n) in here {
                // keeps a name with its buttons when the line wraps
                let wide = px(ui, 78.0) + crate::widgets::char_width(ui) * (m.name().len() + 3) as f32;
                if ui.available_size_before_wrap().x < wide {
                    ui.end_row();
                }
                let mut delta = None;
                stepper(ui, i64::from(*n), None, &mut delta);
                ui.label(m.name()).on_hover_text(format!("{} cap{}, {} lbs. for 10", m.cost(), if m.cost() == 1 { "" } else { "s" }, m.tenths()));
                ui.add_space(px(ui, 8.0));
                if let Some(d) = delta {
                    action = Some(SheetAction::Material(*m, d));
                }
            }
            if spare > 0 {
                let mut delta = None;
                stepper(ui, i64::from(spare), None, &mut delta);
                ui.colored_label(WARN, "generic");
                if let Some(d) = delta {
                    // the total goes with it
                    action = Some(SheetAction::Junk(slot, d));
                }
            }
        });
    }
    if let Some(text) = generic_text(r) {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(WARN, format!("{text} generic: say what it is before using it"));
            if ui.button("sort it out").clicked() {
                action = Some(SheetAction::SortJunk);
            }
        });
    }
    // junk items among their other things
    let items: Vec<(usize, String, u32)> = r.misc.iter().enumerate().map(|(i, m)| (i, split_misc(m))).filter(|(_, (n, _))| junk::is_junk_item(n)).map(|(i, (name, n))| (i, name, n)).collect();
    if !items.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label("break down").on_hover_text("at a workbench, 10 minutes each (INT + Repair, difficulty 0)");
            for (at, name, n) in items {
                let name = junk::item_name(&name).unwrap_or_default().to_string();
                let ways = junk::parts(&name);
                let label = if n > 1 { format!("{name} x{n}") } else { name.clone() };
                if let [way] = ways.as_slice() {
                    if ui.small_button(label).on_hover_text(way.text()).clicked() {
                        action = Some(SheetAction::BreakDown(at, 0));
                    }
                } else {
                    ui.menu_button(label, |ui| {
                        for (way_no, way) in ways.iter().enumerate() {
                            if ui.button(way.text()).clicked() {
                                action = Some(SheetAction::BreakDown(at, way_no));
                                ui.close_menu();
                            }
                        }
                    });
                }
            }
        });
    }
    if let Some(note) = note {
        ui.weak(note);
    }
    action
}

/// Saying what someone's generic junk is.
pub(crate) struct SortJunk {
    amounts: BTreeMap<Material, u32>,
    rng: Rng,
}

pub(crate) enum Sorted {
    Not,
    Later,
    Is(Known),
}

impl SortJunk {
    pub(crate) fn new() -> SortJunk {
        SortJunk { amounts: BTreeMap::new(), rng: Rng::from_time() }
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context, r: &CharacterRecord) -> Sorted {
        let mut out = Sorted::Not;
        let screen = ctx.screen_rect();
        egui::Window::new(format!("what is {}'s junk?", r.name))
            .id(egui::Id::new("sort_junk"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                let width = px(ui, 660.0).min(screen.width() - px(ui, 60.0));
                ui.set_width(width);
                ui.label("The campaign uses specific junk. Say what the generic junk is made of: what you leave stays generic, and can't be used yet.");
                ui.add_space(px(ui, 4.0));
                egui::ScrollArea::vertical().max_height((screen.height() - px(ui, 260.0)).max(px(ui, 160.0))).show(ui, |ui| {
                    for (slot, label) in RARITY.iter().enumerate() {
                        let spare = r.generic_junk(slot);
                        if spare == 0 {
                            continue;
                        }
                        let given = junk::known(&self.amounts, slot);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(header(ui, label));
                            ui.label(format!("{} of {spare} left", spare.saturating_sub(given)));
                            if ui.add_enabled(given < spare, egui::Button::new("the rest at random").small()).clicked() {
                                for (m, n) in junk::guess(&mut self.rng, slot, spare - given) {
                                    *self.amounts.entry(m).or_insert(0) += n;
                                }
                            }
                            if ui.add_enabled(given > 0, egui::Button::new("clear").small()).clicked() {
                                self.amounts.retain(|m, _| m.rarity() != slot);
                            }
                        });
                        let columns = ((width / px(ui, 210.0)) as usize).clamp(1, 4);
                        egui::Grid::new(("sort_junk", slot)).num_columns(columns).spacing([px(ui, 14.0), px(ui, 3.0)]).show(ui, |ui| {
                            for (i, m) in Material::of(slot).enumerate() {
                                let now = self.amounts.get(&m).copied().unwrap_or(0);
                                let mut to = now;
                                let most = now + spare.saturating_sub(given);
                                ui.horizontal(|ui| {
                                    if ui.small_button("-").clicked() {
                                        to = to.saturating_sub(1);
                                    }
                                    ui.add(egui::DragValue::new(&mut to).range(0..=most));
                                    if ui.small_button("+").clicked() {
                                        to = (to + 1).min(most);
                                    }
                                    ui.label(m.name());
                                });
                                if to != now {
                                    self.amounts.insert(m, to);
                                }
                                if (i + 1) % columns == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                        ui.add_space(px(ui, 6.0));
                    }
                });
                self.amounts.retain(|_, n| *n > 0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.amounts.is_empty(), egui::Button::new("that's what it is")).clicked() {
                        out = Sorted::Is(self.amounts.clone());
                    }
                    if ui.add(crate::widgets::inverted(ui, "later")).clicked() {
                        out = Sorted::Later;
                    }
                });
            });
        out
    }
}
