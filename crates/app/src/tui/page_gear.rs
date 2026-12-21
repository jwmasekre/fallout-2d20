//! The power armor frame and legendary effects in the terminal. A child of
//! `gear_windows`.

use fallout_core::ApparelKind;
use fallout_db::ModKind;
use ratatui::text::{Line, Span};

use super::{apparel_name, legendary_target, piece_at, FrameAction, GearView, LegendaryWindow, FRAME_LIMBS};
use crate::tui::ui::{self, Item, Key};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    GetIn,
    /// A piece on the frame (apparel index).
    Piece(usize),
    RepairAll,
    /// A piece from the inventory: (piece, the one it replaces).
    PutOn(usize, Option<usize>),
    // legendary
    Remove,
    Roll,
    SetRolled,
    Search,
    Set(i64),
    Close,
}

pub enum Out {
    None,
    Frame(FrameAction),
    /// Ask first, then do it.
    Confirm(String, FrameAction),
    /// `Some(effect)` sets, `None` clears.
    Legendary(Option<i64>),
    /// Type an amount of health for this piece.
    PieceHealth(usize),
    Search,
    Close,
}

fn button(text: &str, act: Act) -> Item<Act> {
    Item::act(Line::styled(format!("[ {text} ]"), ui::accent()), act)
}

// ------------------------------------------------------------------ frame

pub fn frame_title(view: &GearView, frame: usize) -> String {
    if view.record.apparel.get(frame).is_some() {
        format!("power armor: {}", apparel_name(view, frame))
    } else {
        "power armor".to_string()
    }
}

pub fn frame_rows(view: &GearView, frame: usize, note: Option<&str>, width: usize) -> Vec<Item<Act>> {
    let mut out: Vec<Item<Act>> = vec![Item::head(frame_title(view, frame)), Item::blank()];
    let Some(owned) = view.record.apparel.get(frame) else {
        out.push(Item::text("that frame is gone"));
        out.push(button("close", Act::Close));
        return out;
    };
    let d = view.details;
    let inside = owned.equipped;
    out.push(Item::act(
        Line::from(vec![
            Span::raw(if inside { "you are in this power armor   " } else { "you are not in this power armor   " }),
            Span::styled(if inside { "[ get out ]" } else { "[ get in ]" }, ui::accent()),
        ]),
        Act::GetIn,
    ));
    if let Some(note) = note {
        out.extend(ui::para(note, width, 0, ui::bad()));
    }
    out.extend(ui::para(
        "while in power armor its pieces replace the damage resistance of the apparel you wear",
        width,
        0,
        ui::dim(),
    ));
    out.push(Item::blank());
    out.push(Item::styled(
        format!("  {:<11}{:<30}{:<16}{}", "location", "piece", "DR ph/en/rad", "health"),
        ui::dim(),
    ));
    for limb in FRAME_LIMBS {
        match piece_at(view, frame, limb) {
            Some(i) => {
                let piece = &view.record.apparel[i];
                let worn = d.worn_piece(piece);
                let dr = worn.map(|p| format!("{}/{}/{}", p.physical, p.energy, p.radiation)).unwrap_or_default();
                let (now, max) = (d.piece_current_health(piece), d.piece_health(piece));
                let broken = d.piece_broken(piece);
                let name = ui::clip(&apparel_name(view, i), 28);
                let line = Line::from(vec![
                    Span::styled(format!("  {:<11}", limb.name()), ui::strong()),
                    Span::raw(format!("{name:<30}")),
                    Span::styled(format!("{dr:<16}"), if broken { ui::bad() } else { ui::base() }),
                    Span::raw(format!("< {now:>2} / {max} >")),
                    Span::styled(if broken { "  broken" } else { "" }, ui::bad()),
                ]);
                let mut detail = format!(
                    "{}\n\nleft: damage   right: repair   enter: type an amount   x: take it off",
                    apparel_name(view, i)
                );
                if !piece.mod_ids.is_empty() {
                    detail.push_str(&format!("\n\n{}", crate::mods_window::apparel_mods_tooltip(d, &piece.mod_ids)));
                }
                out.push(Item::act(line, Act::Piece(i)).detail(detail));
            }
            None => out.push(Item::styled(format!("  {:<11}-", limb.name()), ui::dim())),
        }
    }
    let damaged = view.record.apparel.iter().any(|a| a.on_frame == Some(frame) && a.health_lost > 0);
    if damaged {
        out.push(button("repair all", Act::RepairAll));
    }
    out.push(Item::styled("a piece at 0 health is broken and gives no damage resistance until repaired", ui::dim()));
    out.push(Item::blank());
    out.push(Item::styled("power armor pieces in the inventory (enter: put on / swap in)", ui::strong()));
    let mut any = false;
    for limb in FRAME_LIMBS {
        let free: Vec<usize> = view
            .record
            .apparel
            .iter()
            .enumerate()
            .filter(|(_, a)| a.on_frame.is_none() && !d.frames.contains(&a.apparel_id))
            .filter(|(_, a)| d.apparel.get(&a.apparel_id).is_some_and(|p| p.kind == ApparelKind::PowerArmor && p.covers.contains(&limb)))
            .map(|(i, _)| i)
            .collect();
        let current = piece_at(view, frame, limb);
        for i in free {
            any = true;
            let piece = &view.record.apparel[i];
            let dr = d.worn_piece(piece).map(|p| format!("{}/{}/{}", p.physical, p.energy, p.radiation)).unwrap_or_default();
            let verb = if current.is_some() { "swap in" } else { "put on" };
            out.push(
                Item::act(
                    format!("  {verb}: {}: {}  (DR {dr}, health {}/{})", limb.name(), apparel_name(view, i), d.piece_current_health(piece), d.piece_health(piece)),
                    Act::PutOn(i, current),
                ),
            );
        }
    }
    if !any {
        out.push(Item::styled("  none; add power armor pieces from add / remove items, apparel", ui::dim()));
    }
    out.push(Item::blank());
    out.push(button("close", Act::Close));
    out
}

