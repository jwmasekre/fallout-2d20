//! Fatigue, addictions and diseases: the three windows opened from the
//! buttons on the SPECIAL line, what they've read (8.4.0, from the perks),
//! and the addiction roll after using an
//! addictive consumable. They only say what the player asked for; the
//! caller writes it.

use eframe::egui;

use crate::scale::px;
use crate::widgets::header;
use fallout_core::{combat_face_label, roll_addiction, AddictionRoll, AddictionRules, CharacterRecord, Need, Needs, Rng};
use fallout_db::{addictions_by_type, ActiveEffect, Conditions, ItemNames};

#[derive(Debug, Clone, PartialEq)]
pub enum ConditionAction {
    SetNeeds(Needs),
    /// Addicted to the kind this consumable causes.
    AddAddiction(i64),
    /// Cured: the addictions these consumables caused.
    RemoveAddictions(Vec<i64>),
    AddDisease(i64),
    /// Index into the record's diseases.
    RemoveDisease(usize),
    /// They read what teaches this perk, or didn't.
    Read(i64, bool),
}

/// Which window is open.
pub enum ConditionsWindow {
    Fatigue,
    Addictions { pick: Option<i64> },
    Diseases { rolled: Option<(u32, i64)>, pick: Option<i64> },
    Reading { find: String },
}

pub struct ConditionsView<'a> {
    pub record: &'a CharacterRecord,
    pub conditions: &'a Conditions,
    pub perks: &'a [fallout_core::Perk],
    pub consumables: &'a std::collections::HashMap<i64, fallout_core::ConsumableInfo>,
    pub names: &'a ItemNames,
    pub effects: &'a [ActiveEffect],
    /// Fatigue from diseases (Sludge Lung), while they last.
    pub disease_fatigue: i64,
}

/// Shows the open window; returns `false` once it is closed.
pub fn show(ctx: &egui::Context, view: &ConditionsView, window: &mut ConditionsWindow, action: &mut Option<ConditionAction>) -> bool {
    let title = match window {
        ConditionsWindow::Fatigue => "fatigue",
        ConditionsWindow::Addictions { .. } => "addictions",
        ConditionsWindow::Diseases { .. } => "diseases",
        ConditionsWindow::Reading { .. } => "publications read",
    };
    let screen = ctx.screen_rect().height();
    let mut open = true;
    egui::Window::new(title)
        .id(egui::Id::new("conditions_window"))
        .collapsible(false)
        .resizable(true)
        .default_width(crate::layout::window_width(ctx, 620.0))
        .max_height(screen * 0.8)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height((screen * 0.6).min(crate::scale::px_ctx(ctx, 480.0)))
                .auto_shrink([false, true])
                .show(ui, |ui| match window {
                    ConditionsWindow::Fatigue => fatigue_ui(ui, view, action),
                    ConditionsWindow::Addictions { pick } => addictions_ui(ui, view, pick, action),
                    ConditionsWindow::Diseases { rolled, pick } => diseases_ui(ui, view, rolled, pick, action),
                    ConditionsWindow::Reading { find } => reading_ui(ui, view, find, action),
                });
            ui.add_space(px(ui, 6.0));
            if ui.add(crate::widgets::inverted(ui, "close")).clicked() {
                open = false;
            }
        });
    open
}

/// [-] value [+]; returns -1 or +1 when clicked.
fn stepper(ui: &mut egui::Ui, value: &str, can_down: bool, can_up: bool) -> Option<i64> {
    let mut out = None;
    if ui.add_enabled(can_down, egui::Button::new("-").small()).clicked() {
        out = Some(-1);
    }
    ui.label(value);
    if ui.add_enabled(can_up, egui::Button::new("+").small()).clicked() {
        out = Some(1);
    }
    out
}

// ---------------------------------------------------------------- fatigue

