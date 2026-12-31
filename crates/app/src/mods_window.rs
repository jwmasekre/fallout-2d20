//! The mods window opened from a weapon on the sheet: the weapon's slots on
//! the left, and for the chosen slot what is on it and the carried mods that
//! fit it on the right. It only says what the player asked for; the caller
//! writes it. Also the helpers that name and weigh carried mods.

use eframe::egui;

use crate::scale::px;
use crate::wireframe::{self, slug, Drawing};
use fallout_core::{attached_in_slot, carried_for_slot, CarriedMod, CharacterRecord, SlotOptions};
use fallout_db::{ItemDetails, ItemNames, ModKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModAction {
    /// Put a carried mod (the stack picked for `for_id`) on the weapon.
    Attach { mod_id: i64, for_id: Option<i64> },
    /// Take a mod off the weapon and into the inventory.
    Detach(i64),
}

/// Which weapon or piece of apparel the window is for, and which slot is chosen.
pub struct ModsState {
    pub kind: ModKind,
    /// Index into the record's weapons or apparel.
    pub index: usize,
    slot: Option<i64>,
    shelf: wireframe::Shelf,
    /// The list, though there's a drawing.
    as_list: bool,
    /// The slot under the pointer, whose part is lit.
    lit: Option<i64>,
}

impl ModsState {
    pub fn new(kind: ModKind, index: usize) -> ModsState {
        ModsState { kind, index, slot: None, shelf: wireframe::Shelf::default(), as_list: false, lit: None }
    }
}

pub struct ModsView<'a> {
    pub record: &'a CharacterRecord,
    pub details: &'a ItemDetails,
    pub names: &'a ItemNames,
}

// ---------------------------------------------------------------- naming

pub use fallout_db::rows::{
    closed_weapon_slots, openers, weapon_mod_summary, apparel_mod_name, apparel_mod_summary, apparel_mods_tooltip, apparel_slot_name, carried_apparel_label, carried_rows, carried_weapon_label, loose_weight as carried_weight, weapon_mod_name, weapon_slot_name,
};

// ---------------------------------------------------------------- window

/// Names and effects of a weapon mod or an apparel mod.
fn slot_name(details: &ItemDetails, kind: ModKind, slot: Option<i64>) -> String {
    match kind {
        ModKind::Weapon => weapon_slot_name(details, slot),
        ModKind::Apparel => apparel_slot_name(details, slot),
    }
}

fn mod_name(details: &ItemDetails, kind: ModKind, mod_id: i64) -> String {
    match kind {
        ModKind::Weapon => weapon_mod_name(details, mod_id),
        ModKind::Apparel => apparel_mod_name(details, mod_id),
    }
}

fn mod_summary(details: &ItemDetails, kind: ModKind, mod_id: i64) -> String {
    match kind {
        ModKind::Weapon => weapon_mod_summary(details, mod_id),
        ModKind::Apparel => details.apparel_mods.get(&mod_id).map(apparel_mod_summary).unwrap_or_default(),
    }
}

fn mod_slot(details: &ItemDetails, kind: ModKind, mod_id: i64) -> Option<i64> {
    match kind {
        ModKind::Weapon => details.mods.get(&mod_id).and_then(|d| d.slot),
        ModKind::Apparel => details.apparel_mods.get(&mod_id).and_then(|d| d.slot),
    }
}

/// The item the window is open on.
struct Target<'a> {
    kind: ModKind,
    item_id: i64,
    name: String,
    attached: &'a [i64],
    slots: &'a [SlotOptions],
    carried: &'a [CarriedMod],
    /// Slots closed right now (weapons only).
    closed: Vec<i64>,
}

