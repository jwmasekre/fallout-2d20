//! Add / remove weapons and items in the terminal. A child of
//! `items_window`, so the lists and groupings are the window's own.

use std::collections::HashMap;

use fallout_db::{ModKind, StackKind};
use ratatui::text::{Line, Span};

use super::{
    apparel_group, catalog, name_of, weapon_groups, ItemAction, ItemsState, ItemsView, Mode, Tab, APPAREL_GROUPS,
};
use crate::mods_window::{
    apparel_mod_name, apparel_mod_summary, apparel_slot_name, carried_apparel_label, carried_weapon_label,
    weapon_mod_name, weapon_mod_summary, weapon_slot_name,
};
use crate::tui::ui::{self, Item, Key};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Tab,
    Search,
    RemoveWeapon(usize),
    AddWeapon(i64),
    RemoveApparel(usize),
    AddApparel(i64),
    RemoveModule(usize),
    AddModule(i64),
    /// A carried stack and its quantity.
    Stack(StackKind, i64, u32),
    /// A stack to add, and how many are carried already.
    AddStack(StackKind, i64, u32),
    RemoveMisc(usize),
    NewMisc,
    /// A carried mod: kind, mod, the item it was picked for, quantity.
    Carried(ModKind, i64, Option<i64>, u32),
    /// Show this item's mod slots.
    ModsFor(ModKind, i64),
    ModsBack,
    /// Add one of a mod for an item: kind, mod, item, carried already.
    AddMod(ModKind, i64, i64, u32),
    Close,
}

/// What the parent screen does for a key.
pub enum Out {
    None,
    Do(ItemAction),
    /// Ask first ("remove the 10mm pistol?").
    Confirm(String, ItemAction),
    Search,
    NewMisc,
    Close,
}

pub fn title(state: &ItemsState) -> &'static str {
    match state.mode {
        Mode::Weapons => "add / remove weapons",
        Mode::Items => "add / remove items",
    }
}

fn button(text: &str, act: Act) -> Item<Act> {
    Item::act(Line::styled(format!("[ {text} ]"), ui::accent()), act)
}

fn search_row(state: &ItemsState) -> Item<Act> {
    let text = if state.filter.trim().is_empty() { "(everything)".to_string() } else { state.filter.clone() };
    Item::act(
        Line::from(vec![Span::styled("search   ", ui::dim()), Span::styled(format!("< {text} >"), ui::strong())]),
        Act::Search,
    )
    .detail("enter: type part of a name to narrow the list (empty shows everything)")
}

pub fn rows(view: &ItemsView, state: &ItemsState, width: usize) -> Vec<Item<Act>> {
    let mut out: Vec<Item<Act>> = vec![Item::head(title(state)), Item::blank()];
    match state.mode {
        Mode::Weapons => weapon_rows(&mut out, view, state),
        Mode::Items => item_rows(&mut out, view, state, width),
    }
    out.push(Item::blank());
    out.push(button("close", Act::Close));
    out
}

