//! The background page in the terminal. A child of `background_page`.

use fallout_core::choices::{ChoiceItem, ResolvedChoices};
use fallout_db::{BackgroundRow, Db};
use ratatui::text::{Line, Span};
use tokio::runtime::Runtime;

use super::{chosen_items, found_label, name_of, offered, BackgroundPage, BackgroundView, APPAREL, CONSUMABLES, MODULES, WEAPONS};
use crate::tui::ui::{self, Item, Key, Picker};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Choose,
    /// (category, group, option)
    Option(usize, usize, usize),
    Roll(usize),
    RollAll,
}

/// Picks a trait's pack and rolls ammo, as the GUI does every frame.
pub fn prepare(page: &mut BackgroundPage, runtime: &Runtime, db: &Db, view: &BackgroundView, origin_id: i64, trait_ids: &[i64]) {
    page.auto_select(runtime, db, view, origin_id, trait_ids);
    if page.data.is_some() {
        page.ensure_ammo_rolls();
    }
}

fn available<'a>(view: &'a BackgroundView, origin_id: i64, trait_ids: &[i64]) -> Vec<&'a BackgroundRow> {
    view.backgrounds.iter().filter(|b| offered(b, origin_id, trait_ids)).collect()
}

/// The list of backgrounds to pick from (enter on "background").
pub fn picker(page: &BackgroundPage, view: &BackgroundView, origin_id: i64, trait_ids: &[i64]) -> (Picker, Vec<i64>) {
    let list = available(view, origin_id, trait_ids);
    let mut options = Vec::new();
    let mut ids = Vec::new();
    for b in &list {
        let enabled = view.party_books.contains(&b.sourcebook_id);
        let book = view.sourcebooks.iter().find(|s| s.id == b.sourcebook_id).map(|s| s.name.as_str()).unwrap_or("?");
        let label = if enabled { b.name.clone() } else { format!("{} (disabled: {book} is off for this party)", b.name) };
        options.push((label, enabled));
        ids.push(b.id);
    }
    let at = page.selected.and_then(|id| ids.iter().position(|x| *x == id)).unwrap_or(0);
    (Picker::new("background", options).at(at), ids)
}

/// Background `id` was picked.
pub fn choose(page: &mut BackgroundPage, runtime: &Runtime, db: &Db, view: &BackgroundView, id: i64) {
    if page.selected != Some(id) || page.data.is_none() {
        if let Some(row) = view.backgrounds.iter().find(|b| b.id == id) {
            let row = row.clone();
            page.select(runtime, db, &row);
        }
    }
}

fn choice_rows(
    out: &mut Vec<Item<Act>>,
    title: &str,
    which: usize,
    resolved: &ResolvedChoices,
    picks: &[Option<usize>],
    label: &dyn Fn(&ChoiceItem) -> String,
) {
    if resolved.fixed.is_empty() && resolved.groups.is_empty() {
        return;
    }
    out.push(Item::blank());
    out.push(Item::styled(title.to_string(), ui::strong()));
    for item in &resolved.fixed {
        out.push(Item::text(format!("  {}", label(item))));
    }
    for (g, group) in resolved.groups.iter().enumerate() {
        out.push(Item::styled("  choose one:", ui::dim()));
        for (i, option) in group.options.iter().enumerate() {
            let parts: Vec<String> = option.items.iter().map(|item| label(item)).collect();
            let on = picks.get(g).copied().flatten() == Some(i);
            out.push(Item::act(format!("  ({}) {}", if on { '*' } else { ' ' }, parts.join(" + ")), Act::Option(which, g, i)));
        }
    }
}

