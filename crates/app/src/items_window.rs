//! The add/remove windows opened from the sheet: one for weapons (sorted by
//! the skill they use) and one for everything else, with a tab per kind.
//! They only say what the player asked for; the caller writes it.

use std::collections::HashMap;

use eframe::egui;

use crate::books::source;
use crate::scale::px;
use fallout_core::{CharacterRecord, Skill};
use fallout_db::{ItemDetails, ItemNames, ModKind, StackKind};

use crate::mods_window::{
    apparel_mod_name, apparel_mod_summary, apparel_slot_name, carried_apparel_label, carried_weapon_label,
    weapon_mod_name, weapon_mod_summary, weapon_slot_name,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemAction {
    AddWeapon(i64),
    RemoveWeapon(usize),
    AddApparel(i64),
    RemoveApparel(usize),
    AddModule(i64),
    RemoveModule(usize),
    /// New total quantity (0 removes the item).
    SetStack(StackKind, i64, u32),
    AddMisc(String),
    RemoveMisc(usize),
    /// New quantity of a carried mod picked for an item (0 removes it).
    SetCarriedMod(ModKind, i64, Option<i64>, u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Ammo,
    Apparel,
    Consumables,
    Modules,
    Gear,
    Mods,
    Misc,
}

impl Tab {
    const ALL: [Tab; 7] = [Tab::Ammo, Tab::Apparel, Tab::Consumables, Tab::Modules, Tab::Gear, Tab::Mods, Tab::Misc];

    fn label(self) -> &'static str {
        match self {
            Tab::Ammo => "ammo",
            Tab::Apparel => "apparel",
            Tab::Consumables => "consumables",
            Tab::Modules => "modules",
            Tab::Gear => "gear",
            Tab::Mods => "mods",
            Tab::Misc => "misc",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Weapons,
    Items,
}

/// What is typed or selected in the open window.
pub struct ItemsState {
    pub mode: Mode,
    tab: Tab,
    filter: String,
    misc_text: String,
    /// On the mods tab: the item whose slots are shown.
    mod_target: Option<(ModKind, i64)>,
}

impl ItemsState {
    pub fn new(mode: Mode) -> ItemsState {
        ItemsState {
            mode,
            tab: Tab::Ammo,
            filter: String::new(),
            misc_text: String::new(),
            mod_target: None,
        }
    }
}

pub struct ItemsView<'a> {
    pub record: &'a CharacterRecord,
    pub names: &'a ItemNames,
    pub details: &'a ItemDetails,
}

/// Every item of a kind, sorted by name, narrowed by the filter text.
fn catalog(map: &HashMap<i64, String>, filter: &str) -> Vec<(i64, String)> {
    let needle = filter.trim().to_lowercase();
    let mut rows: Vec<(i64, String)> = map
        .iter()
        .filter(|(_, name)| needle.is_empty() || name.to_lowercase().contains(&needle))
        .map(|(id, name)| (*id, name.clone()))
        .collect();
    rows.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then(a.0.cmp(&b.0)));
    rows
}

fn filter_box(ui: &mut egui::Ui, filter: &mut String) {
    ui.horizontal(|ui| {
        ui.label("search");
        ui.add(egui::TextEdit::singleline(filter).desired_width(px(ui, 240.0)));
    });
}

fn name_of(map: &HashMap<i64, String>, id: i64) -> String {
    map.get(&id).cloned().unwrap_or_else(|| format!("item {id}"))
}

/// Returns `true` while the window should stay open.
pub fn show(ctx: &egui::Context, view: &ItemsView, state: &mut ItemsState, action: &mut Option<ItemAction>) -> bool {
    let mut open = true;
    let title = match state.mode {
        Mode::Weapons => "add / remove weapons",
        Mode::Items => "add / remove items",
    };
    egui::Window::new(title)
        .collapsible(false)
        .resizable(true)
        .default_size([crate::scale::px_ctx(ctx, 640.0), crate::scale::px_ctx(ctx, 520.0)])
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            match state.mode {
                Mode::Weapons => weapons_ui(ui, view, state, action),
                Mode::Items => items_ui(ui, view, state, action),
            }
            ui.add_space(px(ui, 6.0));
            if ui.button("close").clicked() {
                open = false;
            }
        });
    open
}