fn weapon_rows(out: &mut Vec<Item<Act>>, view: &ItemsView, state: &ItemsState) {
    out.push(Item::styled("carried (enter: remove)", ui::strong()));
    if view.record.weapons.is_empty() {
        out.push(Item::styled("  no weapons", ui::dim()));
    }
    for (i, w) in view.record.weapons.iter().enumerate() {
        let name = view.details.weapons.get(&w.weapon_id).map(|d| d.name.clone()).unwrap_or_else(|| format!("weapon {}", w.weapon_id));
        let text = if w.mod_ids.is_empty() { name } else { format!("{name} ({} mods)", w.mod_ids.len()) };
        out.push(Item::act(format!("  {text}"), Act::RemoveWeapon(i)));
    }
    out.push(Item::blank());
    out.push(Item::styled("add a weapon (enter: add)", ui::strong()));
    out.push(search_row(state));
    let needle = state.filter.trim().to_lowercase();
    for (skill, rows) in weapon_groups(view, &needle, false) {
        out.push(Item::styled(format!("  {skill} ({})", rows.len()), ui::head()));
        for (id, name) in rows {
            let detail = view
                .details
                .weapons
                .get(&id)
                .map(|d| {
                    format!(
                        "{}\n\ndamage {} {}, rate {}, range {}, weight {}\neffects: {}\nqualities: {}",
                        d.name,
                        d.damage,
                        d.damage_type,
                        d.rate,
                        d.range,
                        d.weight,
                        d.effects.iter().map(|(e, v)| v.map(|v| format!("{e} {v}")).unwrap_or(e.clone())).collect::<Vec<_>>().join(", "),
                        d.qualities.iter().map(|(e, v)| v.map(|v| format!("{e} {v}")).unwrap_or(e.clone())).collect::<Vec<_>>().join(", "),
                    )
                })
                .unwrap_or_default();
            out.push(Item::act(format!("    {name}"), Act::AddWeapon(id)).detail(detail));
        }
    }
}

fn tab_row(state: &ItemsState) -> Item<Act> {
    let mut spans: Vec<Span> = vec![Span::styled("tab   ", ui::dim())];
    for t in Tab::ALL {
        let style = if t == state.tab { ui::strong().patch(ui::accent()) } else { ui::dim() };
        let text = if t == state.tab { format!("[{}]", t.label()) } else { format!(" {} ", t.label()) };
        spans.push(Span::styled(text, style));
        spans.push(Span::raw(" "));
    }
    Item::act(Line::from(spans), Act::Tab).detail("left / right: the next kind of item")
}

fn item_rows(out: &mut Vec<Item<Act>>, view: &ItemsView, state: &ItemsState, width: usize) {
    out.push(tab_row(state));
    out.push(Item::blank());
    let r = view.record;
    match state.tab {
        Tab::Misc => {
            out.push(Item::styled("custom items (enter: remove)", ui::strong()));
            if r.misc.is_empty() {
                out.push(Item::styled("  none", ui::dim()));
            }
            for (i, item) in r.misc.iter().enumerate() {
                out.push(Item::act(format!("  {item}"), Act::RemoveMisc(i)));
            }
            out.push(Item::blank());
            out.push(button("add a custom item...", Act::NewMisc));
        }
        Tab::Apparel => {
            out.push(Item::styled("carried (enter: remove)", ui::strong()));
            if r.apparel.is_empty() {
                out.push(Item::styled("  none", ui::dim()));
            }
            for (group, title) in APPAREL_GROUPS.iter().enumerate() {
                let owned: Vec<(usize, &fallout_core::OwnedApparel)> =
                    r.apparel.iter().enumerate().filter(|(_, a)| apparel_group(view.details, a.apparel_id) == group).collect();
                if owned.is_empty() {
                    continue;
                }
                out.push(Item::styled(format!("  {title}"), ui::dim()));
                for (i, a) in owned {
                    let worn = if a.equipped { "  (worn)" } else { "" };
                    out.push(Item::act(format!("    {}{worn}", name_of(&view.names.apparel, a.apparel_id)), Act::RemoveApparel(i)));
                }
            }
            out.push(Item::blank());
            out.push(Item::styled("add (enter: add)", ui::strong()));
            out.push(search_row(state));
            for (group, title) in APPAREL_GROUPS.iter().enumerate() {
                let rows: Vec<(i64, String)> =
                    catalog(view.details, &view.record.party_id, "apparel", &view.names.apparel, &state.filter).into_iter().filter(|(id, _)| apparel_group(view.details, *id) == group).collect();
                if rows.is_empty() {
                    continue;
                }
                out.push(Item::styled(format!("  {title} ({})", rows.len()), ui::head()));
                for (id, name) in rows {
                    let detail = view
                        .details
                        .apparel
                        .get(&id)
                        .map(|p| {
                            let covers: Vec<&str> = p.covers.iter().map(|l| l.name()).collect();
                            format!(
                                "{}\n\nDR physical {} / energy {} / radiation {}\ncovers: {}",
                                p.name,
                                p.physical,
                                p.energy,
                                p.radiation,
                                covers.join(", ")
                            )
                        })
                        .unwrap_or_default();
                    out.push(Item::act(format!("    {name}"), Act::AddApparel(id)).detail(detail));
                }
            }
        }
        Tab::Modules => {
            out.push(Item::styled("carried (enter: remove)", ui::strong()));
            if r.modules.is_empty() {
                out.push(Item::styled("  none", ui::dim()));
            }
            for (i, m) in r.modules.iter().enumerate() {
                let note = if m.equipped { "  (installed)" } else { "" };
                out.push(Item::act(format!("  {}{note}", name_of(&view.names.robot_modules, m.module_id)), Act::RemoveModule(i)));
            }
            out.push(Item::blank());
            out.push(Item::styled("add (enter: add)", ui::strong()));
            out.push(search_row(state));
            for (id, name) in catalog(view.details, &view.record.party_id, "robot_modules", &view.names.robot_modules, &state.filter) {
                out.push(Item::act(format!("  {name}"), Act::AddModule(id)));
            }
        }
        Tab::Ammo => stack_rows(out, StackKind::Ammo, &r.ammo, &view.names.ammo, (view.details, &r.party_id), "ammo", state),
        Tab::Consumables => stack_rows(out, StackKind::Consumable, &r.consumables, &view.names.consumables, (view.details, &r.party_id), "consumables", state),
        Tab::Gear => stack_rows(out, StackKind::Gear, &r.gear, &view.names.gear, (view.details, &r.party_id), "gear", state),
        Tab::Mods => match state.mod_target {
            None => mods_rows(out, view, state),
            Some((kind, item)) => slot_rows(out, view, kind, item, width),
        },
    }
}