pub fn rows(page: &BackgroundPage, view: &BackgroundView, origin_id: i64, trait_ids: &[i64], width: usize) -> Vec<Item<Act>> {
    let mut out: Vec<Item<Act>> = Vec::new();
    out.push(Item::head("background select"));
    out.push(Item::blank());
    let list = available(view, origin_id, trait_ids);
    let name = page
        .selected
        .and_then(|id| list.iter().find(|b| b.id == id))
        .map(|b| b.name.clone())
        .unwrap_or_else(|| "select a background".to_string());
    out.push(
        Item::act(
            Line::from(vec![Span::styled("background  ", ui::dim()), Span::styled(format!("< {name} >"), ui::strong())]),
            Act::Choose,
        )
        .detail("enter: choose the background (choosing it again redoes its choices and rolls)"),
    );
    if list.is_empty() {
        out.push(Item::text("this origin has no backgrounds"));
    }
    if let Some(error) = &page.error {
        out.extend(ui::para(error, width, 0, ui::bad()));
    }
    let Some(d) = page.data.as_ref() else {
        if page.restored.is_some() {
            out.push(Item::blank());
            out.extend(ui::para(
                "this background was chosen and saved earlier; choose it again to redo its choices and rolls",
                width,
                0,
                ui::dim(),
            ));
        }
        return out;
    };
    let names = view.names;
    out.push(Item::blank());
    out.extend(ui::para(&d.row.description, width, 0, ui::dim()));
    out.push(Item::blank());
    out.push(Item::styled("you start with", ui::strong()));
    out.push(Item::text(format!("  {} caps", d.row.caps)));
    for text in &d.row.misc {
        out.push(Item::text(format!("  {text}")));
    }
    if d.row.junk > 0 {
        out.push(Item::text(format!("  {} junk", d.row.junk)));
    }
    for gear_id in &d.extras.gear {
        out.push(Item::text(format!("  {}", name_of(&names.gear, *gear_id, "gear"))));
    }
    let extras = &d.extras;
    let weapon_label = |item: &ChoiceItem| -> String {
        let mut text = name_of(&names.weapons, item.item_id, "weapon");
        for row in &item.row_ids {
            if let Some(mod_id) = extras.weapon_mods.get(row) {
                text.push_str(&format!(" ({})", name_of(&names.weapon_mods, *mod_id, "mod")));
            }
        }
        text
    };
    let apparel_label = |item: &ChoiceItem| name_of(&names.apparel, item.item_id, "apparel");
    let consumable_label =
        |item: &ChoiceItem| format!("{} x{}", name_of(&names.consumables, item.item_id, "consumable"), item.quantity);
    let module_label = |item: &ChoiceItem| name_of(&names.robot_modules, item.item_id, "module");
    choice_rows(&mut out, "weapons", WEAPONS, &d.weapons, &d.picks[WEAPONS], &weapon_label);
    choice_rows(&mut out, "apparel", APPAREL, &d.apparel, &d.picks[APPAREL], &apparel_label);
    choice_rows(&mut out, "consumables", CONSUMABLES, &d.consumables, &d.picks[CONSUMABLES], &consumable_label);
    choice_rows(&mut out, "robot modules", MODULES, &d.modules, &d.picks[MODULES], &module_label);

    let mut ammo_lines: Vec<String> = Vec::new();
    if let Some(weapons) = chosen_items(d, WEAPONS) {
        for item in &weapons {
            for row in &item.row_ids {
                for (i, (ammo_id, expr)) in d.extras.weapon_ammo.get(row).into_iter().flatten().enumerate() {
                    let quantity = page.ammo_rolls.get(&(*row, i)).copied().unwrap_or(0);
                    ammo_lines.push(format!("  {} {} (rolled from {})", quantity, name_of(&names.ammo, *ammo_id, "ammo"), expr));
                }
            }
        }
    }
    if !ammo_lines.is_empty() {
        out.push(Item::blank());
        out.push(Item::styled("ammo for your weapons", ui::strong()));
        for line in ammo_lines {
            out.push(Item::text(line));
        }
    }
    if !d.slots.is_empty() {
        out.push(Item::blank());
        out.push(Item::styled("rolls", ui::strong()));
        if d.slots.iter().any(|s| s.rolled.is_none()) {
            out.push(Item::act("  [ roll everything not rolled yet ]", Act::RollAll));
        }
        for (i, slot) in d.slots.iter().enumerate() {
            let what = match &slot.rolled {
                Some(rolled) => {
                    let found: Vec<String> = rolled.found.iter().map(|f| found_label(names, f)).collect();
                    if found.is_empty() {
                        format!("rolled {}: nothing", rolled.value)
                    } else {
                        format!("rolled {}: {}", rolled.value, found.join(", "))
                    }
                }
                None => "not rolled yet".to_string(),
            };
            let button = if slot.rolled.is_some() { "reroll" } else { "roll" };
            let line = Line::from(vec![
                Span::raw(format!("  {:<10}", slot.table.label())),
                Span::styled(format!("[{button:^6}] "), ui::accent()),
                Span::styled(what.clone(), if slot.rolled.is_some() { ui::base() } else { ui::dim() }),
            ]);
            out.push(Item::act(line, Act::Roll(i)).detail(what));
        }
    }
    out.push(Item::blank());
    if page.is_complete() {
        out.push(Item::styled("everything is chosen and rolled", ui::accent()));
    } else {
        out.push(Item::styled("make every choice and roll every table to continue", ui::warn()));
    }
    out
}

/// `Act::Choose` is handled by the caller (it opens the picker).
pub fn act(page: &mut BackgroundPage, view: &BackgroundView, act: Act, key: Key) {
    if !matches!(key, Key::Activate) {
        return;
    }
    let Some(d) = page.data.as_mut() else {
        return;
    };
    match act {
        Act::Option(which, g, i) => {
            if let Some(slot) = d.picks[which].get_mut(g) {
                *slot = Some(i);
            }
        }
        Act::Roll(i) => {
            if let Some(slot) = d.slots.get(i) {
                let table = slot.table;
                d.slots[i].rolled = Some(view.tables.roll(table, &mut page.rng));
            }
        }
        Act::RollAll => {
            for i in 0..d.slots.len() {
                if d.slots[i].rolled.is_none() {
                    let table = d.slots[i].table;
                    d.slots[i].rolled = Some(view.tables.roll(table, &mut page.rng));
                }
            }
        }
        Act::Choose => {}
    }
}
