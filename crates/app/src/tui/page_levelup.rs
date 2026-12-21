//! Level up and de-level in the terminal. A child of `levelup_flow`, so the
//! steps, checks and the final `apply` are the GUI's own.

use fallout_core::{
    droppable_perks, invalid_taken, lowerable_skills, perk_kind, raisable_skills, takeable_perks, Attribute,
    AttributeLimits, CharacterRecord, PerkKind, Skill, SkillPlan, SkilledChoice,
};
use ratatui::text::{Line, Span};

use super::{
    apply, describe_detail, detail_ready, facts_of, kind_feasible, kind_of, perk_name, plan_for, Detail, FlowCtx, FlowKind,
    LevelFlow, Pick, Step,
};
use crate::perk_page::CardState;
use crate::tui::ui::{self, Item, Key, Picker};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Skill(Skill),
    Perk(i64),
    Filters,
    Attr(Attribute),
    SkilledTwo,
    SkilledFirst,
    SkilledSecond,
    Undo(usize),
    TagSkill,
    Option(usize),
    Take,
    UndoLast,
    Next,
    Back,
    Cancel,
    Accept,
}

/// Which skill a picker is choosing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickFor {
    First,
    Second,
    Tag,
}

pub enum Out {
    None,
    Cancel,
    Apply,
    ToggleFlag(i64),
    Filters,
    /// Open this picker; its choice goes to `picked`.
    Pick(Picker, PickFor, Vec<Skill>),
    Note(String),
}

pub fn title(flow: &LevelFlow, record: &CharacterRecord) -> String {
    match flow.kind {
        FlowKind::Up => format!("level up: {} -> {}", record.level, flow.new_level),
        FlowKind::Down => format!("de-level: {} -> {}", record.level, flow.new_level),
    }
}

fn button(text: &str, act: Act) -> Item<Act> {
    Item::act(Line::styled(format!("[ {text} ]"), ui::accent()), act)
}

/// The working character, its plan at the new level, and the perks that
/// can be taken (or given back) next.
fn working(ctx: &FlowCtx, flow: &LevelFlow) -> (CharacterRecord, Option<SkillPlan>, Vec<i64>, Option<fallout_core::CharacterFacts>) {
    let record = ctx.record;
    let up = flow.kind == FlowKind::Up;
    let working = apply(record, flow).unwrap_or_else(|_| record.clone());
    let facts = facts_of(&working, ctx.perks).map(|mut f| {
        f.level = flow.new_level;
        f
    });
    let plan = plan_for(&working, flow.new_level);
    let options: Vec<i64> = match (&facts, &plan) {
        (Some(f), Some(p)) => {
            let base = if up { takeable_perks(ctx.perks, f, ctx.books) } else { droppable_perks(ctx.perks, f, ctx.books) };
            base.into_iter().filter(|id| kind_feasible(up, *id, &working, p)).collect()
        }
        _ => Vec::new(),
    };
    (working, plan, options, facts)
}

/// Fills `flow.detail` from the skill choices so far (the GUI does this
/// as it draws the boxes).
fn sync_detail(flow: &mut LevelFlow, id: i64, plan: &SkillPlan) {
    let up = flow.kind == FlowKind::Up;
    match perk_kind(id) {
        PerkKind::Plain => flow.detail = Detail::None,
        PerkKind::Skilled if up => {
            flow.detail = match (flow.two, flow.first, flow.second) {
                (false, Some(a), _) => Detail::Skilled(SkilledChoice::One(a)),
                (true, Some(a), Some(b)) if a != b => Detail::Skilled(SkilledChoice::Two(a, b)),
                _ => Detail::None,
            }
        }
        PerkKind::Tag if up => {
            flow.first = flow.first.filter(|s| plan.perk_tag_options().contains(s));
            flow.detail = flow.first.map(Detail::Tag).unwrap_or(Detail::None);
        }
        PerkKind::Tag | PerkKind::Either(..) if !up => flow.detail = Detail::None,
        _ => {}
    }
}