fn target<'a>(view: &ModsView<'a>, state: &ModsState) -> Option<Target<'a>> {
    let d = view.details;
    match state.kind {
        ModKind::Weapon => {
            let w = view.record.weapons.get(state.index)?;
            Some(Target {
                kind: ModKind::Weapon,
                item_id: w.weapon_id,
                name: d.weapons.get(&w.weapon_id).map(|x| x.name.clone()).unwrap_or_else(|| format!("weapon {}", w.weapon_id)),
                attached: &w.mod_ids,
                slots: d.weapon_mod_slots.get(&w.weapon_id).map(Vec::as_slice).unwrap_or(&[]),
                carried: &view.record.weapon_mods,
                closed: closed_weapon_slots(d, w.weapon_id, &w.mod_ids),
            })
        }
        ModKind::Apparel => {
            let a = view.record.apparel.get(state.index)?;
            Some(Target {
                kind: ModKind::Apparel,
                item_id: a.apparel_id,
                name: view.names.apparel.get(&a.apparel_id).cloned().unwrap_or_else(|| format!("apparel {}", a.apparel_id)),
                attached: &a.mod_ids,
                slots: d.apparel_mod_slots.get(&a.apparel_id).map(Vec::as_slice).unwrap_or(&[]),
                carried: &view.record.apparel_mods,
                closed: Vec::new(),
            })
        }
    }
}

/// Returns `true` while the window should stay open.
pub fn show(ctx: &egui::Context, view: &ModsView, state: &mut ModsState, action: &mut Option<ModAction>) -> bool {
    let Some(t) = target(view, state) else {
        return false;
    };
    let details = view.details;
    let slot_of = |m: i64| mod_slot(details, t.kind, m);
    // mods on the item that none of its slots account for
    let stray: Vec<i64> = t
        .attached
        .iter()
        .copied()
        .filter(|m| !t.slots.iter().any(|s| attached_in_slot(s, &[*m], slot_of).is_some()))
        .collect();
    if state.slot.is_none() {
        state.slot = t.slots.first().map(|s| s.slot_id);
    }

    state.shelf.find(t.kind, &t.name, ctx.input(|i| i.time));
    if state.shelf.own.is_some() {
        // their own file: seen soon after it's saved
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
    let drawn = state.shelf.drawing.is_some() && !t.slots.is_empty() && !state.as_list;

    // the body scrolls; the window never grows past the screen, so the
    // close button stays in reach
    let screen = ctx.screen_rect().height();
    let body_height = if drawn { screen * 0.7 } else { (screen * 0.5).min(crate::scale::px_ctx(ctx, 380.0)) };
    let mut open = true;
    egui::Window::new(format!("mods: {}", t.name))
        .id(egui::Id::new(if drawn { "item_mods_drawing" } else { "item_mods_window" }))
        .collapsible(false)
        .resizable(true)
        .default_width(crate::layout::window_width(ctx, if drawn { 860.0 } else { 640.0 }))
        .max_height(screen * if drawn { 0.95 } else { 0.8 })
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            if t.slots.is_empty() {
                ui.label("this takes no mods");
            }
            let left = px(ui, 220.0).min(ui.available_width() * 0.4);
            egui::ScrollArea::vertical()
                .id_salt("item_mods_body")
                .max_height(body_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if let Some(drawing) = state.shelf.drawing.as_ref().filter(|_| drawn) {
                        drawing_ui(ui, details, &t, drawing, &mut state.lit, action);
                        stray_ui(ui, details, t.kind, &stray, action);
                        return;
                    }
                    ui.horizontal_top(|ui| {
                        // ---- slots
                        ui.allocate_ui_with_layout(egui::vec2(left, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                            ui.set_width(left);
                            ui.label(crate::widgets::header(ui, "slots"));
                            for slot in t.slots {
                                let on = attached_in_slot(slot, t.attached, slot_of)
                                    .map(|m| mod_name(details, t.kind, m))
                                    .unwrap_or_else(|| "-".to_string());
                                let name = slot_name(details, t.kind, Some(slot.slot_id));
                                let text = if t.closed.contains(&slot.slot_id) {
                                    egui::RichText::new(format!("{name}: closed")).weak()
                                } else {
                                    egui::RichText::new(format!("{name}: {on}"))
                                };
                                if ui.selectable_label(state.slot == Some(slot.slot_id), text).clicked() {
                                    state.slot = Some(slot.slot_id);
                                }
                            }
                            stray_ui(ui, details, t.kind, &stray, action);
                        });
                        ui.separator();
                        // ---- the chosen slot
                        ui.vertical(|ui| {
                            let Some(slot) = t.slots.iter().find(|s| Some(s.slot_id) == state.slot) else {
                                return;
                            };
                            let shut = (t.kind == ModKind::Weapon && t.closed.contains(&slot.slot_id))
                                .then(|| openers(details, t.slots, slot.slot_id));
                            slot_ui(ui, details, &t, slot, shut, action);
                        });
                    });
                });
            ui.add_space(px(ui, 6.0));
            own_file_ui(ui, details, &t, &state.shelf);
            ui.horizontal(|ui| {
                if ui.add(crate::widgets::inverted(ui, "close")).clicked() {
                    open = false;
                }
                if state.shelf.drawing.is_some() && !t.slots.is_empty() {
                    let other = if drawn { "as a list" } else { "as a drawing" };
                    if ui.button(other).clicked() {
                        state.as_list = drawn;
                    }
                }
            });
        });
    open
}