fn fatigue_ui(ui: &mut egui::Ui, view: &ConditionsView, action: &mut Option<ConditionAction>) {
    let needs = view.record.needs;
    let total = needs.total_fatigue() + view.disease_fatigue;
    ui.label(egui::RichText::new(format!("Fatigue: {total}")).strong());
    ui.label(
        egui::RichText::new(format!(
            "gaining AP: 1 less per Fatigue (minimum 0); at the start of a scene: lose 1 HP per 2 Fatigue ({} HP), not reduced by damage resistance",
            fallout_core::fatigue_hp_loss(total)
        ))
        .weak(),
    );
    ui.add_space(px(ui, 6.0));
    // on a phone what happens goes under the table, for what matters now
    let narrow = crate::layout::narrow(ui);
    egui::Grid::new("fatigue_grid").num_columns(if narrow { 3 } else { 4 }).striped(true).show(ui, |ui| {
        ui.label(header(ui, "source"));
        ui.label(header(ui, "state"));
        ui.label(header(ui, "fatigue"));
        if !narrow {
            ui.label(header(ui, "what happens"));
        }
        ui.end_row();
        for need in Need::ALL {
            let state = needs.state(need);
            ui.label(need.name());
            ui.horizontal(|ui| {
                let name = need.states()[state as usize];
                // "+" is food, drink or rest (a better state), "-" is worse
                if let Some(d) = stepper(ui, &format!("{name:<11}"), needs.can_worsen(need), state > needs.best(need)) {
                    let mut next = needs;
                    next.go(need, -d, &mut Rng::from_time());
                    *action = Some(ConditionAction::SetNeeds(next));
                }
            });
            ui.horizontal(|ui| {
                let fatigue = needs.fatigue_from(need);
                if need.is_source(state) || fatigue > 0 {
                    if let Some(d) = stepper(ui, &format!("{fatigue:>2}"), fatigue > 0, true) {
                        let mut next = needs;
                        next.adjust_fatigue(need, d);
                        *action = Some(ConditionAction::SetNeeds(next));
                    }
                } else {
                    ui.label(egui::RichText::new(" -").weak());
                }
            });
            let rule = needs.rule(need);
            if narrow {
                // below
            } else if need.is_source(state) {
                ui.colored_label(egui::Color32::from_rgb(255, 190, 80), rule);
            } else {
                ui.label(egui::RichText::new(rule).weak());
            }
            ui.end_row();
        }
        ui.label("exposure");
        ui.label("");
        ui.horizontal(|ui| {
            if let Some(d) = stepper(ui, &format!("{:>2}", needs.exposure), needs.exposure > 0, true) {
                let mut next = needs;
                next.adjust_exposure(d);
                *action = Some(ConditionAction::SetNeeds(next));
            }
        });
        if !narrow {
            ui.label(egui::RichText::new("cold or heat without protection; ends with an hour of shelter").weak());
        }
        ui.end_row();
        if view.disease_fatigue > 0 {
            ui.label("diseases");
            ui.label("");
            ui.label(format!("{:>4}", view.disease_fatigue));
            if !narrow {
                ui.label(egui::RichText::new("goes when the disease does (see diseases)").weak());
            }
            ui.end_row();
        }
    });
    if narrow {
        for need in Need::ALL.into_iter().filter(|n| n.is_source(needs.state(*n))) {
            ui.colored_label(egui::Color32::from_rgb(255, 190, 80), format!("{}: {}", need.name(), needs.rule(need)));
        }
    }
    for (name, effect) in needs.symptom_list() {
        ui.colored_label(egui::Color32::from_rgb(255, 190, 80), format!("{name}: {effect}"));
    }
    if needs.parched {
        ui.horizontal_wrapped(|ui| {
            ui.weak("the optional thirst rules; dehydration again with every symptom already means 0 HP");
            crate::books::page_link(ui, 7, 42);
        });
    }
    ui.add_space(px(ui, 6.0));
    ui.horizontal_wrapped(|ui| {
        let free = !needs.has_source() && needs.total_fatigue() > 0;
        if ui
            .add_enabled(free, egui::Button::new("end of a non-combat scene"))
            .on_hover_text("remove 1 Fatigue when free from all sources")
            .clicked()
        {
            let mut next = needs;
            next.end_of_scene();
            *action = Some(ConditionAction::SetNeeds(next));
        }
        if ui
            .button("slept 6+ hours")
            .on_hover_text("rested; sleep's Fatigue goes, and all Fatigue if nothing else was a source")
            .clicked()
        {
            let mut next = needs;
            next.sleep(false);
            *action = Some(ConditionAction::SetNeeds(next));
        }
        if ui
            .button("slept 8+ hours, safe")
            .on_hover_text("well rested (+2 maximum HP until you next sleep)")
            .clicked()
        {
            let mut next = needs;
            next.sleep(true);
            *action = Some(ConditionAction::SetNeeds(next));
        }
    });
}