fn stack_rows(out: &mut Vec<Item<Act>>, kind: StackKind, owned: &[(i64, u32)], names: &HashMap<i64, String>, (details, party): (&fallout_db::ItemDetails, &str), table: &str, state: &ItemsState) {
    let mut totals: Vec<(i64, u32)> = Vec::new();
    for (id, qty) in owned {
        match totals.iter_mut().find(|(i, _)| i == id) {
            Some(entry) => entry.1 += *qty,
            None => totals.push((*id, *qty)),
        }
    }
    out.push(Item::styled("carried (left / right: one less / more)", ui::strong()));
    if totals.is_empty() {
        out.push(Item::styled("  none", ui::dim()));
    }
    for (id, qty) in &totals {
        out.push(Item::act(format!("  < {qty:>3} >  {}", name_of(names, *id)), Act::Stack(kind, *id, *qty)));
    }
    out.push(Item::blank());
    out.push(Item::styled("add (enter: add one)", ui::strong()));
    out.push(search_row(state));
    for (id, name) in catalog(details, party, table, names, &state.filter) {
        let have = totals.iter().find(|(i, _)| *i == id).map(|(_, q)| *q).unwrap_or(0);
        let note = if have > 0 { format!("  (carrying {have})") } else { String::new() };
        out.push(Item::act(format!("  {name}{note}"), Act::AddStack(kind, id, have)));
    }
}

