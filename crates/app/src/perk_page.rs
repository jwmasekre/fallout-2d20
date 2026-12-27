//! The perk list: counters, filter boxes, perks grouped by sourcebook, and
//! the take / drop / flag buttons. It only reports what the player clicked;
//! `creation.rs` applies it (and runs any pop-up the perk needs).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use eframe::egui;

use crate::scale::px;
use fallout_core::perks::render_description;
use fallout_core::{check_take, Attribute, Blocker, CharacterFacts, Limit, Perk, PerkFilter, Requirement};
use fallout_db::SourcebookRow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerkAction {
    Take(i64),
    Drop(i64),
    Flag(i64),
}

/// Everything the list needs to draw itself.
pub struct PerkView<'a> {
    pub perks: &'a [Perk],
    pub sourcebooks: &'a [SourcebookRow],
    pub enabled_books: &'a HashSet<i64>,
    pub facts: &'a CharacterFacts,
    pub ranks: &'a BTreeMap<i64, u32>,
    pub flagged: &'a BTreeSet<i64>,
    pub picks_total: u32,
    pub picks_taken: u32,
    /// Taken perks that no longer qualify, with the reasons.
    pub invalid: &'a [(i64, Vec<Blocker>)],
}

pub(crate) fn requirement_text(perk: &Perk) -> String {
    let parts: Vec<String> = perk
        .requirements
        .iter()
        .map(|r| match r {
            Requirement::Attribute(a, n) => format!("{} {}", a.abbreviation(), n),
            Requirement::Book => "book read".to_string(),
            Requirement::Magazine => "magazine read since the last level".to_string(),
            Requirement::Other(text) => text.clone(),
        })
        .collect();
    parts.join(", ")
}

pub(crate) fn limit_text(perk: &Perk) -> String {
    let parts: Vec<String> = perk
        .limits
        .iter()
        .map(|l| match l {
            Limit::NotRobot => "not robots".to_string(),
            Limit::NotGhoul => "not ghouls".to_string(),
            Limit::NotRadImmune => "not rad-immune characters".to_string(),
            Limit::NoCompanion => "not with a companion".to_string(),
            Limit::ExcludedByPerk(name) => format!("not with {name}"),
            Limit::Other(text) => text.clone(),
        })
        .collect();
    parts.join(", ")
}

pub fn show(ui: &mut egui::Ui, view: &PerkView, filter: &mut PerkFilter) -> Option<PerkAction> {
    let mut action = None;
    let picks_left = view.picks_total.saturating_sub(view.picks_taken);

    ui.heading("perk select");
    ui.add_space(px(ui, 6.0));
    ui.label(
        egui::RichText::new(format!(
            "perks taken: {} of {} ({} remaining)",
            view.picks_taken, view.picks_total, picks_left
        ))
        .strong(),
    );
    if view.picks_taken > view.picks_total {
        ui.label("more perks are taken than the character is owed: drop some");
    }
    for (perk_id, blockers) in view.invalid {
        if let Some(perk) = view.perks.iter().find(|p| p.id == *perk_id) {
            let reasons: Vec<String> = blockers.iter().map(|b| b.to_string()).collect();
            ui.colored_label(
                egui::Color32::from_rgb(255, 110, 90),
                format!("{} no longer qualifies: {}", perk.name, reasons.join("; ")),
            );
        }
    }
    ui.add_space(px(ui, 6.0));

    // ---- filters
    let publications = view.perks.iter().any(|p| p.is_read() && check_take(p, view.facts, view.enabled_books).is_empty());
    filter_ui(ui, filter, publications);
    legend(ui);
    ui.separator();

    // ---- the list, one section per sourcebook
    for book in view.sourcebooks {
        let book_enabled = view.enabled_books.contains(&book.id);
        let mut visible: Vec<(&Perk, Vec<Blocker>)> = Vec::new();
        for perk in view.perks.iter().filter(|p| p.sourcebook_id == book.id) {
            let taken = view.ranks.get(&perk.id).copied().unwrap_or(0);
            let blockers = check_take(perk, view.facts, view.enabled_books);
            let flagged = view.flagged.contains(&perk.id);
            if filter.matches(perk, taken, blockers.is_empty(), flagged) {
                visible.push((perk, blockers));
            }
        }
        if visible.is_empty() {
            continue;
        }
        let title = if book_enabled {
            format!("{} ({})", book.name, visible.len())
        } else {
            format!("{} ({}) - disabled for this party", book.name, visible.len())
        };
        egui::CollapsingHeader::new(egui::RichText::new(title).strong())
            .id_salt(("perk_book", book.id))
            .default_open(true)
            .show(ui, |ui| {
                for (perk, blockers) in &visible {
                    if let Some(a) = perk_card(ui, perk, blockers, view, picks_left, book, book_enabled) {
                        action = Some(a);
                    }
                }
            });
    }
    action
}

/// The filter boxes: taken / eligible / flagged, and the attribute boxes.
/// `publications`: they can take a perk from something they read.
pub fn filter_ui(ui: &mut egui::Ui, filter: &mut PerkFilter, publications: bool) {
    filter.offer_publications(publications);
    ui.horizontal_wrapped(|ui| {
        let mut show_taken = filter.show_taken;
        if ui.checkbox(&mut show_taken, "show taken").changed() {
            filter.set_show_taken(show_taken);
        }
        let mut only_taken = filter.only_taken;
        if ui.checkbox(&mut only_taken, "only taken").changed() {
            filter.set_only_taken(only_taken);
        }
        ui.checkbox(&mut filter.only_eligible, "only eligible");
        ui.checkbox(&mut filter.only_flagged, "only flagged");
        if publications {
            ui.checkbox(&mut filter.only_publications, "only publications").on_hover_text("perks they can take now from the books and magazines they've read");
        }
        ui.checkbox(&mut filter.unread_magazines, "unread magazines").on_hover_text("perks from magazines they haven't read since the last level");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("requires:");
        for a in Attribute::ALL {
            let mut on = filter.attribute(a);
            if ui.checkbox(&mut on, a.abbreviation()).changed() {
                filter.set_attribute(a, on);
            }
        }
        ui.checkbox(&mut filter.no_requirement, "X");
    });
}