pub fn rows(flow: &mut LevelFlow, ctx: &FlowCtx, width: usize) -> Vec<Item<Act>> {
    let record = ctx.record;
    let up = flow.kind == FlowKind::Up;
    let count = flow.perk_count(record);
    let mut out: Vec<Item<Act>> = Vec::new();
    out.push(Item::head(title(flow, record)));
    out.push(Item::blank());
    match flow.step {
        Step::Skill => {
            out.push(Item::styled(
                if up { "choose a skill to raise by one rank" } else { "choose a skill to lower by one rank" },
                ui::strong(),
            ));
            let Some(plan) = plan_for(record, flow.new_level) else {
                out.push(Item::styled("this character has no skills or SPECIAL saved, so it cannot change level", ui::bad()));
                out.push(button("close", Act::Cancel));
                return out;
            };
            let options = if up { raisable_skills(&plan) } else { lowerable_skills(&plan) };
            if options.is_empty() {
                out.extend(ui::para(
                    if up {
                        "no skill can be raised at this level"
                    } else {
                        "no single rank removal fits under the lower level's skill maximum; lower the extra ranks first"
                    },
                    width,
                    0,
                    ui::warn(),
                ));
            }
            for skill in &options {
                let now = plan.effective(*skill);
                let after = if up { now + 1 } else { now - 1 };
                let text = format!(
                    "({}) {:<22} {} -> {}  (max {})",
                    if flow.skill == Some(*skill) { '*' } else { ' ' },
                    skill.name(),
                    now,
                    after,
                    plan.max_for(*skill)
                );
                out.push(Item::act(text, Act::Skill(*skill)));
            }
            out.push(Item::blank());
            out.push(button("cancel", Act::Cancel));
            if flow.skill.is_some() {
                out.push(button("next >", Act::Next));
            }
        }
        Step::Perks => perk_rows(&mut out, flow, ctx, count, width),
        Step::Review => {
            out.push(Item::styled("review", ui::strong()));
            out.push(Item::text(format!("level {} -> {}", record.level, flow.new_level)));
            if let (Some(skill), Some(ranks)) = (flow.skill, record.skill_ranks) {
                let before = ranks[skill];
                let after = if up { before + 1 } else { before - 1 };
                out.push(Item::text(format!("{}: {} -> {} ranks", skill.name(), before, after)));
            }
            for pick in &flow.perks {
                out.push(Item::text(format!(
                    "{} {}{}",
                    if up { "+ perk:" } else { "- perk:" },
                    perk_name(ctx.perks, pick.id),
                    describe_detail(&pick.detail, pick.id)
                )));
            }
            if !up {
                out.push(Item::styled("xp is not changed; remove it separately if needed", ui::dim()));
            }
            let problem = review_problem(flow, ctx);
            if let Some(p) = &problem {
                out.push(Item::blank());
                out.extend(ui::para(p, width, 0, ui::bad()));
            }
            out.push(Item::blank());
            out.push(button("< back", Act::Back));
            out.push(button("cancel", Act::Cancel));
            if problem.is_none() {
                out.push(button(if up { "accept level up" } else { "accept de-level" }, Act::Accept));
            }
        }
    }
    out
}

fn review_problem(flow: &LevelFlow, ctx: &FlowCtx) -> Option<String> {
    match apply(ctx.record, flow) {
        Err(message) => Some(message),
        Ok(done) => {
            let mut facts = facts_of(&done, ctx.perks)?;
            facts.level = flow.new_level;
            let bad = invalid_taken(ctx.perks, &facts, ctx.books);
            if bad.is_empty() {
                None
            } else {
                let names: Vec<String> = bad.iter().map(|(id, _)| perk_name(ctx.perks, *id)).collect();
                Some(format!("these perks would no longer qualify: {}", names.join(", ")))
            }
        }
    }
}