fn mods_rows(out: &mut Vec<Item<Act>>, view: &ItemsView, state: &ItemsState) {
    let r = view.record;
    let d = view.details;
    out.push(Item::styled("carried mods (left / right: one less / more)", ui::strong()));
    if r.weapon_mods.is_empty() && r.apparel_mods.is_empty() {
        out.push(Item::styled("  none", ui::dim()));
    }
    for (kind, list) in [(ModKind::Weapon, &r.weapon_mods), (ModKind::Apparel, &r.apparel_mods)] {
        for m in list.iter() {
            let label = match kind {
                ModKind::Weapon => carried_weapon_label(d, view.names, m),
                ModKind::Apparel => carried_apparel_label(d, view.names, m),
            };
            out.push(Item::act(format!("  < {:>3} >  {label}", m.quantity), Act::Carried(kind, m.mod_id, m.for_id, m.quantity)));
        }
    }
    out.push(Item::blank());
    out.push(Item::styled("add mods for (enter: show its slots)", ui::strong()));
    out.push(search_row(state));
    let needle = state.filter.trim().to_lowercase();
    out.push(Item::styled("  weapons", ui::head()));
    for (skill, rows) in weapon_groups(view, &needle, true) {
        out.push(Item::styled(format!("  {skill} ({})", rows.len()), ui::dim()));
        for (id, name) in rows {
            out.push(Item::act(format!("    {name}"), Act::ModsFor(ModKind::Weapon, id)));
        }
    }
    out.push(Item::styled("  apparel", ui::head()));
    for (group, title) in APPAREL_GROUPS.iter().enumerate() {
        let rows: Vec<(i64, String)> = catalog(view.details, &view.record.party_id, "apparel", &view.names.apparel, &state.filter)
            .into_iter()
            .filter(|(id, _)| d.apparel_mod_slots.contains_key(id) && apparel_group(view.details, *id) == group)
            .collect();
        if rows.is_empty() {
            continue;
        }
        out.push(Item::styled(format!("  {title} ({})", rows.len()), ui::dim()));
        for (id, name) in rows {
            out.push(Item::act(format!("    {name}"), Act::ModsFor(ModKind::Apparel, id)));
        }
    }
}

fn slot_rows(out: &mut Vec<Item<Act>>, view: &ItemsView, kind: ModKind, item: i64, width: usize) {
    let d = view.details;
    let (item_name, slots, carried) = match kind {
        ModKind::Weapon => (name_of(&view.names.weapons, item), d.weapon_mod_slots.get(&item), &view.record.weapon_mods),
        ModKind::Apparel => (name_of(&view.names.apparel, item), d.apparel_mod_slots.get(&item), &view.record.apparel_mods),
    };
    out.push(button("< back to the list", Act::ModsBack));
    out.push(Item::styled(format!("mods for {item_name} (enter: add one to the inventory)"), ui::strong()));
    let Some(slots) = slots else {
        out.push(Item::styled("this item takes no mods", ui::dim()));
        return;
    };
    for slot in slots {
        let slot_name = match kind {
            ModKind::Weapon => weapon_slot_name(d, Some(slot.slot_id)),
            ModKind::Apparel => apparel_slot_name(d, Some(slot.slot_id)),
        };
        out.push(Item::blank());
        out.push(Item::head(format!("  {slot_name}")));
        if kind == ModKind::Weapon {
            let openers = crate::mods_window::openers(d, slots, slot.slot_id);
            if !openers.is_empty() {
                out.extend(ui::para(&format!("only with {} on", openers.join(" or ")), width, 4, ui::dim()));
            }
        }
        if slot.mods.is_empty() {
            out.push(Item::styled("    no mods listed", ui::dim()));
        }
        let table = if kind == ModKind::Weapon { "weapon_mods" } else { "apparel_mods" };
        for mod_id in slot.mods.iter().filter(|m| d.offered(table, **m, &view.record.party_id)) {
            let (name, what) = match kind {
                ModKind::Weapon => (weapon_mod_name(d, *mod_id), weapon_mod_summary(d, *mod_id)),
                ModKind::Apparel => {
                    (apparel_mod_name(d, *mod_id), d.apparel_mods.get(mod_id).map(apparel_mod_summary).unwrap_or_default())
                }
            };
            let have = carried.iter().find(|c| c.mod_id == *mod_id && c.for_id == Some(item)).map(|c| c.quantity).unwrap_or(0);
            let note = if have > 0 { format!("  (carrying {have})") } else { String::new() };
            out.push(Item::act(format!("    {name}{note}"), Act::AddMod(kind, *mod_id, item, have)).detail(format!("{name}\n\n{what}")));
        }
    }
}