fn weapons_ui(ui: &mut egui::Ui, view: &ItemsView, state: &mut ItemsState, action: &mut Option<ItemAction>) {
    ui.label(egui::RichText::new("carried").strong());
    if view.record.weapons.is_empty() {
        ui.label("no weapons");
    }
    for (i, w) in view.record.weapons.iter().enumerate() {
        ui.horizontal(|ui| {
            if ui.small_button("remove").clicked() {
                *action = Some(ItemAction::RemoveWeapon(i));
            }
            let name = view
                .details
                .weapons
                .get(&w.weapon_id)
                .map(|d| d.name.clone())
                .unwrap_or_else(|| format!("weapon {}", w.weapon_id));
            let label = if w.mod_ids.is_empty() {
                ui.label(name)
            } else {
                ui.label(format!("{name} ({} mods)", w.mod_ids.len()))
            };
            source(label, "weapons", w.weapon_id);
        });
    }
    ui.separator();
    ui.label(egui::RichText::new("add a weapon").strong());
    filter_box(ui, &mut state.filter);
    let needle = state.filter.trim().to_lowercase();
    egui::ScrollArea::vertical().max_height(px(ui, 320.0)).show(ui, |ui| {
        let groups = weapon_groups(view, &needle, false);
        for (skill, rows) in groups {
            egui::CollapsingHeader::new(format!("{skill} ({})", rows.len()))
                .id_salt(("weapon_group", skill.clone()))
                .default_open(!needle.is_empty())
                .show(ui, |ui| {
                    for (id, name) in rows {
                        ui.horizontal(|ui| {
                            if ui.small_button("add").clicked() {
                                *action = Some(ItemAction::AddWeapon(id));
                            }
                            source(ui.label(name), "weapons", id);
                        });
                    }
                });
        }
    });
}

fn items_ui(ui: &mut egui::Ui, view: &ItemsView, state: &mut ItemsState, action: &mut Option<ItemAction>) {
    ui.horizontal(|ui| {
        for tab in Tab::ALL {
            if ui.selectable_label(state.tab == tab, tab.label()).clicked() {
                state.tab = tab;
                state.filter.clear();
                state.mod_target = None;
            }
        }
    });
    ui.separator();
    let r = view.record;
    match state.tab {
        Tab::Misc => {
            ui.label(egui::RichText::new("custom items").strong());
            if r.misc.is_empty() {
                ui.label("none");
            }
            for (i, item) in r.misc.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.small_button("remove").clicked() {
                        *action = Some(ItemAction::RemoveMisc(i));
                    }
                    ui.label(item.as_str());
                });
            }
            ui.separator();
            ui.horizontal(|ui| {
                let response = ui.add(egui::TextEdit::singleline(&mut state.misc_text).desired_width(px(ui, 360.0)));
                let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let ready = !state.misc_text.trim().is_empty();
                if (ui.add_enabled(ready, egui::Button::new("add")).clicked() || (enter && ready)) && ready {
                    *action = Some(ItemAction::AddMisc(state.misc_text.trim().to_string()));
                    state.misc_text.clear();
                }
            });
        }
        Tab::Apparel => apparel_tab(ui, view, state, action),
        Tab::Modules => {
            let owned: Vec<(String, String)> = r
                .modules
                .iter()
                .map(|m| {
                    (
                        name_of(&view.names.robot_modules, m.module_id),
                        if m.equipped { "installed".to_string() } else { String::new() },
                    )
                })
                .collect();
            single_list(ui, &owned, action, ItemAction::RemoveModule);
            add_list(ui, &view.names.robot_modules, &mut state.filter, action, ItemAction::AddModule);
        }
        Tab::Ammo => stack_tab(ui, StackKind::Ammo, &r.ammo, &view.names.ammo, &mut state.filter, action),
        Tab::Consumables => {
            stack_tab(ui, StackKind::Consumable, &r.consumables, &view.names.consumables, &mut state.filter, action)
        }
        Tab::Gear => stack_tab(ui, StackKind::Gear, &r.gear, &view.names.gear, &mut state.filter, action),
        Tab::Mods => match state.mod_target {
            None => mods_tab(ui, view, state, action),
            Some((kind, item)) => mod_slots_page(ui, view, state, kind, item, action),
        },
    }
}

/// Owned items that are one row each, with a remove button.
fn single_list(ui: &mut egui::Ui, owned: &[(String, String)], action: &mut Option<ItemAction>, remove: fn(usize) -> ItemAction) {
    ui.label(egui::RichText::new("carried").strong());
    if owned.is_empty() {
        ui.label("none");
    }
    for (i, (name, note)) in owned.iter().enumerate() {
        ui.horizontal(|ui| {
            if ui.small_button("remove").clicked() {
                *action = Some(remove(i));
            }
            ui.label(name.as_str());
            if !note.is_empty() {
                ui.label(egui::RichText::new(note.as_str()).weak());
            }
        });
    }
    ui.separator();
}