fn perk_rows(out: &mut Vec<Item<Act>>, flow: &mut LevelFlow, ctx: &FlowCtx, count: usize, width: usize) {
    let record = ctx.record;
    let up = flow.kind == FlowKind::Up;
    out.push(Item::styled(
        format!("{} {} of {}", if up { "perk" } else { "give back perk" }, (flow.perks.len() + 1).min(count), count),
        ui::strong(),
    ));
    for pick in &flow.perks {
        out.push(Item::text(format!(
            "  {} {}{}",
            if up { "+" } else { "-" },
            perk_name(ctx.perks, pick.id),
            describe_detail(&pick.detail, pick.id)
        )));
    }
    let (working, plan, options, facts) = working(ctx, flow);
    let picking = !flow.done_picking(record);
    if picking {
        if let Some(c) = flow.choice {
            if !options.contains(&c) {
                flow.clear_choice();
            }
        }
        if let (Some(id), Some(plan)) = (flow.choice, plan.as_ref()) {
            sync_detail(flow, id, plan);
        }
        // the decision for the chosen perk, then the button, then the list
        if let (Some(id), Some(plan)) = (flow.choice, plan.as_ref()) {
            out.push(Item::blank());
            out.push(Item::styled(
                format!("{}: {}", if up { "taking" } else { "giving back" }, perk_name(ctx.perks, id)),
                ui::head(),
            ));
            detail_rows(out, flow, id, &working, plan);
            if detail_ready(flow, id) {
                out.push(button(if up { "take this perk" } else { "give this perk back" }, Act::Take));
            }
        }
        out.push(Item::blank());
        if options.is_empty() {
            out.push(Item::styled(
                if up { "no perk can be taken right now" } else { "no perk can be given back right now" },
                ui::warn(),
            ));
        }
        if up {
            let f = &flow.filter;
            let mut on: Vec<&str> = Vec::new();
            if f.only_eligible {
                on.push("eligible only");
            }
            if f.only_taken {
                on.push("taken only");
            }
            if f.only_flagged {
                on.push("flagged only");
            }
            if !f.show_taken {
                on.push("hiding taken");
            }
            let off: Vec<&str> =
                Attribute::ALL.iter().filter(|a| !f.attribute(**a)).map(|a| a.abbreviation()).collect();
            let mut text = if on.is_empty() { "all perks".to_string() } else { on.join(", ") };
            if !off.is_empty() {
                text.push_str(&format!("; hiding {}", off.join(" ")));
            }
            if !f.no_requirement {
                text.push_str("; hiding no-requirement perks");
            }
            out.push(Item::act(Line::styled(format!("[ filters: {text} ]"), ui::accent()), Act::Filters));
            let mut shown = 0;
            for perk in ctx.perks {
                let rank = working.perks.iter().find(|(pid, _)| *pid == perk.id).map(|(_, n)| *n).unwrap_or(0);
                let eligible = options.contains(&perk.id);
                let flagged = record.flagged.contains(&perk.id);
                if !flow.filter.matches(perk, rank, eligible, flagged) {
                    continue;
                }
                shown += 1;
                let state = if eligible {
                    if picking { CardState::Eligible } else { CardState::NoPicks }
                } else if rank > 0 {
                    CardState::Taken
                } else {
                    CardState::Blocked
                };
                let name = if perk.ranks > 1 {
                    format!("{} (rank {} -> {})", perk.name, rank, rank + 1)
                } else {
                    perk.name.clone()
                };
                let mark = if flow.choice == Some(perk.id) { '*' } else { ' ' };
                let style = match state {
                    CardState::Eligible => ui::base(),
                    CardState::Taken => ui::accent(),
                    _ => ui::dim(),
                };
                let line = Line::from(vec![
                    Span::styled(format!("({mark}) {}{name}", if flagged { "! " } else { "" }), style),
                    Span::styled(format!("  [{}]", state.label()), ui::dim()),
                ]);
                let mut detail = fallout_core::perks::render_description(&perk.description, rank);
                if !eligible {
                    let reasons: Vec<String> = facts
                        .as_ref()
                        .map(|f| fallout_core::check_take(perk, f, ctx.books).iter().map(|b| b.to_string()).collect())
                        .unwrap_or_default();
                    let why = if reasons.is_empty() { "can't be taken now".to_string() } else { reasons.join("\n") };
                    detail.push_str(&format!("\n\nnot eligible:\n{why}"));
                }
                detail.push_str(&format!(
                    "\n\nenter: choose this perk   f: {}",
                    if flagged { "unflag" } else { "flag (marked !)" }
                ));
                out.push(Item::act(line, Act::Perk(perk.id)).detail(detail));
            }
            if shown == 0 {
                out.push(Item::styled("no perks match these filters", ui::dim()));
            }
        } else {
            for id in &options {
                let Some(perk) = ctx.perks.iter().find(|p| p.id == *id) else {
                    continue;
                };
                let rank = working.perks.iter().find(|(pid, _)| pid == id).map(|(_, n)| *n).unwrap_or(0);
                let text = if perk.ranks > 1 {
                    format!("{} (rank {} -> {})", perk.name, rank, rank.saturating_sub(1))
                } else {
                    perk.name.clone()
                };
                let mark = if flow.choice == Some(*id) { '*' } else { ' ' };
                out.push(Item::act(format!("({mark}) {text}"), Act::Perk(*id)).detail(perk.description.clone()));
            }
        }
    } else {
        out.push(Item::blank());
        out.extend(ui::para("all perk picks made", width, 0, ui::accent()));
    }
    out.push(Item::blank());
    out.push(button("< back", Act::Back));
    if !flow.perks.is_empty() {
        out.push(button("undo last pick", Act::UndoLast));
    }
    out.push(button("cancel", Act::Cancel));
    if flow.done_picking(record) {
        out.push(button("next >", Act::Next));
    }
}