// ---------------------------------------------------------------- addictions

/// The consumable the active effects come from that hold off an addiction
/// of this kind ("not under the effects of a type of Mentat"), if any.
fn held_off_by<'a>(view: &'a ConditionsView, kind: i64) -> Option<&'a ActiveEffect> {
    view.effects
        .iter()
        .find(|e| e.consumable_id.is_some_and(|c| view.conditions.addiction_of.get(&c) == Some(&kind)))
}

fn addictions_ui(ui: &mut egui::Ui, view: &ConditionsView, pick: &mut Option<i64>, action: &mut Option<ConditionAction>) {
    let c = view.conditions;
    let consumable = |id: i64| view.names.consumables.get(&id).cloned().unwrap_or_else(|| format!("consumable {id}"));
    let groups = addictions_by_type(c, &view.record.addictions);
    if groups.is_empty() {
        ui.label("no addictions");
    }
    for (kind, causes) in &groups {
        let t = c.addiction_types.get(kind);
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let name = t.map(|t| t.name.clone()).unwrap_or_else(|| format!("{} addiction", consumable(causes[0])));
                ui.label(egui::RichText::new(name).strong());
                let permanent = t.is_some_and(|t| t.permanent);
                if permanent {
                    ui.label(egui::RichText::new("permanent").weak());
                } else if ui.small_button("cure").clicked() {
                    *action = Some(ConditionAction::RemoveAddictions(causes.clone()));
                }
            });
            match t.map(|t| t.effect.as_str()).filter(|e| !e.is_empty()) {
                Some(effect) => {
                    ui.label(effect);
                }
                None => {
                    ui.label(egui::RichText::new("(effect not entered yet)").weak());
                }
            }
            let from: Vec<String> = causes.iter().map(|c| consumable(*c)).collect();
            ui.label(egui::RichText::new(format!("from {}", from.join(", "))).weak());
            if let Some(e) = held_off_by(view, *kind) {
                ui.colored_label(egui::Color32::from_rgb(140, 220, 140), format!("held off for now: under the effects of {}", e.name));
            }
        });
    }
    // add one by hand
    ui.add_space(px(ui, 6.0));
    ui.horizontal(|ui| {
        let mut addictive: Vec<(i64, String)> = c.addiction_of.keys().map(|id| (*id, consumable(*id))).collect();
        addictive.sort_by(|a, b| a.1.cmp(&b.1));
        let shown = pick.map(consumable).unwrap_or_else(|| "pick a chem".to_string());
        egui::ComboBox::from_id_salt("addiction_pick").selected_text(shown).show_ui(ui, |ui| {
            for (id, name) in &addictive {
                ui.selectable_value(pick, Some(*id), name);
            }
        });
        if ui.add_enabled(pick.is_some(), egui::Button::new("add addiction")).clicked() {
            if let Some(id) = pick.take() {
                *action = Some(ConditionAction::AddAddiction(id));
            }
        }
    });
}

// ---------------------------------------------------------------- diseases