fn add_list(ui: &mut egui::Ui, names: &HashMap<i64, String>, filter: &mut String, action: &mut Option<ItemAction>, add: fn(i64) -> ItemAction) {
    ui.label(egui::RichText::new("add").strong());
    filter_box(ui, filter);
    egui::ScrollArea::vertical().max_height(px(ui, 260.0)).show(ui, |ui| {
        for (id, name) in catalog(names, filter) {
            ui.horizontal(|ui| {
                if ui.small_button("add").clicked() {
                    *action = Some(add(id));
                }
                source(ui.label(name), "robot_modules", id);
            });
        }
    });
}

/// Stackable items: a quantity with - and +, then the catalog to add from.
fn stack_tab(
    ui: &mut egui::Ui,
    kind: StackKind,
    owned: &[(i64, u32)],
    names: &HashMap<i64, String>,
    filter: &mut String,
    action: &mut Option<ItemAction>,
) {
    let table = match kind {
        StackKind::Ammo => "ammo",
        StackKind::Consumable => "consumables",
        StackKind::Gear => "gear",
    };
    // rows for the same item are shown as one
    let mut totals: Vec<(i64, u32)> = Vec::new();
    for (id, qty) in owned {
        match totals.iter_mut().find(|(i, _)| i == id) {
            Some(entry) => entry.1 += *qty,
            None => totals.push((*id, *qty)),
        }
    }
    ui.label(egui::RichText::new("carried").strong());
    if totals.is_empty() {
        ui.label("none");
    }
    for (id, qty) in &totals {
        ui.horizontal(|ui| {
            if ui.small_button("-").clicked() {
                *action = Some(ItemAction::SetStack(kind, *id, qty.saturating_sub(1)));
            }
            ui.label(format!("{qty:>4}"));
            if ui.small_button("+").clicked() {
                *action = Some(ItemAction::SetStack(kind, *id, qty + 1));
            }
            source(ui.label(name_of(names, *id)), table, id);
        });
    }
    ui.separator();
    ui.label(egui::RichText::new("add").strong());
    filter_box(ui, filter);
    egui::ScrollArea::vertical().max_height(px(ui, 260.0)).show(ui, |ui| {
        for (id, name) in catalog(names, filter) {
            ui.horizontal(|ui| {
                if ui.small_button("add").clicked() {
                    let have = totals.iter().find(|(i, _)| *i == id).map(|(_, q)| *q).unwrap_or(0);
                    *action = Some(ItemAction::SetStack(kind, id, have + 1));
                }
                source(ui.label(name), table, id);
            });
        }
    });
}

/// Apparel groups in the order they are listed.
const APPAREL_GROUPS: [&str; 8] = [
    "armor",
    "power armor",
    "robot armor",
    "headgear",
    "outfit",
    "clothing",
    "dog armor",
    "other",
];

/// Which group a piece of apparel is listed under.
fn apparel_group(view: &ItemsView, id: i64) -> usize {
    use fallout_core::equipment::ApparelKind;
    match view.details.apparel.get(&id) {
        None => 7,
        Some(piece) if piece.dog => 6,
        Some(piece) => match piece.kind {
            ApparelKind::Armor => 0,
            ApparelKind::PowerArmor => 1,
            ApparelKind::RobotArmor => 2,
            ApparelKind::Headgear => 3,
            ApparelKind::Outfit => 4,
            ApparelKind::Clothing => 5,
        },
    }
}

