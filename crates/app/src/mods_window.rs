//! The mods window opened from a weapon on the sheet: the weapon's slots on
//! the left, and for the chosen slot what is on it and the carried mods that
//! fit it on the right. It only says what the player asked for; the caller
//! writes it. Also the helpers that name and weigh carried mods.

use eframe::egui;

use crate::scale::px;
use fallout_core::{attached_in_slot, carried_for_slot, closed_slots, CarriedMod, CharacterRecord, SlotOptions};
use fallout_db::{ApparelModDetail, ItemDetails, ItemNames};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModAction {
    /// Put a carried mod (the stack picked for `for_id`) on the weapon.
    Attach { mod_id: i64, for_id: Option<i64> },
    /// Take a mod off the weapon and into the inventory.
    Detach(i64),
}

/// Which weapon the window is for and which slot is chosen.
pub struct ModsState {
    pub weapon_index: usize,
    slot: Option<i64>,
}

impl ModsState {
    pub fn new(weapon_index: usize) -> ModsState {
        ModsState { weapon_index, slot: None }
    }
}

pub struct ModsView<'a> {
    pub record: &'a CharacterRecord,
    pub details: &'a ItemDetails,
    pub names: &'a ItemNames,
}

// ---------------------------------------------------------------- naming

pub fn weapon_slot_name(details: &ItemDetails, slot: Option<i64>) -> String {
    match slot {
        Some(id) => details.weapon_slot_names.get(&id).cloned().unwrap_or_else(|| format!("slot {id}")),
        None => "other".to_string(),
    }
}

pub fn apparel_slot_name(details: &ItemDetails, slot: Option<i64>) -> String {
    match slot {
        Some(id) => details.apparel_slot_names.get(&id).cloned().unwrap_or_else(|| format!("slot {id}")),
        None => "other".to_string(),
    }
}

pub fn weapon_mod_name(details: &ItemDetails, mod_id: i64) -> String {
    details.mods.get(&mod_id).map(|m| m.name.clone()).unwrap_or_else(|| format!("mod {mod_id}"))
}

pub fn apparel_mod_name(details: &ItemDetails, mod_id: i64) -> String {
    details.apparel_mods.get(&mod_id).map(|m| m.name.clone()).unwrap_or_else(|| format!("mod {mod_id}"))
}

/// What a weapon mod does, as one line.
pub fn weapon_mod_summary(details: &ItemDetails, mod_id: i64) -> String {
    details.mods.get(&mod_id).map(|m| m.effects.join(", ")).unwrap_or_default()
}

/// What an apparel mod does, as one line: resistances first, then effects.
pub fn apparel_mod_summary(m: &ApparelModDetail) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (value, what) in [(m.phys_dr, "physical"), (m.enrg_dr, "energy"), (m.rads_dr, "radiation")] {
        if value != 0 {
            parts.push(format!("{value:+} {what} DR"));
        }
    }
    parts.extend(m.effects.iter().cloned());
    parts.join(", ")
}

/// "Receiver: Hardened (for 10mm Pistol)"
fn carried_label(slot: String, name: String, for_name: Option<String>) -> String {
    match for_name {
        Some(item) => format!("{slot}: {name} (for {item})"),
        None => format!("{slot}: {name}"),
    }
}

pub fn carried_weapon_label(details: &ItemDetails, names: &ItemNames, m: &CarriedMod) -> String {
    let slot = weapon_slot_name(details, details.mods.get(&m.mod_id).and_then(|d| d.slot));
    let for_name = m.for_id.map(|id| names.weapons.get(&id).cloned().unwrap_or_else(|| format!("weapon {id}")));
    carried_label(slot, weapon_mod_name(details, m.mod_id), for_name)
}

pub fn carried_apparel_label(details: &ItemDetails, names: &ItemNames, m: &CarriedMod) -> String {
    let slot = apparel_slot_name(details, details.apparel_mods.get(&m.mod_id).and_then(|d| d.slot));
    let for_name = m.for_id.map(|id| names.apparel.get(&id).cloned().unwrap_or_else(|| format!("apparel {id}")));
    carried_label(slot, apparel_mod_name(details, m.mod_id), for_name)
}