/// Mods on the item that none of its slots account for.
fn stray_ui(ui: &mut egui::Ui, details: &ItemDetails, kind: ModKind, stray: &[i64], action: &mut Option<ModAction>) {
    if stray.is_empty() {
        return;
    }
    ui.add_space(px(ui, 6.0));
    ui.label(egui::RichText::new("other mods on it").weak());
    for m in stray {
        ui.horizontal(|ui| {
            if ui.small_button("remove").clicked() {
                *action = Some(ModAction::Detach(*m));
            }
            ui.label(mod_name(details, kind, *m));
        });
    }
}

/// For whoever is making a drawing: what's wrong with their file.
fn own_file_ui(ui: &mut egui::Ui, details: &ItemDetails, t: &Target, shelf: &wireframe::Shelf) {
    let Some(file) = shelf.own.as_ref().and_then(|p| p.file_name()) else { return };
    let file = file.to_string_lossy();
    if let Some(e) = &shelf.error {
        ui.colored_label(egui::Color32::from_rgb(255, 190, 80), format!("your {file} can't be used: {e}"));
        return;
    }
    let Some(d) = &shelf.drawing else { return };
    let missing: Vec<String> =
        t.slots.iter().map(|s| slug(&slot_name(details, t.kind, Some(s.slot_id)))).filter(|s| !d.has(s)).map(|s| format!("slot-{s}")).collect();
    let text = if missing.is_empty() { format!("your own {file}") } else { format!("your own {file}; nothing in it is named {}", missing.join(", ")) };
    ui.label(egui::RichText::new(text).weak());
}