fn detail_rows(out: &mut Vec<Item<Act>>, flow: &LevelFlow, id: i64, working: &CharacterRecord, plan: &SkillPlan) {
    let up = flow.kind == FlowKind::Up;
    match perk_kind(id) {
        PerkKind::Plain => {}
        PerkKind::IntenseTraining => {
            out.push(Item::styled(if up { "attribute to raise by one:" } else { "attribute to lower by one:" }, ui::dim()));
            let limits = AttributeLimits::for_origin(kind_of(working));
            for a in Attribute::ALL {
                let value = working.special.map(|s| s[a]).unwrap_or(0);
                let enabled = if up { value < limits.final_max(a) } else { working.trained.contains(&a) };
                let target = if up { value + 1 } else { value - 1 };
                let mark = if flow.detail == Detail::Attribute(a) { '*' } else { ' ' };
                let text = format!("  ({mark}) {}: {} -> {}", a.name(), value, target);
                if enabled {
                    out.push(Item::act(text, Act::Attr(a)));
                } else {
                    out.push(Item::styled(text, ui::dim()));
                }
            }
            if matches!(flow.detail, Detail::Attribute(Attribute::Intelligence)) {
                out.push(Item::styled(
                    "  this changes the skill points a character built from scratch would have, not ranks already spent",
                    ui::dim(),
                ));
            }
        }
        PerkKind::Skilled => {
            if up {
                let form = if flow.two { "+1 rank in each of two skills" } else { "+2 ranks in one skill" };
                out.push(Item::act(format!("  form:  < {form} >"), Act::SkilledTwo));
                let first = flow.first.map(|s| s.name()).unwrap_or("choose a skill");
                out.push(Item::act(format!("  skill: < {first} >"), Act::SkilledFirst));
                if flow.two {
                    let second = flow.second.map(|s| s.name()).unwrap_or("choose a skill");
                    out.push(Item::act(format!("  second skill: < {second} >"), Act::SkilledSecond));
                }
            } else {
                out.push(Item::styled("  selection to undo:", ui::dim()));
                for (i, choice) in plan.skilled_choices().iter().enumerate() {
                    let text = match choice {
                        SkilledChoice::One(s) => format!("+2 {}", s.name()),
                        SkilledChoice::Two(a, b) => format!("+1 {}, +1 {}", a.name(), b.name()),
                    };
                    let mark = if flow.detail == Detail::Undo(i) { '*' } else { ' ' };
                    out.push(Item::act(format!("  ({mark}) {text}"), Act::Undo(i)));
                }
            }
        }
        PerkKind::Tag => {
            if up {
                let first = flow.first.map(|s| s.name()).unwrap_or("choose a skill");
                out.push(Item::act(format!("  skill to tag: < {first} >"), Act::TagSkill));
            } else {
                out.push(Item::styled("  this removes the last tag Tag! gave", ui::dim()));
            }
        }
        PerkKind::Either(a, b) => {
            if up {
                for (i, label) in [a, b].into_iter().enumerate() {
                    let mark = if flow.detail == Detail::Option(i) { '*' } else { ' ' };
                    out.push(Item::act(format!("  ({mark}) {label}"), Act::Option(i)));
                }
            } else {
                let current = working
                    .perk_choices
                    .iter()
                    .find(|(pid, _)| *pid == id)
                    .map(|(_, t)| t.as_str())
                    .unwrap_or("none");
                out.push(Item::styled(format!("  this removes your choice: {current}"), ui::dim()));
            }
        }
    }
}

fn skill_picker(title: &str, options: Vec<Skill>, current: Option<Skill>, which: PickFor) -> Out {
    if options.is_empty() {
        return Out::Note("no skill can take that".to_string());
    }
    let at = current.and_then(|c| options.iter().position(|s| *s == c)).unwrap_or(0);
    let labels = options.iter().map(|s| (s.name().to_string(), true)).collect();
    Out::Pick(Picker::new(title, labels).at(at), which, options)
}