pub fn act(view: &ItemsView, state: &mut ItemsState, act: Act, key: Key) -> Out {
    let activate = matches!(key, Key::Activate);
    let names = view.names;
    match act {
        Act::Tab => {
            let i = Tab::ALL.iter().position(|t| *t == state.tab).unwrap_or(0);
            let n = Tab::ALL.len();
            let next = match key {
                Key::Dec => (i + n - 1) % n,
                Key::Inc | Key::Activate => (i + 1) % n,
                _ => return Out::None,
            };
            state.tab = Tab::ALL[next];
            state.filter.clear();
            state.mod_target = None;
        }
        Act::Search if activate => return Out::Search,
        Act::NewMisc if activate => return Out::NewMisc,
        Act::Close if activate => return Out::Close,
        Act::RemoveWeapon(i) if activate => {
            let name = view
                .record
                .weapons
                .get(i)
                .and_then(|w| view.details.weapons.get(&w.weapon_id))
                .map(|d| d.name.clone())
                .unwrap_or_else(|| "this weapon".into());
            return Out::Confirm(format!("remove {name}"), ItemAction::RemoveWeapon(i));
        }
        Act::AddWeapon(id) if activate => return Out::Do(ItemAction::AddWeapon(id)),
        Act::RemoveApparel(i) if activate => {
            let name = view.record.apparel.get(i).map(|a| name_of(&names.apparel, a.apparel_id)).unwrap_or_default();
            return Out::Confirm(format!("remove {name}"), ItemAction::RemoveApparel(i));
        }
        Act::AddApparel(id) if activate => return Out::Do(ItemAction::AddApparel(id)),
        Act::RemoveModule(i) if activate => {
            let name = view.record.modules.get(i).map(|m| name_of(&names.robot_modules, m.module_id)).unwrap_or_default();
            return Out::Confirm(format!("remove {name}"), ItemAction::RemoveModule(i));
        }
        Act::AddModule(id) if activate => return Out::Do(ItemAction::AddModule(id)),
        Act::Stack(kind, id, qty) => match key {
            Key::Dec => return Out::Do(ItemAction::SetStack(kind, id, qty.saturating_sub(1))),
            Key::Inc => return Out::Do(ItemAction::SetStack(kind, id, qty + 1)),
            _ => {}
        },
        Act::AddStack(kind, id, have) if activate || key == Key::Inc => {
            return Out::Do(ItemAction::SetStack(kind, id, have + 1));
        }
        Act::RemoveMisc(i) if activate => {
            let text = view.record.misc.get(i).cloned().unwrap_or_default();
            return Out::Confirm(format!("remove {text}"), ItemAction::RemoveMisc(i));
        }
        Act::Carried(kind, mod_id, for_id, qty) => match key {
            Key::Dec => return Out::Do(ItemAction::SetCarriedMod(kind, mod_id, for_id, qty.saturating_sub(1))),
            Key::Inc => return Out::Do(ItemAction::SetCarriedMod(kind, mod_id, for_id, qty + 1)),
            _ => {}
        },
        Act::ModsFor(kind, id) if activate => {
            state.mod_target = Some((kind, id));
        }
        Act::ModsBack if activate => state.mod_target = None,
        Act::AddMod(kind, mod_id, item, have) if activate || key == Key::Inc => {
            return Out::Do(ItemAction::SetCarriedMod(kind, mod_id, Some(item), have + 1));
        }
        _ => {}
    }
    Out::None
}

/// The search text was typed.
pub fn set_filter(state: &mut ItemsState, text: String) {
    state.filter = text.trim().to_string();
}

pub fn filter(state: &ItemsState) -> String {
    state.filter.clone()
}
