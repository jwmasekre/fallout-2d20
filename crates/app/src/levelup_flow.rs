//! Level up and de-level: a short walk-through in a window over the sheet.
//! Up: pick a skill to rank up, pick the new perk(s) (with the decision some
//! perks need), review. Down: choose a skill rank and the perk rank(s) to give
//! back, review. Nothing is written until the last step is confirmed.

use eframe::egui;

use crate::scale::px;
use fallout_core::{
    attribute_options, perk_kind, Attribute, CharacterFacts, CharacterRecord, Perk, PerkKind, Skill, SkillPlan, SkilledChoice,
};
pub use fallout_core::{Detail, LevelChange, LevelCtx as FlowCtx, Pick};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Skill,
    Perks,
    Review,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelFlow {
    /// What's chosen so far; the rules for it are in the core.
    pub change: LevelChange,
    step: Step,
    choice: Option<i64>,
    detail: Detail,
    // scratch for the Skilled perk's two forms
    two: bool,
    first: Option<Skill>,
    second: Option<Skill>,
    /// The perk list's filters (only eligible perks to start with).
    filter: fallout_core::PerkFilter,
}

pub enum FlowResult {
    Open,
    Cancel,
    Apply,
    /// Flag or unflag a perk for this character (saved at once).
    ToggleFlag(i64),
}

impl LevelFlow {
    pub fn new(up: bool) -> LevelFlow {
        LevelFlow {
            change: LevelChange::new(up),
            step: Step::Skill,
            choice: None,
            detail: Detail::None,
            two: false,
            first: None,
            second: None,
            filter: fallout_core::PerkFilter { only_eligible: true, ..fallout_core::PerkFilter::default() },
        }
    }

    fn title(&self, record: &CharacterRecord) -> String {
        let what = if self.change.up { "level up" } else { "de-level" };
        format!("{what}: {} -> {}", record.level, self.change.new_level(record))
    }

    fn clear_choice(&mut self) {
        self.choice = None;
        self.detail = Detail::None;
        self.two = false;
        self.first = None;
        self.second = None;
    }
}

fn perk_name(perks: &[Perk], id: i64) -> String {
    perks
        .iter()
        .find(|p| p.id == id)
        .map(|p| p.name.clone())
        .unwrap_or_else(|| format!("perk {id}"))
}

pub fn show(ctx: &egui::Context, fctx: &FlowCtx, flow: &mut LevelFlow) -> FlowResult {
    let mut result = FlowResult::Open;
    let record = fctx.record;
    let title = flow.title(record);
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .min_width(crate::scale::px_ctx(ctx, 720.0).min(ctx.screen_rect().width() - 32.0))
        .show(ctx, |ui| {
            let count = flow.change.perk_count(record);
            let perks_needed = count > 0;
            match flow.step {
                Step::Skill => skill_step(ui, fctx, flow, perks_needed, &mut result),
                Step::Perks => perk_step(ui, fctx, flow, count, &mut result),
                Step::Review => review_step(ui, fctx, flow, perks_needed, &mut result),
            }
        });
    result
}

fn skill_step(ui: &mut egui::Ui, ctx: &FlowCtx, flow: &mut LevelFlow, perks_needed: bool, result: &mut FlowResult) {
    let record = ctx.record;
    let up = flow.change.up;
    ui.label(if up { "choose a skill to raise by one rank" } else { "choose a skill to lower by one rank" });
    ui.add_space(px(ui, 4.0));
    let Some((plan, options)) = flow.change.skills(record) else {
        ui.label("this character has no skills or SPECIAL saved, so it cannot change level");
        if ui.add(crate::widgets::inverted(ui, "close")).clicked() {
            *result = FlowResult::Cancel;
        }
        return;
    };
    if options.is_empty() {
        ui.colored_label(
            egui::Color32::from_rgb(255, 190, 80),
            if up {
                "no skill can be raised at this level"
            } else {
                "no single rank removal fits under the lower level's skill maximum; lower the extra ranks first"
            },
        );
    }
    egui::ScrollArea::vertical().max_height(px(ui, 300.0)).show(ui, |ui| {
        for skill in &options {
            let now = plan.effective(*skill);
            let after = if up { now + 1 } else { now - 1 };
            let text = format!("{:<22} {} -> {}  (max {})", skill.name(), now, after, plan.max_for(*skill));
            if ui.radio(flow.change.skill == Some(*skill), text).clicked() {
                flow.change.skill = Some(*skill);
            }
        }
    });
    ui.add_space(px(ui, 8.0));
    ui.horizontal(|ui| {
        if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
            *result = FlowResult::Cancel;
        }
        if ui.add_enabled(flow.change.skill.is_some(), egui::Button::new("next >")).clicked() {
            flow.step = if perks_needed { Step::Perks } else { Step::Review };
        }
    });
}

