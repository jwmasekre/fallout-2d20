//! Level up and de-level: a short walk-through in a window over the sheet.
//! Up: pick a skill to rank up, pick the new perk(s) (with the decision some
//! perks need), review. Down: choose a skill rank and the perk rank(s) to give
//! back, review. Nothing is written until the last step is confirmed.

use std::collections::{BTreeMap, HashSet};

use eframe::egui;

use crate::scale::px;
use fallout_core::derived::perk_slots;
use fallout_core::ids;
use fallout_core::{
    droppable_perks, invalid_taken, lowerable_skills, perk_kind, perks_owed, raisable_skills, takeable_perks,
    Attribute, AttributeLimits, CharacterFacts, CharacterRecord, OriginKind, Perk, PerkKind, Skill, SkillPlan,
    SkilledChoice,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowKind {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Skill,
    Perks,
    Review,
}

/// The decision a perk needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    None,
    /// Intense Training: the attribute raised (up) or lowered (down).
    Attribute(Attribute),
    /// Skilled, taking: the skills raised.
    Skilled(SkilledChoice),
    /// Skilled, giving back: which selection to undo.
    Undo(usize),
    /// Tag!, taking: the skill tagged.
    Tag(Skill),
    /// Either/or perks, taking: which option.
    Option(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pick {
    pub id: i64,
    pub detail: Detail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelFlow {
    pub kind: FlowKind,
    pub new_level: u32,
    step: Step,
    skill: Option<Skill>,
    /// Perks taken (up) or given back (down), in order. Repeats are ranks.
    perks: Vec<Pick>,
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

pub struct FlowCtx<'a> {
    pub record: &'a CharacterRecord,
    pub perks: &'a [Perk],
    pub books: &'a HashSet<i64>,
}

fn taken_ranks(record: &CharacterRecord) -> u32 {
    record.perks.iter().map(|(_, n)| *n).sum()
}

impl LevelFlow {
    pub fn up(record: &CharacterRecord) -> LevelFlow {
        LevelFlow::new(FlowKind::Up, record.level + 1)
    }

    /// `None` at level 1.
    pub fn down(record: &CharacterRecord) -> Option<LevelFlow> {
        if record.level <= 1 {
            return None;
        }
        Some(LevelFlow::new(FlowKind::Down, record.level - 1))
    }

    fn new(kind: FlowKind, new_level: u32) -> LevelFlow {
        LevelFlow {
            kind,
            new_level,
            step: Step::Skill,
            skill: None,
            perks: Vec::new(),
            choice: None,
            detail: Detail::None,
            two: false,
            first: None,
            second: None,
            filter: fallout_core::PerkFilter { only_eligible: true, ..fallout_core::PerkFilter::default() },
        }
    }

    /// How many perk ranks are to be taken or given back.
    fn perk_count(&self, record: &CharacterRecord) -> usize {
        match self.kind {
            FlowKind::Up => perks_owed(self.new_level, &record.trait_ids, taken_ranks(record)) as usize,
            FlowKind::Down => {
                taken_ranks(record).saturating_sub(perk_slots(self.new_level, &record.trait_ids)) as usize
            }
        }
    }

    fn done_picking(&self, record: &CharacterRecord) -> bool {
        self.perks.len() >= self.perk_count(record)
    }

    fn clear_choice(&mut self) {
        self.choice = None;
        self.detail = Detail::None;
        self.two = false;
        self.first = None;
        self.second = None;
    }
}

fn kind_of(record: &CharacterRecord) -> OriginKind {
    OriginKind::from_origin(record.origin_id, record.trait_ids.contains(&ids::traits::GHOUL))
}

/// The skill plan for the character at `level` from its saved ranks.
fn plan_for(record: &CharacterRecord, level: u32) -> Option<SkillPlan> {
    let special = record.special?;
    let mut plan = SkillPlan::new(level, &record.trait_ids, special[Attribute::Intelligence]);
    plan.restore(&record.skill_ranks?, &record.tags, &record.skilled);
    Some(plan)
}

fn facts_of(record: &CharacterRecord, perks: &[Perk]) -> Option<CharacterFacts> {
    let ranks: BTreeMap<i64, u32> = record.perks.iter().copied().collect();
    Some(CharacterFacts {
        level: record.level,
        origin_id: record.origin_id,
        is_ghoul: record.trait_ids.contains(&ids::traits::GHOUL),
        trait_ids: record.trait_ids.clone(),
        special: record.special?,
        perk_ranks: ranks.iter().map(|(k, v)| (*k, *v)).collect(),
        taken_perk_names: ranks
            .keys()
            .filter_map(|id| perks.iter().find(|p| p.id == *id))
            .map(|p| p.name.clone())
            .collect(),
        has_companion: false,
        current_health: None,
        junk: 0,
        junk_pounds: None,
        book_perks_unlocked: HashSet::new(),
        conditions: Default::default(),
        rads: 0,
    })
}

fn change_rank(ranks: &mut BTreeMap<i64, u32>, id: i64, up: bool) -> Result<(), String> {
    let n = ranks.entry(id).or_insert(0);
    if up {
        *n += 1;
    } else if *n == 0 {
        return Err("that perk has no rank to give back".to_string());
    } else {
        *n -= 1;
    }
    Ok(())
}

/// The character after the flow so far. `Err` says why a pick cannot be done.
pub fn apply(record: &CharacterRecord, flow: &LevelFlow) -> Result<CharacterRecord, String> {
    let mut out = record.clone();
    out.level = flow.new_level;
    let up = flow.kind == FlowKind::Up;

    if let (Some(skill), Some(mut ranks)) = (flow.skill, out.skill_ranks) {
        ranks[skill] = (ranks[skill] + if up { 1 } else { -1 }).max(0);
        out.skill_ranks = Some(ranks);
    }
    let mut special = out.special.ok_or("no SPECIAL saved")?;
    let limits = AttributeLimits::for_origin(kind_of(record));
    let mut plan = plan_for(&out, flow.new_level).ok_or("no skills saved")?;
    let mut ranks: BTreeMap<i64, u32> = record.perks.iter().copied().collect();

    for pick in &flow.perks {
        match (perk_kind(pick.id), pick.detail, up) {
            (PerkKind::Plain, Detail::None, _) => {}
            (PerkKind::IntenseTraining, Detail::Attribute(a), true) => {
                if special[a] >= limits.final_max(a) {
                    return Err(format!("{} is already at its maximum", a.name()));
                }
                special[a] += 1;
                out.trained.push(a);
            }
            (PerkKind::IntenseTraining, Detail::Attribute(a), false) => {
                let Some(pos) = out.trained.iter().position(|x| *x == a) else {
                    return Err(format!("Intense Training did not raise {}", a.name()));
                };
                out.trained.remove(pos);
                special[a] -= 1;
            }
            (PerkKind::Skilled, Detail::Skilled(choice), true) => {
                plan.add_skilled(choice).map_err(|e| format!("{e:?}"))?;
            }
            (PerkKind::Skilled, Detail::Undo(i), false) => {
                plan.remove_skilled(i).ok_or("no such Skilled selection")?;
            }
            (PerkKind::Tag, Detail::Tag(skill), true) => {
                plan.add_perk_tag(skill).map_err(|e| format!("{e:?}"))?;
            }
            (PerkKind::Tag, Detail::None, false) => {
                plan.remove_last_perk_tag().ok_or("no perk tag to remove")?;
            }
            (PerkKind::Either(a, b), Detail::Option(i), true) => {
                let text = if i == 0 { a } else { b };
                out.perk_choices.retain(|(id, _)| *id != pick.id);
                out.perk_choices.push((pick.id, text.to_string()));
            }
            (PerkKind::Either(..), Detail::None, false) => {
                out.perk_choices.retain(|(id, _)| *id != pick.id);
            }
            _ => return Err("that perk needs a different choice".to_string()),
        }
        change_rank(&mut ranks, pick.id, up)?;
    }

    out.special = Some(special);
    out.skill_ranks = Some(*plan.ranks());
    out.tags = plan.tagged();
    out.skilled = plan.skilled_choices().to_vec();
    ranks.retain(|_, n| *n > 0);
    out.perks = ranks.into_iter().collect();
    let kept: HashSet<i64> = out.perks.iter().map(|(id, _)| *id).collect();
    out.flagged.retain(|id| kept.contains(id));
    out.perk_choices.retain(|(id, _)| kept.contains(id));
    Ok(out)
}

fn perk_name(perks: &[Perk], id: i64) -> String {
    perks
        .iter()
        .find(|p| p.id == id)
        .map(|p| p.name.clone())
        .unwrap_or_else(|| format!("perk {id}"))
}

fn describe_detail(detail: &Detail, id: i64) -> String {
    match detail {
        Detail::None => String::new(),
        Detail::Attribute(a) => format!(" ({})", a.name()),
        Detail::Skilled(SkilledChoice::One(s)) => format!(" (+2 {})", s.name()),
        Detail::Skilled(SkilledChoice::Two(a, b)) => format!(" (+1 {}, +1 {})", a.name(), b.name()),
        Detail::Undo(i) => format!(" (selection {})", i + 1),
        Detail::Tag(s) => format!(" ({})", s.name()),
        Detail::Option(i) => match perk_kind(id) {
            PerkKind::Either(a, b) => format!(" ({})", if *i == 0 { a } else { b }),
            _ => String::new(),
        },
    }
}

pub fn show(ctx: &egui::Context, fctx: &FlowCtx, flow: &mut LevelFlow) -> FlowResult {
    let mut result = FlowResult::Open;
    let record = fctx.record;
    let title = match flow.kind {
        FlowKind::Up => format!("level up: {} -> {}", record.level, flow.new_level),
        FlowKind::Down => format!("de-level: {} -> {}", record.level, flow.new_level),
    };
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .min_width(crate::scale::px_ctx(ctx, 720.0).min(ctx.screen_rect().width() - 32.0))
        .show(ctx, |ui| {
            let count = flow.perk_count(record);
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
    let up = flow.kind == FlowKind::Up;
    ui.label(if up { "choose a skill to raise by one rank" } else { "choose a skill to lower by one rank" });
    ui.add_space(px(ui, 4.0));
    let Some(plan) = plan_for(record, flow.new_level) else {
        ui.label("this character has no skills or SPECIAL saved, so it cannot change level");
        if ui.add(crate::widgets::inverted(ui, "close")).clicked() {
            *result = FlowResult::Cancel;
        }
        return;
    };
    let options = if up { raisable_skills(&plan) } else { lowerable_skills(&plan) };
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
            if ui.radio(flow.skill == Some(*skill), text).clicked() {
                flow.skill = Some(*skill);
            }
        }
    });
    ui.add_space(px(ui, 8.0));
    ui.horizontal(|ui| {
        if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
            *result = FlowResult::Cancel;
        }
        if ui.add_enabled(flow.skill.is_some(), egui::Button::new("next >")).clicked() {
            flow.step = if perks_needed { Step::Perks } else { Step::Review };
        }
    });
}

/// Can this perk be taken (up) or given back (down) in the current state?
/// `working` is the character with the picks so far applied.
fn kind_feasible(up: bool, id: i64, working: &CharacterRecord, plan: &SkillPlan) -> bool {
    match perk_kind(id) {
        PerkKind::Plain => true,
        PerkKind::IntenseTraining => {
            if up {
                let limits = AttributeLimits::for_origin(kind_of(working));
                working
                    .special
                    .map(|s| Attribute::ALL.iter().any(|a| s[*a] < limits.final_max(*a)))
                    .unwrap_or(false)
            } else {
                !working.trained.is_empty()
            }
        }
        PerkKind::Skilled => up || !plan.skilled_choices().is_empty(),
        PerkKind::Tag => if up { !plan.perk_tag_options().is_empty() } else { plan.perk_tag_count() > 0 },
        PerkKind::Either(..) => true,
    }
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
    let up = flow.kind == FlowKind::Up;
    match perk_kind(id) {
        PerkKind::Plain => flow.detail = Detail::None,
        PerkKind::IntenseTraining => {
            ui.label(if up { "attribute to raise by one:" } else { "attribute to lower by one:" });
            let limits = AttributeLimits::for_origin(kind_of(working));
            let special = working.special;
            for a in Attribute::ALL {
                let value = special.map(|s| s[a]).unwrap_or(0);
                let enabled = if up { value < limits.final_max(a) } else { working.trained.contains(&a) };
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
                    let text = match choice {
                        SkilledChoice::One(s) => format!("+2 {}", s.name()),
                        SkilledChoice::Two(a, b) => format!("+1 {}, +1 {}", a.name(), b.name()),
                    };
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
    let up = flow.kind == FlowKind::Up;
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
    let up = flow.kind == FlowKind::Up;
    ui.label(format!(
        "{} {} of {}",
        if up { "perk" } else { "give back perk" },
        (flow.perks.len() + 1).min(count),
        count
    ));
    for pick in &flow.perks {
        ui.label(format!(
            "  {} {}{}",
            if up { "+" } else { "-" },
            perk_name(ctx.perks, pick.id),
            describe_detail(&pick.detail, pick.id)
        ));
    }
    ui.add_space(px(ui, 4.0));

    // the character as it stands with the picks so far, at the new level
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

    if !flow.done_picking(record) {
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
            perk_cards(ui, ctx, flow, &options, &working, facts.as_ref(), result);
        } else {
            egui::ScrollArea::vertical().max_height(px(ui, 240.0)).show(ui, |ui| {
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
                    if ui.radio(flow.choice == Some(*id), text).clicked() && flow.choice != Some(*id) {
                        flow.clear_choice();
                        flow.choice = Some(*id);
                    }
                    let short: String = perk.description.chars().take(180).collect();
                    ui.label(egui::RichText::new(short).weak().small());
                }
            });
        }
        if let (Some(id), Some(plan)) = (flow.choice, plan.as_ref()) {
            ui.separator();
            detail_ui(ui, flow, id, &working, plan);
        }
        let ready = flow.choice.map(|id| detail_ready(flow, id)).unwrap_or(false);
        if ui
            .add_enabled(ready, egui::Button::new(if up { "take this perk" } else { "give this perk back" }))
            .clicked()
        {
            if let Some(id) = flow.choice {
                let mut trial = flow.clone();
                trial.perks.push(Pick { id, detail: flow.detail });
                match apply(record, &trial) {
                    Ok(_) => {
                        flow.perks.push(Pick { id, detail: flow.detail });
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
        if ui.add_enabled(!flow.perks.is_empty(), egui::Button::new("undo last pick")).clicked() {
            flow.perks.pop();
            flow.clear_choice();
        }
        if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
            *result = FlowResult::Cancel;
        }
        if ui.add_enabled(flow.done_picking(record), egui::Button::new("next >")).clicked() {
            flow.step = Step::Review;
        }
    });
}

fn review_step(ui: &mut egui::Ui, ctx: &FlowCtx, flow: &mut LevelFlow, perks_needed: bool, result: &mut FlowResult) {
    let record = ctx.record;
    let up = flow.kind == FlowKind::Up;
    ui.label(egui::RichText::new("review").strong());
    ui.label(format!("level {} -> {}", record.level, flow.new_level));
    if let (Some(skill), Some(ranks)) = (flow.skill, record.skill_ranks) {
        let before = ranks[skill];
        let after = if up { before + 1 } else { before - 1 };
        ui.label(format!("{}: {} -> {} ranks", skill.name(), before, after));
    }
    for pick in &flow.perks {
        ui.label(format!(
            "{} {}{}",
            if up { "+ perk:" } else { "- perk:" },
            perk_name(ctx.perks, pick.id),
            describe_detail(&pick.detail, pick.id)
        ));
    }
    if !up {
        ui.add_space(px(ui, 4.0));
        ui.label(egui::RichText::new("xp is not changed; remove it separately if needed").weak());
    }

    // the finished character must still satisfy every perk it keeps
    let outcome = apply(record, flow);
    let mut problem: Option<String> = None;
    match &outcome {
        Err(message) => problem = Some(message.clone()),
        Ok(done) => {
            if let Some(mut facts) = facts_of(done, ctx.perks) {
                facts.level = flow.new_level;
                let bad = invalid_taken(ctx.perks, &facts, ctx.books);
                if !bad.is_empty() {
                    let names: Vec<String> = bad.iter().map(|(id, _)| perk_name(ctx.perks, *id)).collect();
                    problem = Some(format!("these perks would no longer qualify: {}", names.join(", ")));
                }
            }
        }
    }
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
    facts: Option<&CharacterFacts>,
    result: &mut FlowResult,
) {
    use crate::perk_page::{filter_ui, legend, CardState, FLAGGED_STROKE};
    filter_ui(ui, &mut flow.filter);
    legend(ui);
    ui.separator();
    let picks_left = !flow.done_picking(ctx.record);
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
                        let reasons: Vec<String> = facts
                            .map(|f| fallout_core::check_take(perk, f, ctx.books).iter().map(|b| b.to_string()).collect())
                            .unwrap_or_default();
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

#[cfg(not(target_os = "android"))]
#[path = "tui/page_levelup.rs"]
pub(crate) mod tui;