/// Carried mods for the sheet's inventory: (name, weight, quantity).
pub fn carried_rows(r: &CharacterRecord, details: &ItemDetails, names: &ItemNames) -> Vec<(String, String, String)> {
    let mut rows = Vec::new();
    for m in r.weapon_mods.iter().filter(|m| m.quantity > 0) {
        let weight = details.mods.get(&m.mod_id).map(|d| d.weight).unwrap_or(0);
        rows.push((carried_weapon_label(details, names, m), weight.to_string(), m.quantity.to_string()));
    }
    for m in r.apparel_mods.iter().filter(|m| m.quantity > 0) {
        let weight = details.apparel_mods.get(&m.mod_id).map(|d| d.weight).unwrap_or(0);
        rows.push((carried_apparel_label(details, names, m), weight.to_string(), m.quantity.to_string()));
    }
    rows
}

/// What the carried (unattached) mods weigh.
pub fn carried_weight(r: &CharacterRecord, details: &ItemDetails) -> i64 {
    let weapon: i64 = r
        .weapon_mods
        .iter()
        .map(|m| details.mods.get(&m.mod_id).map(|d| d.weight).unwrap_or(0) * m.quantity as i64)
        .sum();
    let apparel: i64 = r
        .apparel_mods
        .iter()
        .map(|m| details.apparel_mods.get(&m.mod_id).map(|d| d.weight).unwrap_or(0) * m.quantity as i64)
        .sum();
    weapon + apparel
}

// ---------------------------------------------------------------- window

/// A weapon's slots that are closed with the mods it has on now (a Muzzle
/// slot without a barrel that allows it).
pub fn closed_weapon_slots(details: &ItemDetails, weapon_id: i64, attached: &[i64]) -> Vec<i64> {
    let slots: &[SlotOptions] = details.weapon_mod_slots.get(&weapon_id).map(Vec::as_slice).unwrap_or(&[]);
    closed_slots(
        slots,
        attached,
        |m| details.mods.get(&m).map(|d| d.effects.as_slice()).unwrap_or(&[]),
        |s| details.weapon_slot_names.get(&s).cloned(),
    )
}

/// The mods (by name) that open `slot` on this weapon.
pub fn openers(details: &ItemDetails, slots: &[SlotOptions], slot: i64) -> Vec<String> {
    let name = weapon_slot_name(details, Some(slot)).to_lowercase();
    slots
        .iter()
        .flat_map(|s| s.mods.iter())
        .filter_map(|m| details.mods.get(m))
        .filter(|d| {
            d.effects.iter().any(|e| {
                matches!(fallout_core::parse_mod_effect(e), fallout_core::ModEffect::AllowsSlot(n) if n.to_lowercase() == name)
            })
        })
        .map(|d| d.name.clone())
        .collect()
}

