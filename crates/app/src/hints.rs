//! Hints (3.1.1): hovering a number on the sheet shows the rule behind it,
//! clicking opens that rule in the reference (`rules_page.rs`).
//!
//! The rules page publishes what the hints need (`publish`) in egui's
//! memory each frame, so any page can call `hint` without being handed the
//! rules, the house rules and the setting. With hints off nothing is
//! published, and `hint` returns its response untouched.

use std::sync::Arc;

use eframe::egui;
use fallout_core::rules::{self, Section, RULES};
use fallout_db::{ExtraRule, HouseRule};

use crate::scale::px;

/// What the hints draw on besides the core rules.
#[derive(Debug, Default)]
pub struct Notes {
    pub house: Vec<HouseRule>,
    pub extra: Vec<ExtraRule>,
}

fn notes_id() -> egui::Id {
    egui::Id::new("rule_hints_notes")
}

fn goto_id() -> egui::Id {
    egui::Id::new("rule_hints_goto")
}

/// Turn hints on (with these notes) or off for the coming frame.
pub fn publish(ctx: &egui::Context, notes: Option<Arc<Notes>>) {
    ctx.data_mut(|d| match notes {
        Some(n) => d.insert_temp(notes_id(), n),
        None => d.remove::<Arc<Notes>>(notes_id()),
    });
}

/// The entry a hint was clicked for since the last call (`Entry::id`).
pub fn take_goto(ctx: &egui::Context) -> Option<String> {
    ctx.data_mut(|d| d.remove_temp::<String>(goto_id()))
}

fn notes(ctx: &egui::Context) -> Option<Arc<Notes>> {
    ctx.data(|d| d.get_temp(notes_id()))
}

pub fn hints_on(ctx: &egui::Context) -> bool {
    notes(ctx).is_some()
}

/// `Entry::id` of a quality or damage effect from another book.
pub fn extra_id(e: &ExtraRule) -> String {
    format!("extra {} {}", e.effect, e.name)
}

/// The section an entry is listed in, from its id.
pub fn section_of(id: &str) -> Option<Section> {
    if let Some(r) = rules::rule(id) {
        return Some(r.section);
    }
    match id.strip_prefix("extra ")?.split_once(' ')?.0 {
        "true" => Some(Section::Combat),
        _ => Some(Section::Qualities),
    }
}

/// A rule as a tooltip shows it.
struct Shown {
    id: String,
    title: String,
    short: String,
    text: String,
    source: String,
    /// The core rulebook page, 0 for another book.
    page: u16,
    house: Vec<HouseRule>,
}

fn find(id: &str, notes: &Notes) -> Option<Shown> {
    if let Some(r) = rules::rule(id) {
        return Some(Shown {
            id: id.to_string(),
            title: r.title.to_string(),
            short: r.short.to_string(),
            text: r.text.to_string(),
            source: r.reference(),
            page: if r.book() == crate::books::CORE { r.page } else { 0 },
            house: notes.house.iter().filter(|h| h.about.as_deref() == Some(id)).cloned().collect(),
        });
    }
    let e = notes.extra.iter().find(|e| extra_id(e) == id)?;
    Some(Shown {
        id: id.to_string(),
        title: e.name.clone(),
        short: e.text.clone(),
        text: String::new(),
        source: match e.page {
            Some((book, page)) => format!("{} p. {page}", crate::books::book(book).map(|b| b.title).unwrap_or("sourcebook")),
            None => "from another sourcebook".to_string(),
        },
        page: 0,
        house: Vec::new(),
    })
}

/// One rule is shown in full. Several, or one under a line about the
/// character, get a line each, so the tooltip doesn't cover half the sheet;
/// the rest is a click away.
fn tooltip(ui: &mut egui::Ui, lead: &str, shown: &[Shown], click: bool) {
    ui.set_max_width(px(ui, 440.0));
    if !lead.is_empty() {
        ui.label(egui::RichText::new(lead).strong());
        ui.separator();
    }
    let brief = shown.len() > 1 || !lead.is_empty();
    for s in shown {
        let mut line = format!("{}: {}", s.title, s.short);
        if brief && s.page > 0 {
            line.push_str(&format!(" (p.\u{a0}{})", s.page));
        }
        ui.label(line);
        if !brief && !s.text.is_empty() {
            ui.label(&s.text);
        }
        for h in &s.house {
            ui.label(egui::RichText::new(format!("house rule: {}: {}", h.title, h.text)).strong());
        }
        if !brief {
            ui.weak(&s.source);
        }
    }
    if click {
        ui.weak("click for the rules");
    }
}

/// Hovering shows these rules, clicking opens the first in the reference. `lead` is a line about this character, or "".
pub fn hint_with(response: egui::Response, lead: &str, ids: &[&str]) -> egui::Response {
    let ctx = response.ctx.clone();
    let Some(notes) = notes(&ctx) else {
        return response;
    };
    // clickable but not focusable: Tab still goes from button to button
    let response = response.interact(egui::Sense::CLICK);
    if !response.hovered() && !response.clicked() {
        return response;
    }
    let shown: Vec<Shown> = ids.iter().filter_map(|id| find(id, &notes)).collect();
    let Some(first) = shown.first() else {
        return response;
    };
    if response.clicked() {
        ctx.data_mut(|d| d.insert_temp(goto_id(), first.id.clone()));
        ctx.request_repaint();
    }
    response.on_hover_cursor(egui::CursorIcon::Help).on_hover_ui(|ui| tooltip(ui, lead, &shown, true))
}