/// What a perk card is tinted for. The tints are see-through, so they sit
/// on top of whichever theme is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardState {
    /// Taken at least once.
    Taken,
    /// Could be taken now.
    Eligible,
    /// Qualifies, but every perk pick is used.
    NoPicks,
    /// Requirements or limits are not met, or the sourcebook is off.
    Blocked,
    /// Taken, but the character no longer qualifies.
    Invalid,
}

pub const FLAGGED_STROKE: egui::Color32 = egui::Color32::from_rgb(230, 190, 60);

impl CardState {
    pub fn fill(self) -> egui::Color32 {
        match self {
            CardState::Taken => egui::Color32::from_rgba_unmultiplied(70, 190, 100, 26),
            CardState::Eligible => egui::Color32::from_rgba_unmultiplied(80, 150, 230, 20),
            CardState::NoPicks => egui::Color32::from_rgba_unmultiplied(220, 190, 70, 14),
            CardState::Blocked => egui::Color32::from_rgba_unmultiplied(120, 120, 120, 12),
            CardState::Invalid => egui::Color32::from_rgba_unmultiplied(230, 80, 60, 38),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CardState::Taken => "taken",
            CardState::Eligible => "eligible",
            CardState::NoPicks => "eligible, no picks left",
            CardState::Blocked => "not eligible",
            CardState::Invalid => "no longer qualifies",
        }
    }
}

pub fn legend(ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.label("key:");
        for state in [CardState::Taken, CardState::Eligible, CardState::NoPicks, CardState::Blocked, CardState::Invalid] {
            ui.label(
                egui::RichText::new(format!(" {} ", state.label()))
                    .background_color(state.fill()),
            );
        }
        ui.label(egui::RichText::new(" flagged ").background_color(egui::Color32::TRANSPARENT).underline());
    });
}

fn perk_card(
    ui: &mut egui::Ui,
    perk: &Perk,
    blockers: &[Blocker],
    view: &PerkView,
    picks_left: u32,
    book: &SourcebookRow,
    book_enabled: bool,
) -> Option<PerkAction> {
    let taken = view.ranks.get(&perk.id).copied().unwrap_or(0);
    let flagged = view.flagged.contains(&perk.id);
    let mut action = None;

    let invalid = view.invalid.iter().any(|(id, _)| *id == perk.id);
    let state = if invalid {
        CardState::Invalid
    } else if taken > 0 {
        CardState::Taken
    } else if !blockers.is_empty() || !book_enabled {
        CardState::Blocked
    } else if picks_left == 0 {
        CardState::NoPicks
    } else {
        CardState::Eligible
    };
    let mut frame = egui::Frame::group(ui.style()).fill(state.fill());
    if flagged {
        frame = frame.stroke(egui::Stroke::new(2.0_f32, FLAGGED_STROKE));
    }
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(perk.name.as_str()).strong());
            ui.label(egui::RichText::new(format!("[{}]", state.label())).weak());
            if !book_enabled {
                ui.label(
                    egui::RichText::new(format!("(disabled: {} is off for this party)", book.name)).weak(),
                );
            }
            if flagged {
                ui.label(egui::RichText::new("[flagged]").weak());
            }
        });

        let levels: Vec<String> = perk.rank_levels().iter().map(|l| l.to_string()).collect();
        ui.label(
            egui::RichText::new(format!(
                "levels: {}   ranks taken: {}/{}",
                levels.join(" / "),
                taken,
                perk.ranks
            ))
            .weak(),
        );
        ui.label(render_description(&perk.description, taken));

        let requirements = requirement_text(perk);
        if !requirements.is_empty() {
            ui.label(egui::RichText::new(format!("requires: {requirements}")).weak());
        }
        let limits = limit_text(perk);
        if !limits.is_empty() {
            ui.label(egui::RichText::new(format!("limits: {limits}")).weak());
        }

        crate::books::line(ui, "perks", perk.id);

        ui.horizontal(|ui| {
            let can_take = blockers.is_empty() && picks_left > 0;
            let take_label = if taken == 0 { "take" } else { "rank+" };
            let take = ui.add_enabled(can_take, egui::Button::new(take_label));
            if can_take {
                if take.clicked() {
                    action = Some(PerkAction::Take(perk.id));
                }
            } else {
                let mut reasons: Vec<String> = blockers.iter().map(|b| b.to_string()).collect();
                if blockers.is_empty() && picks_left == 0 {
                    reasons.push("no perk picks left".to_string());
                }
                take.on_disabled_hover_text(reasons.join("\n"));
            }

            let drop_label = if taken > 1 { "rank-" } else { "drop" };
            if ui.add_enabled(taken > 0, egui::Button::new(drop_label)).clicked() {
                action = Some(PerkAction::Drop(perk.id));
            }
            if ui.button(if flagged { "unflag" } else { "flag" }).clicked() {
                action = Some(PerkAction::Flag(perk.id));
            }
        });
    });
    action
}