pub fn frame_act(view: &GearView, frame: usize, act: Act, key: Key) -> Out {
    let activate = matches!(key, Key::Activate);
    match act {
        Act::Close if activate => Out::Close,
        Act::GetIn if activate => {
            let inside = view.record.apparel.get(frame).is_some_and(|a| a.equipped);
            Out::Frame(FrameAction::SetIn(!inside))
        }
        Act::Piece(i) => {
            let Some(piece) = view.record.apparel.get(i) else {
                return Out::None;
            };
            let d = view.details;
            match key {
                Key::Dec if d.piece_current_health(piece) > 0 => {
                    Out::Frame(FrameAction::SetDamage { piece: i, lost: piece.health_lost + 1 })
                }
                Key::Inc if d.piece_current_health(piece) < d.piece_health(piece) => {
                    Out::Frame(FrameAction::SetDamage { piece: i, lost: (piece.health_lost - 1).max(0) })
                }
                Key::Activate => Out::PieceHealth(i),
                Key::Char('x') => Out::Confirm(format!("take {} off the frame", apparel_name(view, i)), FrameAction::Detach(i)),
                _ => Out::None,
            }
        }
        Act::RepairAll if activate => Out::Frame(FrameAction::RepairAll),
        Act::PutOn(piece, replacing) if activate => Out::Frame(FrameAction::Attach { piece, replacing }),
        _ => Out::None,
    }
}

// -------------------------------------------------------------- legendary

pub fn legendary_title(view: &GearView, w: &LegendaryWindow) -> String {
    match legendary_target(view, w) {
        Some((name, _, _)) => format!("legendary: {name}"),
        None => "legendary".to_string(),
    }
}

pub fn legendary_rows(view: &GearView, w: &LegendaryWindow, width: usize) -> Vec<Item<Act>> {
    let mut out: Vec<Item<Act>> = vec![Item::head(legendary_title(view, w)), Item::blank()];
    let Some((_, item_id, current)) = legendary_target(view, w) else {
        out.push(Item::text("that item is gone"));
        out.push(button("close", Act::Close));
        return out;
    };
    let d = view.details;
    let weapon = w.kind == ModKind::Weapon;
    let list = if weapon { &d.weapon_legendary } else { &d.armor_legendary };
    match current.and_then(|c| list.iter().find(|l| l.id == c)) {
        Some(l) => {
            out.push(Item::act(Line::styled(format!("{}   [ remove ]", l.name), ui::strong()), Act::Remove).detail(l.effect.clone()));
            out.extend(ui::para(&l.effect, width, 2, ui::base()));
        }
        None => out.push(Item::styled("no legendary effect", ui::dim())),
    }
    out.push(Item::blank());
    let options = d.legendary_options(weapon, item_id);
    if !options.is_empty() {
        out.push(button(&format!("roll (1 in {})", options.len()), Act::Roll));
    }
    if let Some((n, of, rolled)) = w.rolled {
        if let Some(l) = list.iter().find(|l| l.id == rolled) {
            out.push(Item::text(format!("rolled {n} of {of}: {}", l.name)));
            out.extend(ui::para(&l.effect, width, 2, ui::dim()));
            if current != Some(rolled) {
                out.push(button("set the rolled effect", Act::SetRolled));
            }
        }
    }
    out.push(Item::blank());
    out.push(Item::styled("effects for this item (only one at a time; enter: set / swap)", ui::strong()));
    let text = if w.filter.trim().is_empty() { "(everything)".to_string() } else { w.filter.clone() };
    out.push(Item::act(
        Line::from(vec![Span::styled("search   ", ui::dim()), Span::styled(format!("< {text} >"), ui::strong())]),
        Act::Search,
    ));
    let needle = w.filter.trim().to_lowercase();
    for l in options.iter().copied() {
        if !needle.is_empty() && !l.name.to_lowercase().contains(&needle) && !l.effect.to_lowercase().contains(&needle) {
            continue;
        }
        let mark = if current == Some(l.id) { "* " } else { "  " };
        out.push(Item::act(format!("{mark}{}", l.name), Act::Set(l.id)).detail(format!("{}\n\n{}", l.name, l.effect)));
    }
    out.push(Item::blank());
    out.push(button("close", Act::Close));
    out
}

pub fn legendary_act(view: &GearView, w: &mut LegendaryWindow, act: Act, key: Key) -> Out {
    if !matches!(key, Key::Activate) {
        return Out::None;
    }
    let Some((_, item_id, current)) = legendary_target(view, w) else {
        return Out::Close;
    };
    match act {
        Act::Close => Out::Close,
        Act::Remove => Out::Legendary(None),
        Act::Search => Out::Search,
        Act::Roll => {
            let options = view.details.legendary_options(w.kind == ModKind::Weapon, item_id);
            if !options.is_empty() {
                let n = fallout_core::Rng::from_time().below(options.len() as u32) as usize;
                w.rolled = Some((n + 1, options.len(), options[n].id));
            }
            Out::None
        }
        Act::SetRolled => match w.rolled.take() {
            Some((_, _, id)) if current != Some(id) => Out::Legendary(Some(id)),
            _ => Out::None,
        },
        Act::Set(id) if current != Some(id) => Out::Legendary(Some(id)),
        _ => Out::None,
    }
}

pub fn set_filter(w: &mut LegendaryWindow, text: String) {
    w.filter = text.trim().to_string();
}

pub fn filter(w: &LegendaryWindow) -> String {
    w.filter.clone()
}