/// Apparel carried and apparel to add, both grouped by type.
fn apparel_tab(ui: &mut egui::Ui, view: &ItemsView, state: &mut ItemsState, action: &mut Option<ItemAction>) {
    let r = view.record;
    ui.label(egui::RichText::new("carried").strong());
    if r.apparel.is_empty() {
        ui.label("none");
    }
    for (group, title) in APPAREL_GROUPS.iter().enumerate() {
        let owned: Vec<(usize, &fallout_core::OwnedApparel)> = r
            .apparel
            .iter()
            .enumerate()
            .filter(|(_, a)| apparel_group(view, a.apparel_id) == group)
            .collect();
        if owned.is_empty() {
            continue;
        }
        ui.label(egui::RichText::new(*title).weak());
        for (i, a) in owned {
            ui.horizontal(|ui| {
                if ui.small_button("remove").clicked() {
                    *action = Some(ItemAction::RemoveApparel(i));
                }
                source(ui.label(name_of(&view.names.apparel, a.apparel_id)), "apparel", a.apparel_id);
                if a.equipped {
                    ui.label(egui::RichText::new("worn").weak());
                }
            });
        }
    }
    ui.separator();
    ui.label(egui::RichText::new("add").strong());
    filter_box(ui, &mut state.filter);
    let needle = state.filter.trim().to_lowercase();
    egui::ScrollArea::vertical().max_height(px(ui, 260.0)).show(ui, |ui| {
        for (group, title) in APPAREL_GROUPS.iter().enumerate() {
            let mut rows: Vec<(i64, String)> = catalog(&view.names.apparel, &state.filter)
                .into_iter()
                .filter(|(id, _)| apparel_group(view, *id) == group)
                .collect();
            rows.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
            if rows.is_empty() {
                continue;
            }
            egui::CollapsingHeader::new(format!("{title} ({})", rows.len()))
                .id_salt(("apparel_group", *title))
                .default_open(!needle.is_empty())
                .show(ui, |ui| {
                    for (id, name) in rows {
                        ui.horizontal(|ui| {
                            if ui.small_button("add").clicked() {
                                *action = Some(ItemAction::AddApparel(id));
                            }
                            source(ui.label(name), "apparel", id);
                        });
                    }
                });
        }
    });
}

/// Weapons by the skill they use, sorted by name and narrowed by `needle`;
/// with `moddable`, only weapons that take mods.
fn weapon_groups(view: &ItemsView, needle: &str, moddable: bool) -> Vec<(String, Vec<(i64, String)>)> {
    let keep = |d: &&fallout_db::WeaponDetail| {
        (needle.is_empty() || d.name.to_lowercase().contains(needle))
            && (!moddable || view.details.weapon_mod_slots.contains_key(&d.id))
    };
    let sorted = |mut rows: Vec<(i64, String)>| {
        rows.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then(a.0.cmp(&b.0)));
        rows
    };
    let mut groups: Vec<(String, Vec<(i64, String)>)> = Vec::new();
    for skill in Skill::ALL {
        let rows = sorted(
            view.details
                .weapons
                .values()
                .filter(|d| d.skill_id == skill.id())
                .filter(keep)
                .map(|d| (d.id, d.name.clone()))
                .collect(),
        );
        if !rows.is_empty() {
            groups.push((skill.name().to_string(), rows));
        }
    }
    let other = sorted(
        view.details
            .weapons
            .values()
            .filter(|d| Skill::from_id(d.skill_id).is_none())
            .filter(keep)
            .map(|d| (d.id, d.name.clone()))
            .collect(),
    );
    if !other.is_empty() {
        groups.push(("other".to_string(), other));
    }
    groups
}

/// Carried mods with quantity steppers, then every weapon and piece of
/// apparel that takes mods; picking one opens its slots.
fn mods_tab(ui: &mut egui::Ui, view: &ItemsView, state: &mut ItemsState, action: &mut Option<ItemAction>) {
    let r = view.record;
    let d = view.details;
    ui.label(egui::RichText::new("carried").strong());
    if r.weapon_mods.is_empty() && r.apparel_mods.is_empty() {
        ui.label("none");
    }
    egui::ScrollArea::vertical().id_salt("carried_mods").max_height(px(ui, 160.0)).show(ui, |ui| {
        let lists = [
            (ModKind::Weapon, &r.weapon_mods),
            (ModKind::Apparel, &r.apparel_mods),
        ];
        for (kind, list) in lists {
            for m in list.iter() {
                ui.horizontal(|ui| {
                    if ui.small_button("-").clicked() {
                        *action = Some(ItemAction::SetCarriedMod(kind, m.mod_id, m.for_id, m.quantity.saturating_sub(1)));
                    }
                    ui.label(format!("{:>4}", m.quantity));
                    if ui.small_button("+").clicked() {
                        *action = Some(ItemAction::SetCarriedMod(kind, m.mod_id, m.for_id, m.quantity + 1));
                    }
                    let label = match kind {
                        ModKind::Weapon => carried_weapon_label(d, view.names, m),
                        ModKind::Apparel => carried_apparel_label(d, view.names, m),
                    };
                    ui.label(label);
                });
            }
        }
    });
    ui.separator();
    ui.label(egui::RichText::new("add mods for").strong());
    filter_box(ui, &mut state.filter);
    let needle = state.filter.trim().to_lowercase();
    egui::ScrollArea::vertical().id_salt("mod_items").max_height(px(ui, 280.0)).show(ui, |ui| {
        ui.label(egui::RichText::new("weapons").weak());
        for (skill, rows) in weapon_groups(view, &needle, true) {
            egui::CollapsingHeader::new(format!("{skill} ({})", rows.len()))
                .id_salt(("mod_weapon_group", skill.clone()))
                .default_open(!needle.is_empty())
                .show(ui, |ui| {
                    for (id, name) in rows {
                        if ui.link(name).clicked() {
                            state.mod_target = Some((ModKind::Weapon, id));
                        }
                    }
                });
        }
        ui.add_space(px(ui, 4.0));
        ui.label(egui::RichText::new("apparel").weak());
        for (group, title) in APPAREL_GROUPS.iter().enumerate() {
            let rows: Vec<(i64, String)> = catalog(&view.names.apparel, &state.filter)
                .into_iter()
                .filter(|(id, _)| d.apparel_mod_slots.contains_key(id) && apparel_group(view, *id) == group)
                .collect();
            if rows.is_empty() {
                continue;
            }
            egui::CollapsingHeader::new(format!("{title} ({})", rows.len()))
                .id_salt(("mod_apparel_group", *title))
                .default_open(!needle.is_empty())
                .show(ui, |ui| {
                    for (id, name) in rows {
                        if ui.link(name).clicked() {
                            state.mod_target = Some((ModKind::Apparel, id));
                        }
                    }
                });
        }
    });
}