fn diseases_ui(
    ui: &mut egui::Ui,
    view: &ConditionsView,
    rolled: &mut Option<(u32, i64)>,
    pick: &mut Option<i64>,
    action: &mut Option<ConditionAction>,
) {
    let c = view.conditions;
    let disease = |id: i64| c.diseases.iter().find(|d| d.id == id);
    // a disease the character already has can't be caught again
    let has = |id: i64| view.record.diseases.contains(&id);
    if view.record.diseases.is_empty() {
        ui.label("no diseases");
    }
    for (i, id) in view.record.diseases.iter().enumerate() {
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let name = disease(*id).map(|d| d.name.clone()).unwrap_or_else(|| format!("disease {id}"));
                ui.label(egui::RichText::new(name).strong());
                if let Some(d) = disease(*id) {
                    ui.label(egui::RichText::new(format!("duration {}", d.duration)).weak());
                }
                if ui.small_button("remove").clicked() {
                    *action = Some(ConditionAction::RemoveDisease(i));
                }
            });
            if let Some(d) = disease(*id) {
                ui.label(d.effect.as_str());
                crate::books::line(ui, "diseases", d.id);
            }
        });
    }
    ui.add_space(px(ui, 6.0));
    ui.label(egui::RichText::new("catch a disease").strong());
    let core = c.core_diseases();
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(!core.is_empty(), egui::Button::new("roll d20"))
            .on_hover_text("roll on the core book's disease table")
            .clicked()
        {
            let mut rng = Rng::from_time();
            let roll = rng.below(core.len() as u32) + 1;
            *rolled = Some((roll, core[roll as usize - 1].id));
        }
        if let Some((roll, id)) = *rolled {
            if let Some(d) = disease(id) {
                ui.label(format!("rolled {roll}: {}", d.name));
                if has(id) {
                    ui.label(egui::RichText::new("(already has it)").weak());
                } else if ui.button("apply").clicked() {
                    *action = Some(ConditionAction::AddDisease(id));
                    *rolled = None;
                }
            }
        }
    });
    if let Some((_, id)) = *rolled {
        if let Some(d) = disease(id) {
            ui.label(egui::RichText::new(format!("{} (duration {})", d.effect, d.duration)).weak());
        }
    }
    ui.horizontal(|ui| {
        let shown = pick.and_then(disease).map(|d| d.name.clone()).unwrap_or_else(|| "or pick one".to_string());
        egui::ComboBox::from_id_salt("disease_pick").selected_text(shown).show_ui(ui, |ui| {
            for d in &c.diseases {
                ui.add_enabled_ui(!has(d.id), |ui| {
                    ui.selectable_value(pick, Some(d.id), d.name.as_str());
                });
            }
        });
        if ui.add_enabled(pick.is_some_and(|p| !has(p)), egui::Button::new("apply")).clicked() {
            if let Some(id) = pick.take() {
                *action = Some(ConditionAction::AddDisease(id));
            }
        }
    });
    // what the picked disease does, before applying it
    if let Some(d) = pick.and_then(disease) {
        ui.label(egui::RichText::new(format!("{} (duration {})", d.effect, d.duration)).weak());
        crate::books::line(ui, "diseases", d.id);
    }
}

// ---------------------------------------------------------------- publications

pub(crate) const READING_HELP: &str = "using a publication from the inventory adds it here. A magazine's perk can be learned at the next level up, or it's forgotten; a rare book's at any level up after it, from the level it asks for";

fn reading_ui(ui: &mut egui::Ui, view: &ConditionsView, find: &mut String, action: &mut Option<ConditionAction>) {
    ui.label(egui::RichText::new(READING_HELP).weak());
    let read = fallout_db::play::reading(view.perks, view.consumables, view.record);
    if read.is_empty() {
        ui.label("nothing read yet");
    }
    for x in &read {
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(&x.name).strong());
                ui.label(egui::RichText::new(&x.says).weak());
                if x.state == fallout_core::ReadingState::Forgotten && ui.small_button("read again").clicked() {
                    *action = Some(ConditionAction::Read(x.id, true));
                }
                if ui.small_button("remove").clicked() {
                    *action = Some(ConditionAction::Read(x.id, false));
                }
            });
            ui.label(&x.text);
            crate::books::line(ui, "perks", x.id);
        });
    }
    ui.add_space(px(ui, 6.0));
    ui.label(egui::RichText::new("something they've read already").strong());
    ui.horizontal(|ui| {
        ui.label("search");
        ui.add(egui::TextEdit::singleline(find).desired_width(px(ui, 220.0)));
    });
    for x in fallout_db::play::publications(view.perks, view.consumables) {
        if read.iter().any(|r| r.id == x.id) || !fallout_core::rules::matches(find, &[&x.name, &x.text]) {
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("add").clicked() {
                *action = Some(ConditionAction::Read(x.id, true));
            }
            ui.label(&x.name).on_hover_text(&x.text);
        });
    }
}

// ---------------------------------------------------------------- addiction roll

/// The addiction roll after using an addictive consumable.
pub struct AddictionPrompt {
    pub consumable_id: i64,
    pub name: String,
    pub rating: i64,
    /// Alcohol counts drinks this session rather than doses.
    pub alcohol: bool,
    pub rules: AddictionRules,
    stage: Stage,
    /// Doses entered, kept for a re-roll.
    doses: u32,
    rerolled: bool,
}

enum Stage {
    Choose,
    /// The player rolled: are they addicted?
    AskSelf,
    /// The app rolls: how many doses this session?
    Doses(String),
    Result(AddictionRoll),
}

