//! A weapon's or a piece of apparel's mods in the terminal. A child of
//! `mods_window`: every slot is listed with what is on it and the carried
//! mods that fit.

use fallout_core::{attached_in_slot, carried_for_slot};
use fallout_db::ModKind;
use ratatui::text::Line;

use super::{mod_name, mod_slot, mod_summary, openers, slot_name, target, ModAction, ModsState, ModsView};
use crate::tui::ui::{self, Item, Key};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Detach(i64),
    Attach(i64, Option<i64>),
    Close,
}

pub enum Out {
    None,
    Do(ModAction),
    Close,
    Note(String),
}

pub fn title(view: &ModsView, state: &ModsState) -> String {
    match target(view, state) {
        Some(t) => format!("mods: {}", t.name),
        None => "mods".to_string(),
    }
}

pub fn rows(view: &ModsView, state: &ModsState, width: usize) -> Vec<Item<Act>> {
    let mut out: Vec<Item<Act>> = vec![Item::head(title(view, state)), Item::blank()];
    let Some(t) = target(view, state) else {
        out.push(Item::text("that item is gone"));
        out.push(Item::act(Line::styled("[ close ]", ui::accent()), Act::Close));
        return out;
    };
    let d = view.details;
    let slot_of = |m: i64| mod_slot(d, t.kind, m);
    if t.slots.is_empty() {
        out.push(Item::styled("this takes no mods", ui::dim()));
    }
    out.push(Item::styled("enter on a mod: attach it (or swap it in); enter on what is on a slot: take it off", ui::dim()));
    for slot in t.slots {
        let name = slot_name(d, t.kind, Some(slot.slot_id));
        let closed = t.kind == ModKind::Weapon && t.closed.contains(&slot.slot_id);
        out.push(Item::blank());
        out.push(Item::head(format!("{name}{}", if closed { " (closed)" } else { "" })));
        let current = attached_in_slot(slot, t.attached, slot_of);
        match current {
            Some(m) => {
                let what = mod_summary(d, t.kind, m);
                out.push(
                    Item::act(Line::styled(format!("  on: {}", mod_name(d, t.kind, m)), ui::strong()), Act::Detach(m))
                        .detail(format!("{}\n\n{what}\n\nenter: take it off, into the inventory", mod_name(d, t.kind, m))),
                );
            }
            None => out.push(Item::styled("  nothing in this slot", ui::dim())),
        }
        if closed {
            let o = openers(d, t.slots, slot.slot_id);
            out.extend(ui::para(&format!("closed: needs {} on first", o.join(" or ")), width, 2, ui::warn()));
        }
        let carried = carried_for_slot(slot, t.item_id, t.carried);
        if carried.is_empty() {
            out.push(Item::styled("  no carried mods for this item fit this slot", ui::dim()));
        }
        for m in carried {
            let verb = if current.is_some() { "swap in" } else { "attach" };
            let mut text = mod_name(d, t.kind, m.mod_id);
            if m.quantity > 1 {
                text.push_str(&format!(" x{}", m.quantity));
            }
            let what = mod_summary(d, t.kind, m.mod_id);
            let style = if closed { ui::dim() } else { ui::base() };
            out.push(
                Item::act(Line::styled(format!("  {verb}: {text}"), style), Act::Attach(m.mod_id, m.for_id))
                    .detail(format!("{}\n\n{what}", mod_name(d, t.kind, m.mod_id))),
            );
        }
    }
    let stray: Vec<i64> =
        t.attached.iter().copied().filter(|m| !t.slots.iter().any(|s| attached_in_slot(s, &[*m], slot_of).is_some())).collect();
    if !stray.is_empty() {
        out.push(Item::blank());
        out.push(Item::head("other mods on it (enter: take off)"));
        for m in stray {
            out.push(Item::act(format!("  {}", mod_name(d, t.kind, m)), Act::Detach(m)));
        }
    }
    out.push(Item::blank());
    out.push(Item::styled("more mods: add / remove items, mods tab", ui::dim()));
    out.push(Item::act(Line::styled("[ close ]", ui::accent()), Act::Close));
    out
}

pub fn act(view: &ModsView, state: &ModsState, act: Act, key: Key) -> Out {
    if !matches!(key, Key::Activate) {
        return Out::None;
    }
    match act {
        Act::Close => Out::Close,
        Act::Detach(m) => Out::Do(ModAction::Detach(m)),
        Act::Attach(mod_id, for_id) => {
            // a closed slot can't take a mod
            if let Some(t) = target(view, state) {
                let d = view.details;
                let slot = mod_slot(d, t.kind, mod_id);
                if t.kind == ModKind::Weapon && slot.is_some_and(|s| t.closed.contains(&s)) {
                    return Out::Note("that slot is closed: put on what opens it first".to_string());
                }
            }
            Out::Do(ModAction::Attach { mod_id, for_id })
        }
    }
}