fn skill_combo(ui: &mut egui::Ui, label: &str, current: &mut Option<Skill>, options: &[Skill]) {
    egui::ComboBox::from_label(label)
        .selected_text(current.map(|s| s.name()).unwrap_or("choose a skill"))
        .show_ui(ui, |ui| {
            for s in options {
                ui.selectable_value(current, Some(*s), s.name());
            }
        });
}

/// The choice a perk needs, drawn for the selected perk. Sets `flow.detail`.
fn detail_ui(ui: &mut egui::Ui, flow: &mut LevelFlow, id: i64, working: &CharacterRecord, plan: &SkillPlan) {
    let up = flow.change.up;
    match perk_kind(id) {
        PerkKind::Plain => flow.detail = Detail::None,
        PerkKind::IntenseTraining => {
            ui.label(if up { "attribute to raise by one:" } else { "attribute to lower by one:" });
            let special = working.special;
            let options = attribute_options(up, working);
            for a in Attribute::ALL {
                let value = special.map(|s| s[a]).unwrap_or(0);
                let enabled = options.contains(&a);
                let target = if up { value + 1 } else { value - 1 };
                ui.add_enabled_ui(enabled, |ui| {
                    if ui
                        .radio(flow.detail == Detail::Attribute(a), format!("{}: {} -> {}", a.name(), value, target))
                        .clicked()
                    {
                        flow.detail = Detail::Attribute(a);
                    }
                });
            }
            if matches!(flow.detail, Detail::Attribute(Attribute::Intelligence)) {
                ui.label("this changes the skill points a character built from scratch would have; it does not change ranks already spent");
            }
        }
        PerkKind::Skilled => {
            if up {
                if ui.radio_value(&mut flow.two, false, "+2 ranks in one skill").changed() {
                    flow.second = None;
                }
                ui.radio_value(&mut flow.two, true, "+1 rank in each of two skills");
                let options = plan.skilled_options(if flow.two { 1 } else { 2 });
                skill_combo(ui, "skill", &mut flow.first, &options);
                if flow.two {
                    let others: Vec<Skill> = options.iter().copied().filter(|s| Some(*s) != flow.first).collect();
                    skill_combo(ui, "second skill", &mut flow.second, &others);
                }
                flow.detail = match (flow.two, flow.first, flow.second) {
                    (false, Some(a), _) => Detail::Skilled(SkilledChoice::One(a)),
                    (true, Some(a), Some(b)) if a != b => Detail::Skilled(SkilledChoice::Two(a, b)),
                    _ => Detail::None,
                };
            } else {
                ui.label("selection to undo:");
                for (i, choice) in plan.skilled_choices().iter().enumerate() {
                    let text = choice.label();
                    if ui.radio(flow.detail == Detail::Undo(i), text).clicked() {
                        flow.detail = Detail::Undo(i);
                    }
                }
            }
        }
        PerkKind::Tag => {
            if up {
                ui.label("skill to tag:");
                flow.first = flow.first.filter(|s| plan.perk_tag_options().contains(s));
                skill_combo(ui, "skill", &mut flow.first, &plan.perk_tag_options());
                flow.detail = flow.first.map(Detail::Tag).unwrap_or(Detail::None);
            } else {
                ui.label("this removes the last tag Tag! gave");
                flow.detail = Detail::None;
            }
        }
        PerkKind::Either(a, b) => {
            if up {
                for (i, label) in [a, b].into_iter().enumerate() {
                    if ui.radio(flow.detail == Detail::Option(i), label).clicked() {
                        flow.detail = Detail::Option(i);
                    }
                }
            } else {
                let current = working
                    .perk_choices
                    .iter()
                    .find(|(pid, _)| *pid == id)
                    .map(|(_, t)| t.as_str())
                    .unwrap_or("none");
                ui.label(format!("this removes your choice: {current}"));
                flow.detail = Detail::None;
            }
        }
    }
}