/// The item as a drawing, with a dropdown for each slot above and below it and
/// a line from there to the slot's part. Where there's no room for that, the
/// parts have numbers and the dropdowns are listed underneath.
fn drawing_ui(ui: &mut egui::Ui, details: &ItemDetails, t: &Target, drawing: &Drawing, lit: &mut Option<i64>, action: &mut Option<ModAction>) {
    let slugs: Vec<String> = t.slots.iter().map(|s| slug(&slot_name(details, t.kind, Some(s.slot_id)))).collect();
    let (above, below) = drawing.sides(&slugs);
    let columns = above.len().max(below.len()).max(1);
    let gap = px(ui, 12.0);
    let width = ui.available_width();
    let cell = ((width - gap * (columns - 1) as f32) / columns as f32).min(px(ui, 260.0));
    let roomy = cell >= px(ui, 150.0);
    let mut boxes: Vec<Option<egui::Rect>> = vec![None; t.slots.len()];
    let row = |ui: &mut egui::Ui, which: &[usize], boxes: &mut Vec<Option<egui::Rect>>, action: &mut Option<ModAction>| {
        // each the same width, spread over the whole of the window
        let each = width / which.len().max(1) as f32;
        let top = ui.cursor().min;
        let mut bottom = top.y;
        for (k, i) in which.iter().enumerate() {
            let left = top.x + each * k as f32 + (each - cell) / 2.0;
            let place = egui::Rect::from_min_size(egui::pos2(left, top.y), egui::vec2(cell, f32::INFINITY));
            let shown = ui.scope_builder(egui::UiBuilder::new().id_salt(("mod_slot", *i)).max_rect(place), |ui| slot_box(ui, details, t, &t.slots[*i], None, action));
            let rect = shown.response.rect;
            boxes[*i] = Some(rect);
            bottom = bottom.max(rect.bottom());
        }
        ui.advance_cursor_after_rect(egui::Rect::from_min_max(top, egui::pos2(top.x + width, bottom)));
    };

    if roomy {
        row(ui, &above, &mut boxes, action);
        ui.add_space(px(ui, 24.0));
    }
    let most = (ui.ctx().screen_rect().height() * 0.4).min(px(ui, 320.0));
    let size = wireframe::size(drawing, width, most);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let placed = drawing.fit(rect.shrink(px(ui, 4.0)));
    if roomy {
        ui.add_space(px(ui, 24.0));
        row(ui, &below, &mut boxes, action);
    } else {
        for (n, i) in above.iter().chain(&below).enumerate() {
            ui.add_space(px(ui, 6.0));
            boxes[*i] = Some(ui.scope(|ui| slot_box(ui, details, t, &t.slots[*i], Some(n + 1), action)).response.rect);
        }
    }

    // ---- what the pointer is on, for this frame's drawing
    let pointer = ui.ctx().pointer_latest_pos().filter(|_| !ui.ctx().memory(|m| m.any_popup_open()));
    if !ui.ctx().memory(|m| m.any_popup_open()) {
        let on = pointer.and_then(|p| {
            let part = || response.hovered().then(|| placed.part_at(&slugs, p)).flatten();
            boxes.iter().position(|b| b.is_some_and(|b| b.contains(p))).or_else(part)
        });
        *lit = on.map(|i| t.slots[i].slot_id);
    }
    let lit = t.slots.iter().position(|s| Some(s.slot_id) == *lit);

    // ---- the drawing and its lines, in the theme's colors
    let (color, accent, dim) = (ui.visuals().text_color(), ui.visuals().hyperlink_color, ui.visuals().weak_text_color());
    let painter = ui.painter();
    placed.paint(painter, color, accent, lit.map(|i| slugs[i].as_str()));
    let dot = px(ui, 4.0);
    for (n, i) in above.iter().chain(&below).enumerate() {
        let Some(at) = placed.anchor(&slugs[*i]) else { continue };
        let on = lit == Some(*i);
        let color = if on { accent } else { dim };
        let stroke = egui::Stroke::new(if on { 2.0 } else { 1.0 }, color);
        if !roomy {
            let font = egui::TextStyle::Small.resolve(ui.style());
            let r = font.size * 0.8;
            painter.circle(at, r, ui.visuals().window_fill, egui::Stroke::new(1.0, color));
            painter.text(at, egui::Align2::CENTER_CENTER, (n + 1).to_string(), font, ui.visuals().text_color());
            continue;
        }
        if let Some(b) = boxes[*i] {
            // straight out of the box, then across to the part
            let (from, turn) = if n < above.len() {
                (b.center_bottom(), rect.top() - px(ui, 12.0))
            } else {
                (b.center_top(), rect.bottom() + px(ui, 12.0))
            };
            painter.add(egui::Shape::line(vec![from, egui::pos2(from.x, turn), at], stroke));
        }
        // filled in when there's a mod on
        let has = attached_in_slot(&t.slots[*i], t.attached, |m| mod_slot(details, t.kind, m)).is_some();
        painter.circle(at, dot, if has { color } else { ui.visuals().window_fill }, stroke);
    }
}

