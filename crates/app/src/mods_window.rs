//! The mods window opened from a weapon on the sheet: the weapon's slots on
//! the left, and for the chosen slot what is on it and the carried mods that
//! fit it on the right. It only says what the player asked for; the caller
//! writes it. Also the helpers that name and weigh carried mods.

use eframe::egui;

use crate::scale::px;
use fallout_core::{attached_in_slot, carried_for_slot, closed_slots, CarriedMod, CharacterRecord, SlotOptions};
use fallout_db::{ApparelModDetail, ItemDetails, ItemNames, ModKind};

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
}

impl ModsState {
    pub fn new(kind: ModKind, index: usize) -> ModsState {
        ModsState { kind, index, slot: None }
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
    for (value, what) in [(m.phys_dr, "physical DR"), (m.enrg_dr, "energy DR"), (m.rads_dr, "radiation DR"), (m.health, "health")] {
        if value != 0 {
            parts.push(format!("{value:+} {what}"));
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

/// What carried mods and mods on apparel weigh (mods on weapons are counted
/// with the weapon).
pub fn carried_weight(r: &CharacterRecord, details: &ItemDetails) -> i64 {
    let on_apparel: i64 = r
        .apparel
        .iter()
        .flat_map(|a| a.mod_ids.iter())
        .map(|m| details.apparel_mods.get(m).map(|d| d.weight).unwrap_or(0))
        .sum();
    on_apparel + carried_only_weight(r, details)
}

fn carried_only_weight(r: &CharacterRecord, details: &ItemDetails) -> i64 {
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

    // the body scrolls; the window never grows past the screen, so the
    // close button stays in reach
    let screen = ctx.screen_rect().height();
    let body_height = (screen * 0.5).min(crate::scale::px_ctx(ctx, 380.0));
    let mut open = true;
    egui::Window::new(format!("mods: {}", t.name))
        .id(egui::Id::new("item_mods_window"))
        .collapsible(false)
        .resizable(true)
        .default_width(crate::layout::window_width(ctx, 640.0))
        .max_height(screen * 0.8)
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
                            if !stray.is_empty() {
                                ui.add_space(px(ui, 6.0));
                                ui.label(egui::RichText::new("other mods on it").weak());
                                for m in &stray {
                                    ui.horizontal(|ui| {
                                        if ui.small_button("remove").clicked() {
                                            *action = Some(ModAction::Detach(*m));
                                        }
                                        ui.label(mod_name(details, t.kind, *m));
                                    });
                                }
                            }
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
            if ui.add(crate::widgets::inverted(ui, "close")).clicked() {
                open = false;
            }
        });
    open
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

/// Hover text for an owned piece of apparel: each mod and what it does.
pub fn apparel_mods_tooltip(details: &ItemDetails, mod_ids: &[i64]) -> String {
    mod_ids
        .iter()
        .map(|m| {
            let slot = apparel_slot_name(details, details.apparel_mods.get(m).and_then(|d| d.slot));
            let what = details.apparel_mods.get(m).map(apparel_mod_summary).unwrap_or_default();
            if what.is_empty() {
                format!("{slot}: {}", apparel_mod_name(details, *m))
            } else {
                format!("{slot}: {} ({what})", apparel_mod_name(details, *m))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(not(target_os = "android"))]
#[path = "tui/page_mods.rs"]
pub(crate) mod tui;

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
            health: 2,
            effects: vec!["Weighs more".into()],
        };
        assert_eq!(apparel_mod_summary(&m), "+1 energy DR, +3 radiation DR, +2 health, Weighs more");
    }

    #[test]
    fn carried_labels_name_what_they_are_for() {
        assert_eq!(carried_label("Barrel".into(), "Long".into(), Some("Laser Gun".into())), "Barrel: Long (for Laser Gun)");
        assert_eq!(carried_label("Barrel".into(), "Long".into(), None), "Barrel: Long");
    }
}