/// One item's slots, each with the mods that fit it and an add button.
fn mod_slots_page(
    ui: &mut egui::Ui,
    view: &ItemsView,
    state: &mut ItemsState,
    kind: ModKind,
    item: i64,
    action: &mut Option<ItemAction>,
) {
    let d = view.details;
    let (item_name, slots, carried) = match kind {
        ModKind::Weapon => (
            name_of(&view.names.weapons, item),
            d.weapon_mod_slots.get(&item),
            &view.record.weapon_mods,
        ),
        ModKind::Apparel => (
            name_of(&view.names.apparel, item),
            d.apparel_mod_slots.get(&item),
            &view.record.apparel_mods,
        ),
    };
    ui.horizontal(|ui| {
        if ui.button("< back").clicked() {
            state.mod_target = None;
        }
        ui.label(egui::RichText::new(format!("mods for {item_name}")).strong());
    });
    ui.separator();
    let Some(slots) = slots else {
        ui.label("this item takes no mods");
        return;
    };
    egui::ScrollArea::vertical().id_salt("mod_slots_page").max_height(px(ui, 420.0)).show(ui, |ui| {
        for slot in slots {
            let slot_name = match kind {
                ModKind::Weapon => weapon_slot_name(d, Some(slot.slot_id)),
                ModKind::Apparel => apparel_slot_name(d, Some(slot.slot_id)),
            };
            ui.label(crate::widgets::header(ui, &slot_name));
            if kind == ModKind::Weapon {
                let openers = crate::mods_window::openers(d, slots, slot.slot_id);
                if !openers.is_empty() {
                    ui.label(egui::RichText::new(format!("only with {} on", openers.join(" or "))).weak());
                }
            }
            if slot.mods.is_empty() {
                ui.label(egui::RichText::new("no mods listed").weak());
            }
            for mod_id in &slot.mods {
                let (name, what) = match kind {
                    ModKind::Weapon => (weapon_mod_name(d, *mod_id), weapon_mod_summary(d, *mod_id)),
                    ModKind::Apparel => (
                        apparel_mod_name(d, *mod_id),
                        d.apparel_mods.get(mod_id).map(apparel_mod_summary).unwrap_or_default(),
                    ),
                };
                let have = carried
                    .iter()
                    .find(|c| c.mod_id == *mod_id && c.for_id == Some(item))
                    .map(|c| c.quantity)
                    .unwrap_or(0);
                ui.horizontal(|ui| {
                    if ui.small_button("add").clicked() {
                        *action = Some(ItemAction::SetCarriedMod(kind, *mod_id, Some(item), have + 1));
                    }
                    ui.label(name);
                    if have > 0 {
                        ui.label(egui::RichText::new(format!("carried {have}")).weak());
                    }
                    if !what.is_empty() {
                        ui.label(egui::RichText::new(what).weak());
                    }
                });
            }
            ui.add_space(px(ui, 4.0));
        }
    });
}

#[path = "tui/page_items.rs"]
pub(crate) mod tui;