pub fn hint(response: egui::Response, ids: &[&str]) -> egui::Response {
    hint_with(response, "", ids)
}

/// For something that already does its own thing when clicked (a button):
/// only the tooltip.
pub fn describe(response: egui::Response, ids: &[&str]) -> egui::Response {
    let Some(notes) = notes(&response.ctx) else {
        return response;
    };
    if !response.hovered() {
        return response;
    }
    let shown: Vec<Shown> = ids.iter().filter_map(|id| find(id, &notes)).collect();
    if shown.is_empty() {
        return response;
    }
    response.on_hover_ui(|ui| tooltip(ui, "", &shown, false))
}

/// A cell listing damage effects or qualities (`wrap_list`: comma
/// separated, a name never split over two lines), each with its own hint.
/// `margin` keeps the one-space margins of the other table cells.
/// `why`: where changed ones come from; the list is marked when there's any.
pub fn trait_list(ui: &mut egui::Ui, text: &str, effects: bool, margin: bool, why: &[String]) {
    let marked = |text: String| if why.is_empty() { egui::RichText::new(text) } else { egui::RichText::new(text).underline() };
    let explained = |r: egui::Response| if why.is_empty() { r } else { r.on_hover_text(why.join("\n")) };
    let Some(notes) = notes(ui.ctx()) else {
        explained(ui.label(marked(if margin { crate::widgets::cell(text) } else { text.replace('\n', " ") })));
        return;
    };
    let one = |ui: &mut egui::Ui, item: &str, after: &str| {
        let name = item.trim();
        let id = trait_id(name, effects, &notes);
        let r = explained(ui.label(marked(format!("{name}{after}"))));
        if let Some(id) = id {
            hint(r, &[id.as_str()]);
        }
    };
    if margin {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            for line in text.lines() {
                ui.horizontal(|ui| {
                    // rows as tall as text, not as buttons
                    ui.set_min_height(0.0);
                    ui.spacing_mut().interact_size.y = 0.0;
                    ui.label(" ");
                    let items: Vec<&str> = line.split(',').filter(|s| !s.trim().is_empty()).collect();
                    for (i, item) in items.iter().enumerate() {
                        let last = i + 1 == items.len();
                        one(ui, item, if !last { ", " } else if line.trim_end().ends_with(',') { ", " } else { " " });
                    }
                });
            }
        });
    } else {
        let joined = text.replace('\n', " ");
        let items: Vec<&str> = joined.split(',').filter(|s| !s.trim().is_empty()).collect();
        for (i, item) in items.iter().enumerate() {
            one(ui, item, if i + 1 < items.len() { "," } else { "" });
        }
    }
}

/// The entry for a quality or damage effect by the name a weapon shows
/// ("Piercing 1").
fn trait_id(name: &str, effect: bool, notes: &Notes) -> Option<String> {
    let base = rules::base_name(name);
    let official = RULES
        .iter()
        .filter(|r| if effect { r.group == "damage effects" } else { r.section == Section::Qualities })
        .find(|r| rules::base_name(r.title) == base);
    if let Some(r) = official {
        return Some(r.key.to_string());
    }
    notes.extra.iter().find(|e| e.effect == effect && rules::base_name(&e.name) == base).map(extra_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weapons_words_find_their_rules() {
        let notes = Notes {
            house: vec![],
            extra: vec![
                ExtraRule { name: "Delay (X)".into(), text: "later".into(), effect: false, page: None },
                ExtraRule { name: "Arc".into(), text: "jumps".into(), effect: true, page: None },
            ],
        };
        assert_eq!(trait_id("Piercing 2", true, &notes).as_deref(), Some("fx_piercing"));
        assert_eq!(trait_id("Close Quarters", false, &notes).as_deref(), Some("q_close_quarters"));
        let arc = trait_id("Arc", true, &notes).unwrap();
        assert_eq!(section_of(&arc), Some(Section::Combat));
        let delay = trait_id("Delay (2)", false, &notes).unwrap();
        assert_eq!(section_of(&delay), Some(Section::Qualities));
        assert_eq!(find(&delay, &notes).unwrap().short, "later");
        // an effect isn't looked for among the qualities
        assert_eq!(trait_id("Arc", false, &notes), None);
        assert_eq!(trait_id("Made Up", false, &notes), None);
    }

    #[test]
    fn a_house_rule_shows_in_the_hint() {
        let house = HouseRule { id: 1, section: "luck".into(), about: Some("luck_reroll".into()), title: "Kinder".into(), text: "x".into() };
        let notes = Notes { house: vec![house], extra: vec![] };
        assert_eq!(find("luck_reroll", &notes).unwrap().house.len(), 1);
        assert!(find("luck_deck", &notes).unwrap().house.is_empty());
    }
}
