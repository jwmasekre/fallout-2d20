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
    /// What a custom kind of ammunition does.
    AmmoEffects(i64, Vec<String>),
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
    /// The custom ammunition whose effects are being typed, and the text.
    ammo_edit: Option<(i64, String)>,
}

impl ItemsState {
    pub fn new(mode: Mode) -> ItemsState {
        ItemsState {
            mode,
            tab: Tab::Ammo,
            filter: String::new(),
            misc_text: String::new(),
            mod_target: None,
            ammo_edit: None,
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
    // the title and edges take the rest
    let room = crate::scale::px_ctx(ctx, 780.0).min(ctx.screen_rect().height() - crate::scale::px_ctx(ctx, 70.0));
    egui::Window::new(title)
        .collapsible(false)
        .resizable(true)
        .default_size([crate::scale::px_ctx(ctx, 960.0).min(ctx.screen_rect().width() - 40.0), room])
        .max_height(room)
        .max_width(ctx.screen_rect().width() - 40.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            // the close button keeps its place at the bottom
            egui::TopBottomPanel::bottom("items_close").show_separator_line(false).frame(egui::Frame::NONE.inner_margin(4.0)).show_inside(ui, |ui| {
                if ui.add(crate::widgets::inverted(ui, "close")).clicked() {
                    open = false;
                }
            });
            egui::CentralPanel::default().frame(egui::Frame::NONE).show_inside(ui, |ui| match state.mode {
                Mode::Weapons => weapons_ui(ui, view, state, action),
                Mode::Items => items_ui(ui, view, state, action),
            });
        });
    open
}

/// What they carry: at most a good third of the window, the rest is for the
/// list below it.
fn carried_area(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.label(egui::RichText::new("carried").strong());
    let most = ui.available_height() * 0.38;
    egui::ScrollArea::vertical().id_salt("carried").max_height(most).auto_shrink([false, true]).show(ui, add);
}

/// The list to add from, down to the bottom of the window.
fn list_area(id: &str) -> egui::ScrollArea {
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false])
}