impl AddictionPrompt {
    pub fn new(consumable_id: i64, name: String, rating: i64, alcohol: bool, rules: AddictionRules) -> AddictionPrompt {
        AddictionPrompt { consumable_id, name, rating, alcohol, rules, stage: Stage::Choose, doses: 1, rerolled: false }
    }
}

/// What the prompt decided.
pub enum PromptOutcome {
    Open,
    Addicted,
    NotAddicted,
}

pub fn prompt(ctx: &egui::Context, p: &mut AddictionPrompt) -> PromptOutcome {
    let mut outcome = PromptOutcome::Open;
    let doses_word = if p.alcohol { "alcoholic drink" } else { "dose" };
    egui::Window::new(format!("{}: addiction roll", p.name))
        .id(egui::Id::new("addiction_prompt"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            if let Some(why) = p.rules.immune {
                ui.label(format!("{} is addictive, but no roll is needed.", p.name));
                ui.label(why);
                if ui.add(crate::widgets::inverted(ui, "ok")).clicked() {
                    outcome = PromptOutcome::NotAddicted;
                }
                return;
            }
            ui.label(format!(
                "{} is addictive ({}). Roll one combat die per {doses_word} this session; {} or more Effects means addicted.",
                p.name, p.rating, p.rating
            ));
            if p.rules.fewer_dice > 0 {
                ui.label(format!("Chem Resistant: roll {} fewer.", p.rules.fewer_dice));
            }
            if p.rules.reroll {
                ui.label("Blood Cleanser: you may re-roll the addiction roll.");
            }
            ui.add_space(px(ui, 6.0));
            let mut next: Option<Stage> = None;
            match &mut p.stage {
                Stage::Choose => {
                    ui.horizontal(|ui| {
                        if ui.button("I'll roll").clicked() {
                            next = Some(Stage::AskSelf);
                        }
                        if ui.button("roll for me").clicked() {
                            next = Some(Stage::Doses("1".to_string()));
                        }
                    });
                }
                Stage::AskSelf => {
                    ui.label("are you now addicted?");
                    ui.horizontal(|ui| {
                        if ui.button("yes").clicked() {
                            outcome = PromptOutcome::Addicted;
                        }
                        if ui.button("no").clicked() {
                            outcome = PromptOutcome::NotAddicted;
                        }
                    });
                }
                Stage::Doses(text) => {
                    ui.horizontal(|ui| {
                        ui.label(format!("{doses_word}s this session, this one included:"));
                        ui.add(egui::TextEdit::singleline(text).desired_width(px(ui, 50.0)));
                    });
                    let doses = text.trim().parse::<u32>().ok().filter(|d| (1..=50).contains(d));
                    if ui.add_enabled(doses.is_some(), egui::Button::new("roll")).clicked() {
                        if let Some(d) = doses {
                            p.doses = d;
                            next = Some(Stage::Result(roll_addiction(&mut Rng::from_time(), p.rules.dice(d), p.rating)));
                        }
                    }
                }
                Stage::Result(roll) => {
                    if roll.faces.is_empty() {
                        ui.label("no dice to roll");
                    } else {
                        let faces: Vec<&str> = roll.faces.iter().map(|f| combat_face_label(*f)).collect();
                        ui.label(format!("rolled {} ({} Effects)", faces.join("  "), roll.effects));
                    }
                    if roll.addicted {
                        ui.colored_label(egui::Color32::from_rgb(255, 150, 110), format!("addicted to {}", p.name));
                    } else {
                        ui.label("not addicted");
                    }
                    ui.horizontal(|ui| {
                        if ui.add(crate::widgets::inverted(ui, "ok")).clicked() {
                            outcome = if roll.addicted { PromptOutcome::Addicted } else { PromptOutcome::NotAddicted };
                        }
                        if p.rules.reroll && !p.rerolled && !roll.faces.is_empty() && ui.button("re-roll (Blood Cleanser)").clicked() {
                            p.rerolled = true;
                            next = Some(Stage::Result(roll_addiction(&mut Rng::from_time(), p.rules.dice(p.doses), p.rating)));
                        }
                    });
                }
            }
            if let Some(stage) = next {
                p.stage = stage;
            }
        });
    outcome
}

#[cfg(computer)]
#[path = "tui/page_addiction.rs"]
pub(crate) mod tui;

#[cfg(computer)]
#[path = "tui/page_conditions.rs"]
pub(crate) mod tui_conditions;