/// Returns `true` while the window should stay open.
pub fn show(ctx: &egui::Context, view: &ModsView, state: &mut ModsState, action: &mut Option<ModAction>) -> bool {
    let Some(weapon) = view.record.weapons.get(state.weapon_index) else {
        return false;
    };
    let details = view.details;
    let weapon_name = details
        .weapons
        .get(&weapon.weapon_id)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| format!("weapon {}", weapon.weapon_id));
    let slots: &[SlotOptions] = details.weapon_mod_slots.get(&weapon.weapon_id).map(Vec::as_slice).unwrap_or(&[]);
    let slot_of = |m: i64| details.mods.get(&m).and_then(|d| d.slot);
    // mods on the weapon that none of its slots account for
    let stray: Vec<i64> = weapon
        .mod_ids
        .iter()
        .copied()
        .filter(|m| !slots.iter().any(|s| attached_in_slot(s, &[*m], slot_of).is_some()))
        .collect();
    if state.slot.is_none() {
        state.slot = slots.first().map(|s| s.slot_id);
    }
    let closed = closed_weapon_slots(details, weapon.weapon_id, &weapon.mod_ids);

    // the body scrolls; the window never grows past the screen, so the
    // close button stays in reach
    let screen = ctx.screen_rect().height();
    let body_height = (screen * 0.5).min(crate::scale::px_ctx(ctx, 380.0));
    let mut open = true;
    egui::Window::new(format!("mods: {weapon_name}"))
        .id(egui::Id::new("weapon_mods_window"))
        .collapsible(false)
        .resizable(true)
        .default_width(crate::scale::px_ctx(ctx, 640.0))
        .max_height(screen * 0.8)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            if slots.is_empty() {
                ui.label("this weapon takes no mods");
            }
            let left = px(ui, 220.0).min(ui.available_width() * 0.4);
            egui::ScrollArea::vertical()
                .id_salt("weapon_mods_body")
                .max_height(body_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                // ---- slots
                ui.allocate_ui_with_layout(egui::vec2(left, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_width(left);
                    ui.label(crate::widgets::header(ui, "slots"));
                    for slot in slots {
                        let on = attached_in_slot(slot, &weapon.mod_ids, slot_of)
                            .map(|m| weapon_mod_name(details, m))
                            .unwrap_or_else(|| "-".to_string());
                        let shut = closed.contains(&slot.slot_id);
                        let text = if shut {
                            egui::RichText::new(format!("{}: closed", weapon_slot_name(details, Some(slot.slot_id)))).weak()
                        } else {
                            egui::RichText::new(format!("{}: {on}", weapon_slot_name(details, Some(slot.slot_id))))
                        };
                        if ui.selectable_label(state.slot == Some(slot.slot_id), text).clicked() {
                            state.slot = Some(slot.slot_id);
                        }
                    }
                    if !stray.is_empty() {
                        ui.add_space(px(ui, 6.0));
                        ui.label(egui::RichText::new("other mods on it").weak());
                        for m in &stray {
                            ui.horizontal(|ui| {
                                if ui.small_button("remove").clicked() {
                                    *action = Some(ModAction::Detach(*m));
                                }
                                ui.label(weapon_mod_name(details, *m));
                            });
                        }
                    }
                });
                ui.separator();
                // ---- the chosen slot
                ui.vertical(|ui| {
                    let Some(slot) = slots.iter().find(|s| Some(s.slot_id) == state.slot) else {
                        return;
                    };
                    let shut = closed.contains(&slot.slot_id).then(|| openers(details, slots, slot.slot_id));
                    slot_ui(ui, view, weapon.weapon_id, &weapon.mod_ids, slot, shut, action);
                });
            });
                });
            ui.add_space(px(ui, 6.0));
            if ui.button("close").clicked() {
                open = false;
            }
        });
    open
}

fn slot_ui(
    ui: &mut egui::Ui,
    view: &ModsView,
    weapon_id: i64,
    attached: &[i64],
    slot: &SlotOptions,
    // `Some(mods that open it)` when the slot is closed
    closed: Option<Vec<String>>,
    action: &mut Option<ModAction>,
) {
    let details = view.details;
    let slot_of = |m: i64| details.mods.get(&m).and_then(|d| d.slot);
    ui.label(crate::widgets::header(ui, &weapon_slot_name(details, Some(slot.slot_id))));
    let current = attached_in_slot(slot, attached, slot_of);
    match current {
        Some(m) => {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(weapon_mod_name(details, m)).strong());
                if ui.small_button("remove").clicked() {
                    *action = Some(ModAction::Detach(m));
                }
            });
            let what = weapon_mod_summary(details, m);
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
    let carried = carried_for_slot(slot, weapon_id, &view.record.weapon_mods);
    if carried.is_empty() {
        ui.label(
            egui::RichText::new("no carried mods for this weapon fit this slot; add them from add / remove items, mods")
                .weak(),
        );
    }
    {
        for m in carried {
            ui.horizontal(|ui| {
                let verb = if current.is_some() { "swap in" } else { "attach" };
                if ui.add_enabled(closed.is_none(), egui::Button::new(verb).small()).clicked() {
                    *action = Some(ModAction::Attach { mod_id: m.mod_id, for_id: m.for_id });
                }
                let mut text = weapon_mod_name(details, m.mod_id);
                if m.quantity > 1 {
                    text.push_str(&format!(" x{}", m.quantity));
                }
                ui.label(text);
            });
            let what = weapon_mod_summary(details, m.mod_id);
            if !what.is_empty() {
                ui.label(egui::RichText::new(what).weak());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            effects: vec!["Weighs more".into()],
        };
        assert_eq!(apparel_mod_summary(&m), "+1 energy DR, +3 radiation DR, Weighs more");
    }

    #[test]
    fn carried_labels_name_what_they_are_for() {
        assert_eq!(carried_label("Barrel".into(), "Long".into(), Some("Laser Gun".into())), "Barrel: Long (for Laser Gun)");
        assert_eq!(carried_label("Barrel".into(), "Long".into(), None), "Barrel: Long");
    }
}