fn weapons_ui(ui: &mut egui::Ui, view: &ItemsView, state: &mut ItemsState, action: &mut Option<ItemAction>) {
    carried_area(ui, |ui| {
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
    });
    ui.separator();
    ui.label(egui::RichText::new("add a weapon").strong());
    filter_box(ui, &mut state.filter);
    let needle = state.filter.trim().to_lowercase();
    list_area("weapons").show(ui, |ui| {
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
    ui.horizontal_wrapped(|ui| {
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
        Tab::Ammo => stack_tab(ui, StackKind::Ammo, &r.ammo, &view.names.ammo, &|id| ammo_groups(view.details, id), Some((view.details, &mut state.ammo_edit)), &mut state.filter, action),
        Tab::Consumables => {
            stack_tab(ui, StackKind::Consumable, &r.consumables, &view.names.consumables, &|id| view.details.consumable_type.get(&id).cloned().into_iter().collect(), None, &mut state.filter, action)
        }
        Tab::Gear => stack_tab(ui, StackKind::Gear, &r.gear, &view.names.gear, &|_| Vec::new(), None, &mut state.filter, action),
        Tab::Mods => match state.mod_target {
            None => mods_tab(ui, view, state, action),
            Some((kind, item)) => mod_slots_page(ui, view, state, kind, item, action),
        },
    }
}

/// Owned items that are one row each, with a remove button.
fn single_list(ui: &mut egui::Ui, owned: &[(String, String)], action: &mut Option<ItemAction>, remove: fn(usize) -> ItemAction) {
    carried_area(ui, |ui| {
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
    });
    ui.separator();
}

fn add_list(ui: &mut egui::Ui, names: &HashMap<i64, String>, filter: &mut String, action: &mut Option<ItemAction>, add: fn(i64) -> ItemAction) {
    ui.label(egui::RichText::new("add").strong());
    filter_box(ui, filter);
    list_area("add").show(ui, |ui| {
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
    groups: &dyn Fn(i64) -> Vec<String>,
    ammo: Option<(&ItemDetails, &mut Option<(i64, String)>)>,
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
    carried_area(ui, |ui| {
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
    });
    ui.separator();
    ui.label(egui::RichText::new("add").strong());
    filter_box(ui, filter);
    let mut ammo = ammo;
    let mut row = |ui: &mut egui::Ui, id: i64, name: &str, action: &mut Option<ItemAction>| {
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("add").clicked() {
                let have = totals.iter().find(|(i, _)| *i == id).map(|(_, q)| *q).unwrap_or(0);
                *action = Some(ItemAction::SetStack(kind, id, have + 1));
            }
            source(ui.label(name), table, id);
            if let Some((details, edit)) = &mut ammo {
                ammo_effects_ui(ui, id, details, edit, action);
            }
        });
    };
    // by group, in the order the names come; what has none stands alone
    let needle = !filter.trim().is_empty();
    let mut list: Vec<(String, Vec<(i64, String)>)> = Vec::new();
    let mut alone: Vec<(i64, String)> = Vec::new();
    for (id, name) in catalog(names, filter) {
        let g = groups(id);
        if g.is_empty() {
            alone.push((id, name));
            continue;
        }
        for title in g {
            match list.iter_mut().find(|(t, _)| *t == title) {
                Some((_, rows)) => rows.push((id, name.clone())),
                None => list.push((title, vec![(id, name.clone())])),
            }
        }
    }
    list.sort_by_key(|(t, _)| t.to_lowercase());
    list_area("add").show(ui, |ui| {
        for (title, mut rows) in list {
            // the usual kind before its variants
            rows.sort_by_key(|(_, name)| *name != title);
            egui::CollapsingHeader::new(format!("{title} ({})", rows.len())).id_salt((table, &title)).default_open(needle).show(ui, |ui| {
                for (id, name) in rows {
                    row(ui, id, &name, action);
                }
            });
        }
        for (id, name) in alone {
            row(ui, id, &name, action);
        }
    });
}

/// What a kind of ammunition does; the player's own kinds can be changed.
fn ammo_effects_ui(ui: &mut egui::Ui, id: i64, details: &ItemDetails, edit: &mut Option<(i64, String)>, action: &mut Option<ItemAction>) {
    let Some(a) = details.ammo.get(&id) else { return };
    if edit.as_ref().is_some_and(|(e, _)| *e == id) {
        let Some((_, text)) = edit.as_mut() else { return };
        ui.add(egui::TextEdit::singleline(text).id_salt("ammo_effects").desired_width(px(ui, 420.0)).hint_text("+1CD Dam, Gain Piercing 1, Lose Burst"))
            .on_hover_text(EFFECT_HELP);
        if ui.small_button("save").clicked() {
            *action = Some(ItemAction::AmmoEffects(id, text.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect()));
            *edit = None;
        }
        if edit.is_some() && ui.add(crate::widgets::inverted(ui, "cancel").small()).clicked() {
            *edit = None;
        }
        return;
    }
    if !a.effects.is_empty() {
        ui.weak(a.effects.join(", "));
    }
    if a.custom && ui.small_button("effects").on_hover_text("say what this ammunition changes when it's loaded").clicked() {
        *edit = Some((id, a.effects.join(", ")));
    }
}

const EFFECT_HELP: &str = "separated by commas, as weapon mods are written:\n\
    +1CD Dam, -1CD Dam\n+1 Rate, +1 Range\nGain Piercing 1, Gain Vicious, Lose Burst\nEnergy Damage\n\
    anything else is kept as a note";

/// The calibers a kind of ammunition is listed under.
fn ammo_groups(details: &ItemDetails, id: i64) -> Vec<String> {
    let name = |id: i64| details.ammo.get(&id).map(|a| a.name.clone());
    let mut out: Vec<String> = details.ammo_variants.iter().filter(|(base, variants)| **base == id || variants.contains(&id)).filter_map(|(base, _)| name(*base)).collect();
    if out.is_empty() && details.ammo.get(&id).is_some_and(|a| a.thrown) {
        out.push("thrown and placed".into());
    }
    out.sort();
    out.dedup();
    out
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
    carried_area(ui, |ui| {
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
    });
    ui.separator();
    ui.label(egui::RichText::new("add").strong());
    filter_box(ui, &mut state.filter);
    let needle = state.filter.trim().to_lowercase();
    list_area("add").show(ui, |ui| {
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
    list_area("mod_items").show(ui, |ui| {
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
        if ui.add(crate::widgets::inverted(ui, "< back")).clicked() {
            state.mod_target = None;
        }
        ui.label(egui::RichText::new(format!("mods for {item_name}")).strong());
    });
    ui.separator();
    let Some(slots) = slots else {
        ui.label("this item takes no mods");
        return;
    };
    list_area("mod_slots_page").show(ui, |ui| {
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

#[cfg(not(target_os = "android"))]
#[path = "tui/page_items.rs"]
pub(crate) mod tui;