/// Is the chosen decision complete for this perk?
fn detail_ready(flow: &LevelFlow, id: i64) -> bool {
    let up = flow.change.up;
    match perk_kind(id) {
        PerkKind::Plain => true,
        PerkKind::IntenseTraining => matches!(flow.detail, Detail::Attribute(_)),
        PerkKind::Skilled => {
            if up {
                matches!(flow.detail, Detail::Skilled(_))
            } else {
                matches!(flow.detail, Detail::Undo(_))
            }
        }
        PerkKind::Tag => !up || matches!(flow.detail, Detail::Tag(_)),
        PerkKind::Either(..) => !up || matches!(flow.detail, Detail::Option(_)),
    }
}

fn perk_step(ui: &mut egui::Ui, ctx: &FlowCtx, flow: &mut LevelFlow, count: usize, result: &mut FlowResult) {
    let record = ctx.record;
    let up = flow.change.up;
    ui.label(format!(
        "{} {} of {}",
        if up { "perk" } else { "give back perk" },
        (flow.change.picks.len() + 1).min(count),
        count
    ));
    for pick in &flow.change.picks {
        ui.label(format!(
            "  {} {}{}",
            if up { "+" } else { "-" },
            perk_name(ctx.perks, pick.id),
            pick.describe()
        ));
    }
    ui.add_space(px(ui, 4.0));

    // the character as it stands with the picks so far, at the new level
    let Some(now) = flow.change.working(ctx) else { return };
    let (working, plan, options) = (&now.record, &now.plan, &now.options);

    if !flow.change.done_picking(record) {
        if options.is_empty() {
            ui.colored_label(
                egui::Color32::from_rgb(255, 190, 80),
                if up { "no perk can be taken right now" } else { "no perk can be given back right now" },
            );
        }
        if let Some(c) = flow.choice {
            if !options.contains(&c) {
                flow.clear_choice();
            }
        }
        if up {
            perk_cards(ui, ctx, flow, options, working, &now.facts, result);
        } else {
            egui::ScrollArea::vertical().max_height(px(ui, 240.0)).show(ui, |ui| {
                for id in options {
                    let Some(perk) = ctx.perks.iter().find(|p| p.id == *id) else {
                        continue;
                    };
                    let rank = working.perks.iter().find(|(pid, _)| pid == id).map(|(_, n)| *n).unwrap_or(0);
                    let text = if perk.ranks > 1 {
                        format!("{} (rank {} -> {})", perk.name, rank, rank.saturating_sub(1))
                    } else {
                        perk.name.clone()
                    };
                    if ui.radio(flow.choice == Some(*id), text).clicked() && flow.choice != Some(*id) {
                        flow.clear_choice();
                        flow.choice = Some(*id);
                    }
                    let short: String = perk.description.chars().take(180).collect();
                    ui.label(egui::RichText::new(short).weak().small());
                }
            });
        }
        if let Some(id) = flow.choice {
            ui.separator();
            detail_ui(ui, flow, id, working, plan);
        }
        let ready = flow.choice.map(|id| detail_ready(flow, id)).unwrap_or(false);
        if ui
            .add_enabled(ready, egui::Button::new(if up { "take this perk" } else { "give this perk back" }))
            .clicked()
        {
            if let Some(id) = flow.choice {
                let mut trial = flow.change.clone();
                trial.picks.push(Pick { id, detail: flow.detail });
                match trial.apply(record) {
                    Ok(_) => {
                        flow.change = trial;
                        flow.clear_choice();
                    }
                    Err(message) => {
                        ui.colored_label(egui::Color32::from_rgb(255, 120, 100), message);
                    }
                }
            }
        }
    }
    ui.add_space(px(ui, 8.0));
    ui.horizontal(|ui| {
        if ui.add(crate::widgets::inverted(ui, "< back")).clicked() {
            flow.step = Step::Skill;
        }
        if ui.add_enabled(!flow.change.picks.is_empty(), egui::Button::new("undo last pick")).clicked() {
            flow.change.picks.pop();
            flow.clear_choice();
        }
        if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
            *result = FlowResult::Cancel;
        }
        if ui.add_enabled(flow.change.done_picking(record), egui::Button::new("next >")).clicked() {
            flow.step = Step::Review;
        }
    });
}