/// A slot with its dropdown: what's on, and what the inventory has for it.
fn slot_box(ui: &mut egui::Ui, details: &ItemDetails, t: &Target, slot: &SlotOptions, number: Option<usize>, action: &mut Option<ModAction>) {
    let name = slot_name(details, t.kind, Some(slot.slot_id));
    ui.label(egui::RichText::new(number.map_or(name.clone(), |n| format!("{n}. {name}"))).strong());
    let current = attached_in_slot(slot, t.attached, |m| mod_slot(details, t.kind, m));
    let carried = carried_for_slot(slot, t.item_id, t.carried);
    let closed = t.kind == ModKind::Weapon && t.closed.contains(&slot.slot_id);
    let shown = current.map_or_else(|| "none".to_string(), |m| mod_name(details, t.kind, m));
    let width = ui.available_width();
    let hint = |r: egui::Response, m: i64| {
        let what = mod_summary(details, t.kind, m);
        if what.is_empty() { r } else { r.on_hover_text(what) }
    };
    // a closed slot can still be emptied
    ui.add_enabled_ui(!closed || current.is_some(), |ui| {
        egui::ComboBox::from_id_salt(("mod_choice", slot.slot_id)).width(width).truncate().selected_text(shown).show_ui(ui, |ui| {
            if ui.selectable_label(current.is_none(), "none").clicked() {
                *action = current.map(ModAction::Detach);
            }
            if let Some(m) = current {
                let _ = hint(ui.selectable_label(true, mod_name(details, t.kind, m)), m);
            }
            for m in carried.iter().filter(|_| !closed) {
                let mut text = mod_name(details, t.kind, m.mod_id);
                if m.quantity > 1 {
                    text.push_str(&format!(" x{}", m.quantity));
                }
                if hint(ui.selectable_label(false, text), m.mod_id).clicked() {
                    *action = Some(ModAction::Attach { mod_id: m.mod_id, for_id: m.for_id });
                }
            }
            if carried.is_empty() {
                ui.weak("nothing in the inventory fits");
            }
        });
    });
    let below = if closed {
        format!("closed: needs {} on first", openers(details, t.slots, slot.slot_id).join(" or "))
    } else {
        current.map(|m| mod_summary(details, t.kind, m)).unwrap_or_default()
    };
    if !below.is_empty() {
        ui.add(egui::Label::new(egui::RichText::new(below).weak()).wrap());
    }
}

fn slot_ui(
    ui: &mut egui::Ui,
    details: &ItemDetails,
    t: &Target,
    slot: &SlotOptions,
    // `Some(mods that open it)` when the slot is closed
    closed: Option<Vec<String>>,
    action: &mut Option<ModAction>,
) {
    let slot_of = |m: i64| mod_slot(details, t.kind, m);
    ui.label(crate::widgets::header(ui, &slot_name(details, t.kind, Some(slot.slot_id))));
    let current = attached_in_slot(slot, t.attached, slot_of);
    match current {
        Some(m) => {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(mod_name(details, t.kind, m)).strong());
                if ui.small_button("remove").clicked() {
                    *action = Some(ModAction::Detach(m));
                }
            });
            let what = mod_summary(details, t.kind, m);
            if !what.is_empty() {
                ui.label(egui::RichText::new(what).weak());
            }
        }
        None => {
            ui.label("nothing in this slot");
        }
    }
    if let Some(openers) = &closed {
        ui.add_space(px(ui, 4.0));
        ui.colored_label(
            egui::Color32::from_rgb(255, 190, 80),
            format!("closed: needs {} on first", openers.join(" or ")),
        );
    }
    ui.add_space(px(ui, 6.0));
    ui.label(egui::RichText::new("in the inventory").strong());
    let carried = carried_for_slot(slot, t.item_id, t.carried);
    if carried.is_empty() {
        ui.label(
            egui::RichText::new("no carried mods for this item fit this slot; add them from add / remove items, mods")
                .weak(),
        );
    }
    for m in carried {
        ui.horizontal(|ui| {
            let verb = if current.is_some() { "swap in" } else { "attach" };
            if ui.add_enabled(closed.is_none(), egui::Button::new(verb).small()).clicked() {
                *action = Some(ModAction::Attach { mod_id: m.mod_id, for_id: m.for_id });
            }
            let mut text = mod_name(details, t.kind, m.mod_id);
            if m.quantity > 1 {
                text.push_str(&format!(" x{}", m.quantity));
            }
            ui.label(text);
        });
        let what = mod_summary(details, t.kind, m.mod_id);
        if !what.is_empty() {
            ui.label(egui::RichText::new(what).weak());
        }
    }
}