pub fn act(flow: &mut LevelFlow, ctx: &FlowCtx, act: Act, key: Key) -> Out {
    let record = ctx.record;
    if let (Act::Perk(id), Key::Char('f')) = (act, key) {
        if flow.kind == FlowKind::Up {
            return Out::ToggleFlag(id);
        }
    }
    let activate = matches!(key, Key::Activate);
    match act {
        Act::Skill(s) if activate => flow.skill = Some(s),
        Act::Perk(id) if activate => {
            let (_, _, options, _) = working(ctx, flow);
            if options.contains(&id) && flow.choice != Some(id) {
                flow.clear_choice();
                flow.choice = Some(id);
            } else if !options.contains(&id) {
                return Out::Note("that perk can't be chosen now (the detail pane says why)".to_string());
            }
        }
        Act::Filters if activate => return Out::Filters,
        Act::Attr(a) if activate => flow.detail = Detail::Attribute(a),
        Act::SkilledTwo => {
            if matches!(key, Key::Activate | Key::Inc | Key::Dec) {
                flow.two = !flow.two;
                flow.second = None;
            }
        }
        Act::SkilledFirst | Act::SkilledSecond | Act::TagSkill if activate => {
            let Some(plan) = plan_for(&apply(record, flow).unwrap_or_else(|_| record.clone()), flow.new_level) else {
                return Out::None;
            };
            return match act {
                Act::TagSkill => skill_picker("skill to tag", plan.perk_tag_options(), flow.first, PickFor::Tag),
                Act::SkilledFirst => {
                    skill_picker("skill", plan.skilled_options(if flow.two { 1 } else { 2 }), flow.first, PickFor::First)
                }
                _ => {
                    let others: Vec<Skill> =
                        plan.skilled_options(1).into_iter().filter(|s| Some(*s) != flow.first).collect();
                    skill_picker("second skill", others, flow.second, PickFor::Second)
                }
            };
        }
        Act::Undo(i) if activate => flow.detail = Detail::Undo(i),
        Act::Option(i) if activate => flow.detail = Detail::Option(i),
        Act::Take if activate => {
            if let Some(id) = flow.choice {
                if !detail_ready(flow, id) {
                    return Out::Note("make the perk's choice first".to_string());
                }
                let mut trial = flow.clone();
                trial.perks.push(Pick { id, detail: flow.detail });
                match apply(record, &trial) {
                    Ok(_) => {
                        flow.perks.push(Pick { id, detail: flow.detail });
                        flow.clear_choice();
                    }
                    Err(message) => return Out::Note(message),
                }
            }
        }
        Act::UndoLast if activate => {
            flow.perks.pop();
            flow.clear_choice();
        }
        Act::Next if activate => {
            let perks_needed = flow.perk_count(record) > 0;
            flow.step = match flow.step {
                Step::Skill if flow.skill.is_some() => {
                    if perks_needed {
                        Step::Perks
                    } else {
                        Step::Review
                    }
                }
                Step::Perks if flow.done_picking(record) => Step::Review,
                other => other,
            };
        }
        Act::Back if activate => {
            let perks_needed = flow.perk_count(record) > 0;
            flow.step = match flow.step {
                Step::Review if perks_needed => Step::Perks,
                _ => Step::Skill,
            };
        }
        Act::Cancel if activate => return Out::Cancel,
        Act::Accept if activate => {
            if review_problem(flow, ctx).is_none() {
                return Out::Apply;
            }
        }
        _ => {}
    }
    Out::None
}

/// A picker for `which` chose `skill`.
pub fn picked(flow: &mut LevelFlow, which: PickFor, skill: Skill) {
    match which {
        PickFor::First | PickFor::Tag => flow.first = Some(skill),
        PickFor::Second => flow.second = Some(skill),
    }
}

/// The filter boxes as a checklist: the labels and their state.
pub fn filter_items(flow: &LevelFlow) -> Vec<(String, bool)> {
    filter_list(&flow.filter)
}

pub fn toggle_filter(flow: &mut LevelFlow, i: usize) {
    toggle(&mut flow.filter, i);
}

/// The perk filter as checklist boxes (shared with creation's perk page).
pub fn filter_list(f: &fallout_core::PerkFilter) -> Vec<(String, bool)> {
    let mut items = vec![
        ("show taken".to_string(), f.show_taken),
        ("only taken".to_string(), f.only_taken),
        ("only eligible".to_string(), f.only_eligible),
        ("only flagged".to_string(), f.only_flagged),
    ];
    for a in Attribute::ALL {
        items.push((format!("{} requirements", a.name()), f.attribute(a)));
    }
    items.push(("no attribute requirement".to_string(), f.no_requirement));
    items
}

pub fn toggle(f: &mut fallout_core::PerkFilter, i: usize) {
    match i {
        0 => f.set_show_taken(!f.show_taken),
        1 => f.set_only_taken(!f.only_taken),
        2 => f.only_eligible = !f.only_eligible,
        3 => f.only_flagged = !f.only_flagged,
        4..=10 => {
            let a = Attribute::ALL[i - 4];
            f.set_attribute(a, !f.attribute(a));
        }
        11 => f.no_requirement = !f.no_requirement,
        _ => {}
    }
}