fn review_step(ui: &mut egui::Ui, ctx: &FlowCtx, flow: &mut LevelFlow, perks_needed: bool, result: &mut FlowResult) {
    let record = ctx.record;
    let up = flow.change.up;
    ui.label(egui::RichText::new("review").strong());
    ui.label(format!("level {} -> {}", record.level, flow.change.new_level(record)));
    if let (Some(skill), Some(ranks)) = (flow.change.skill, record.skill_ranks) {
        let before = ranks[skill];
        let after = if up { before + 1 } else { before - 1 };
        ui.label(format!("{}: {} -> {} ranks", skill.name(), before, after));
    }
    for pick in &flow.change.picks {
        ui.label(format!(
            "{} {}{}",
            if up { "+ perk:" } else { "- perk:" },
            perk_name(ctx.perks, pick.id),
            pick.describe()
        ));
    }
    if !up {
        ui.add_space(px(ui, 4.0));
        ui.label(egui::RichText::new("xp is not changed; remove it separately if needed").weak());
    }

    // the finished character must still satisfy every perk it keeps
    let problem = flow.change.problem(ctx);
    if let Some(p) = &problem {
        ui.add_space(px(ui, 4.0));
        ui.colored_label(egui::Color32::from_rgb(255, 120, 100), p.as_str());
    }
    ui.add_space(px(ui, 8.0));
    ui.horizontal(|ui| {
        if ui.add(crate::widgets::inverted(ui, "< back")).clicked() {
            flow.step = if perks_needed { Step::Perks } else { Step::Skill };
        }
        if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
            *result = FlowResult::Cancel;
        }
        let label = if up { "accept level up" } else { "accept de-level" };
        if ui.add_enabled(problem.is_none(), egui::Button::new(label)).clicked() {
            *result = FlowResult::Apply;
        }
    });
}

/// Levelling up: the filter boxes, the tint key, and every perk the
/// filters let through as a tinted card. Takeable perks have a radio button
/// to choose them; the rest are grayed out with the reasons on hover. Each
/// card has a flag / unflag button.
fn perk_cards(
    ui: &mut egui::Ui,
    ctx: &FlowCtx,
    flow: &mut LevelFlow,
    options: &[i64],
    working: &CharacterRecord,
    facts: &CharacterFacts,
    result: &mut FlowResult,
) {
    use crate::perk_page::{filter_ui, legend, CardState, FLAGGED_STROKE};
    let publications = ctx.perks.iter().any(|p| p.is_read() && options.contains(&p.id));
    filter_ui(ui, &mut flow.filter, publications);
    legend(ui);
    ui.separator();
    let picks_left = !flow.change.done_picking(ctx.record);
    egui::ScrollArea::vertical().max_height(px(ui, 420.0)).auto_shrink([false, true]).show(ui, |ui| {
        let mut shown = 0;
        for perk in ctx.perks {
            let rank = working.perks.iter().find(|(pid, _)| *pid == perk.id).map(|(_, n)| *n).unwrap_or(0);
            let eligible = options.contains(&perk.id);
            let flagged = ctx.record.flagged.contains(&perk.id);
            if !flow.filter.matches(perk, rank, eligible, flagged) {
                continue;
            }
            shown += 1;
            let state = if eligible {
                if picks_left { CardState::Eligible } else { CardState::NoPicks }
            } else if rank > 0 {
                CardState::Taken
            } else {
                CardState::Blocked
            };
            let mut frame = egui::Frame::group(ui.style()).fill(state.fill());
            if flagged {
                frame = frame.stroke(egui::Stroke::new(2.0_f32, FLAGGED_STROKE));
            }
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let text = if perk.ranks > 1 {
                        format!("{} (rank {} -> {})", perk.name, rank, rank + 1)
                    } else {
                        perk.name.clone()
                    };
                    let radio = ui.add_enabled(eligible, egui::RadioButton::new(flow.choice == Some(perk.id), text));
                    if radio.clicked() && flow.choice != Some(perk.id) {
                        flow.clear_choice();
                        flow.choice = Some(perk.id);
                    }
                    if !eligible {
                        let reasons: Vec<String> = fallout_core::check_take(perk, facts, ctx.books).iter().map(|b| b.to_string()).collect();
                        let why = if reasons.is_empty() { "can't be taken now".to_string() } else { reasons.join("\n") };
                        radio.on_disabled_hover_text(why);
                    }
                    ui.label(egui::RichText::new(format!("[{}]", state.label())).weak());
                    if ui.small_button(if flagged { "unflag" } else { "flag" }).clicked() {
                        *result = FlowResult::ToggleFlag(perk.id);
                    }
                });
                ui.label(egui::RichText::new(fallout_core::perks::render_description(&perk.description, rank)).weak());
            });
        }
        if shown == 0 {
            ui.label("no perks match these filters");
        }
    });
}

#[cfg(computer)]
#[path = "tui/page_levelup.rs"]
pub(crate) mod tui;