#[cfg(computer)]
#[path = "tui/page_mods.rs"]
pub(crate) mod tui;

#[cfg(test)]
mod tests {
    use super::*;

    /// The window has its final size once it stops asking to be drawn again.
    #[test]
    fn the_drawing_window_settles() {
        let slots = |ids: std::ops::RangeInclusive<i64>| ids.map(|slot_id| SlotOptions { slot_id, mods: Vec::new() }).collect::<Vec<_>>();
        let mut details = ItemDetails::default();
        let mut fits = slots(1..=6);
        for (id, slot, effect) in [(1, 1, "+1CD Dam"), (41, 3, "Lose Inaccurate")] {
            fits[slot - 1].mods.push(id);
            let effects = vec![effect.to_string()];
            details.mods.insert(id, fallout_db::ModDetail { id, name: format!("mod {id}"), prefix: String::new(), slot: Some(slot as i64), weight: 0, effects });
        }
        details.weapon_mod_slots.insert(2, fits);
        for (id, name) in ["Receiver", "Barrel", "Grip", "Magazine", "Sights", "Muzzle"].iter().enumerate() {
            details.weapon_slot_names.insert(id as i64 + 1, name.to_string());
        }
        details.weapons.insert(2, fallout_db::WeaponDetail { name: "10mm Pistol".into(), ..Default::default() });
        let names = ItemNames::default();
        let mut record = CharacterRecord::new("a".into(), "b".into(), "c".into(), 1);
        record.weapons.push(fallout_core::WeaponItem { weapon_id: 2, mod_ids: vec![1, 41], ..Default::default() });
        let view = ModsView { record: &record, details: &details, names: &names };
        for size in [egui::vec2(1500.0, 1000.0), egui::vec2(1500.0, 700.0), egui::vec2(400.0, 844.0)] {
            let ctx = egui::Context::default();
            let mut state = ModsState::new(ModKind::Weapon, 0);
            let mut frame = |time: f64| {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), time: Some(time), ..Default::default() };
                let out = ctx.run(input, |ctx| assert!(show(ctx, &view, &mut state, &mut None)));
                let rect = ctx.memory(|m| m.area_rect(egui::Id::new("item_mods_drawing"))).unwrap();
                (rect, out.viewport_output[&egui::ViewportId::ROOT].repaint_delay.is_zero())
            };
            let mut shown = frame(0.0);
            let mut n = 1.0;
            while shown.1 && n < 60.0 {
                shown = frame(n / 60.0);
                n += 1.0;
            }
            let later = (0..5).map(|k| frame(2.0 + f64::from(k)).0).last().unwrap();
            assert!((later.size() - shown.0.size()).length() < 1.0, "{size:?}: {:?} after {n} frames, then {later:?}", shown.0);
        }
    }
    use fallout_db::ApparelModDetail;

    #[test]
    fn apparel_summaries_lead_with_resistances() {
        let m = ApparelModDetail {
            id: 1,
            name: "Lead Lined".into(),
            slot: Some(3),
            weight: 1,
            phys_dr: 0,
            enrg_dr: 1,
            rads_dr: 3,
            health: 2,
            effects: vec!["Weighs more".into()],
        };
        assert_eq!(apparel_mod_summary(&m), "+1 energy DR, +3 radiation DR, +2 health, Weighs more");
    }
}
