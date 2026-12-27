//! Fatigue, addictions and diseases in the terminal. A child of
//! `conditions_window`, so the steps and rules are the window's own.

use fallout_core::{Need, Rng};
use fallout_db::addictions_by_type;
use ratatui::text::{Line, Span};

use super::{held_off_by, ConditionAction, ConditionsView, ConditionsWindow};
use crate::tui::ui::{self, Item, Key};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    State(Need),
    Fatigue(Need),
    Exposure,
    EndScene,
    Slept,
    SleptSafe,
    /// Cure this kind of addiction (the index into the groups).
    Cure(usize),
    AddAddiction,
    RemoveDisease(usize),
    Roll,
    ApplyRolled,
    PickDisease,
    /// The perk of something they've read.
    Read(i64),
    PickReading,
    Info,
    Close,
}

pub enum Out {
    None,
    Do(ConditionAction),
    Confirm(String, ConditionAction),
    PickAddiction,
    PickDisease,
    PickReading,
    Close,
}

pub fn title(window: &ConditionsWindow) -> &'static str {
    match window {
        ConditionsWindow::Fatigue => "fatigue",
        ConditionsWindow::Addictions { .. } => "addictions",
        ConditionsWindow::Diseases { .. } => "diseases",
        ConditionsWindow::Reading { .. } => "publications read",
    }
}

fn button(text: &str, act: Act) -> Item<Act> {
    Item::act(Line::styled(format!("[ {text} ]"), ui::accent()), act)
}

pub fn rows(view: &ConditionsView, window: &ConditionsWindow, width: usize) -> Vec<Item<Act>> {
    let mut out: Vec<Item<Act>> = vec![Item::head(title(window)), Item::blank()];
    match window {
        ConditionsWindow::Fatigue => fatigue_rows(&mut out, view, width),
        ConditionsWindow::Addictions { .. } => addiction_rows(&mut out, view, width),
        ConditionsWindow::Diseases { rolled, .. } => disease_rows(&mut out, view, *rolled, width),
        ConditionsWindow::Reading { .. } => reading_rows(&mut out, view, width),
    }
    out.push(Item::blank());
    out.push(button("close", Act::Close));
    out
}

fn fatigue_rows(out: &mut Vec<Item<Act>>, view: &ConditionsView, width: usize) {
    let needs = view.record.needs;
    let total = needs.total_fatigue() + view.disease_fatigue;
    out.push(Item::styled(format!("Fatigue: {total}"), ui::strong()));
    out.extend(ui::para(
        &format!(
            "gaining AP: 1 less per Fatigue (minimum 0); at the start of a scene: lose 1 HP per 2 Fatigue ({} HP), not reduced by damage resistance",
            fallout_core::fatigue_hp_loss(total)
        ),
        width,
        0,
        ui::dim(),
    ));
    out.push(Item::blank());
    for need in Need::ALL {
        let state = needs.state(need);
        let name = need.states()[state as usize];
        let rule = needs.rule(need);
        let style = if need.is_source(state) { ui::warn() } else { ui::base() };
        out.push(
            Item::act(
                Line::from(vec![
                    Span::styled(format!("{:<10}", need.name()), ui::strong()),
                    Span::styled(format!("< {name:<11} >"), style),
                ]),
                Act::State(need),
            )
            .detail(format!(
                "{}: {name}\n\n{rule}\n\nright: eat / drink / rest (a better state)\nleft: a worse state",
                need.name()
            )),
        );
        let fatigue = needs.fatigue_from(need);
        if need.is_source(state) || fatigue > 0 {
            out.push(
                Item::act(format!("  fatigue from {:<8}< {fatigue:>2} >", need.name().to_lowercase()), Act::Fatigue(need))
                    .detail("left / right: one less / more"),
            );
        }
    }
    for (name, effect) in needs.symptom_list() {
        out.extend(ui::para(&format!("{name}: {effect}"), width, 2, ui::warn()));
    }
    out.push(
        Item::act(
            Line::from(vec![Span::styled(format!("{:<10}", "exposure"), ui::strong()), Span::raw(format!("< {:>2} >", needs.exposure))]),
            Act::Exposure,
        )
        .detail("cold or heat without protection; ends with an hour of shelter\n\nleft / right: one less / more"),
    );
    if view.disease_fatigue > 0 {
        out.push(Item::styled(format!("diseases  {:>4}   (goes when the disease does)", view.disease_fatigue), ui::dim()));
    }
    out.push(Item::blank());
    if !needs.has_source() && needs.total_fatigue() > 0 {
        out.push(button("end of a non-combat scene (-1 fatigue)", Act::EndScene));
    }
    out.push(button("slept 6+ hours", Act::Slept));
    out.push(button("slept 8+ hours, safe (well rested)", Act::SleptSafe));
}

fn addiction_rows(out: &mut Vec<Item<Act>>, view: &ConditionsView, width: usize) {
    let c = view.conditions;
    let consumable = |id: i64| view.names.consumables.get(&id).cloned().unwrap_or_else(|| format!("consumable {id}"));
    let groups = addictions_by_type(c, &view.record.addictions);
    if groups.is_empty() {
        out.push(Item::styled("no addictions", ui::dim()));
    }
    for (g, (kind, causes)) in groups.iter().enumerate() {
        let t = c.addiction_types.get(kind);
        let name = t.map(|t| t.name.clone()).unwrap_or_else(|| format!("{} addiction", consumable(causes[0])));
        let permanent = t.is_some_and(|t| t.permanent);
        let effect = t.map(|t| t.effect.clone()).filter(|e| !e.is_empty()).unwrap_or_else(|| "(effect not entered yet)".into());
        let from: Vec<String> = causes.iter().map(|c| consumable(*c)).collect();
        let line = Line::from(vec![
            Span::styled(name.clone(), ui::strong()),
            Span::styled(if permanent { "  permanent" } else { "  [ cure ]" }, if permanent { ui::dim() } else { ui::accent() }),
        ]);
        let mut detail = format!("{name}\n\n{effect}\n\nfrom {}", from.join(", "));
        if let Some(e) = held_off_by(view, *kind) {
            detail.push_str(&format!("\n\nheld off for now: under the effects of {}", e.name));
        }
        out.push(Item::act(line, if permanent { Act::Info } else { Act::Cure(g) }).detail(detail));
        out.extend(ui::para(&effect, width, 2, ui::dim()));
        if let Some(e) = held_off_by(view, *kind) {
            out.push(Item::styled(format!("  held off for now: under the effects of {}", e.name), ui::accent()));
        }
    }
    out.push(Item::blank());
    out.push(button("add an addiction...", Act::AddAddiction));
}

fn disease_rows(out: &mut Vec<Item<Act>>, view: &ConditionsView, rolled: Option<(u32, i64)>, width: usize) {
    let c = view.conditions;
    let disease = |id: i64| c.diseases.iter().find(|d| d.id == id);
    if view.record.diseases.is_empty() {
        out.push(Item::styled("no diseases", ui::dim()));
    }
    for (i, id) in view.record.diseases.iter().enumerate() {
        let name = disease(*id).map(|d| d.name.clone()).unwrap_or_else(|| format!("disease {id}"));
        let duration = disease(*id).map(|d| format!("  duration {}", d.duration)).unwrap_or_default();
        let effect = disease(*id).map(|d| d.effect.clone()).unwrap_or_default();
        out.push(
            Item::act(
                Line::from(vec![
                    Span::styled(name.clone(), ui::strong()),
                    Span::styled(duration, ui::dim()),
                    Span::styled("  [ remove ]", ui::accent()),
                ]),
                Act::RemoveDisease(i),
            )
            .detail(format!("{name}\n\n{effect}")),
        );
        out.extend(ui::para(&effect, width, 2, ui::dim()));
    }
    out.push(Item::blank());
    out.push(Item::styled("catch a disease", ui::strong()));
    if !c.core_diseases().is_empty() {
        out.push(button("roll d20 on the core book's table", Act::Roll));
    }
    if let Some((roll, id)) = rolled {
        if let Some(d) = disease(id) {
            out.push(Item::text(format!("rolled {roll}: {}", d.name)));
            out.extend(ui::para(&format!("{} (duration {})", d.effect, d.duration), width, 2, ui::dim()));
            if view.record.diseases.contains(&id) {
                out.push(Item::styled("  (already has it)", ui::dim()));
            } else {
                out.push(button("apply the rolled disease", Act::ApplyRolled));
            }
        }
    }
    out.push(button("or pick one...", Act::PickDisease));
}

fn reading_rows(out: &mut Vec<Item<Act>>, view: &ConditionsView, width: usize) {
    out.extend(ui::para(super::READING_HELP, width, 0, ui::dim()));
    out.push(Item::blank());
    let read = fallout_db::play::reading(view.perks, view.consumables, view.record);
    if read.is_empty() {
        out.push(Item::styled("nothing read yet", ui::dim()));
    }
    for x in read {
        let line = Line::from(vec![Span::styled(x.name.clone(), ui::strong()), Span::styled("  [ remove ]", ui::accent())]);
        out.push(Item::act(line, Act::Read(x.id)).detail(format!("{}\n\n{}\n\n{}", x.name, x.text, x.says)));
        out.extend(ui::para(&x.says, width, 2, ui::dim()));
    }
    out.push(Item::blank());
    out.push(button("add something they've read (again)...", Act::PickReading));
}

pub fn act(view: &ConditionsView, window: &mut ConditionsWindow, act: Act, key: Key) -> Out {
    let activate = matches!(key, Key::Activate);
    let needs = view.record.needs;
    let step = match key {
        Key::Inc => Some(1),
        Key::Dec => Some(-1),
        _ => None,
    };
    match act {
        Act::Close if activate => Out::Close,
        Act::State(need) => {
            let Some(d) = step else {
                return Out::None;
            };
            let state = needs.state(need);
            // right is better (food, drink, rest), so a lower state
            if (d > 0 && state <= needs.best(need)) || (d < 0 && !needs.can_worsen(need)) {
                return Out::None;
            }
            let mut next = needs;
            next.go(need, -d, &mut fallout_core::Rng::from_time());
            Out::Do(ConditionAction::SetNeeds(next))
        }
        Act::Fatigue(need) => {
            let Some(d) = step else {
                return Out::None;
            };
            if d < 0 && needs.fatigue_from(need) == 0 {
                return Out::None;
            }
            let mut next = needs;
            next.adjust_fatigue(need, d);
            Out::Do(ConditionAction::SetNeeds(next))
        }
        Act::Exposure => {
            let Some(d) = step else {
                return Out::None;
            };
            if d < 0 && needs.exposure == 0 {
                return Out::None;
            }
            let mut next = needs;
            next.adjust_exposure(d);
            Out::Do(ConditionAction::SetNeeds(next))
        }
        Act::EndScene if activate => {
            let mut next = needs;
            next.end_of_scene();
            Out::Do(ConditionAction::SetNeeds(next))
        }
        Act::Slept | Act::SleptSafe if activate => {
            let mut next = needs;
            next.sleep(act == Act::SleptSafe);
            Out::Do(ConditionAction::SetNeeds(next))
        }
        Act::Cure(g) if activate => {
            let groups = addictions_by_type(view.conditions, &view.record.addictions);
            match groups.get(g) {
                Some((kind, causes)) => {
                    let name = view.conditions.addiction_types.get(kind).map(|t| t.name.clone()).unwrap_or_else(|| "this addiction".into());
                    Out::Confirm(format!("cure {name}"), ConditionAction::RemoveAddictions(causes.clone()))
                }
                None => Out::None,
            }
        }
        Act::AddAddiction if activate => Out::PickAddiction,
        Act::RemoveDisease(i) if activate => {
            let name = view
                .record
                .diseases
                .get(i)
                .and_then(|id| view.conditions.diseases.iter().find(|d| d.id == *id))
                .map(|d| d.name.clone())
                .unwrap_or_else(|| "this disease".into());
            Out::Confirm(format!("remove {name}"), ConditionAction::RemoveDisease(i))
        }
        Act::Roll if activate => {
            if let ConditionsWindow::Diseases { rolled, .. } = window {
                let core = view.conditions.core_diseases();
                if !core.is_empty() {
                    let roll = Rng::from_time().below(core.len() as u32) + 1;
                    *rolled = Some((roll, core[roll as usize - 1].id));
                }
            }
            Out::None
        }
        Act::ApplyRolled if activate => {
            if let ConditionsWindow::Diseases { rolled, .. } = window {
                if let Some((_, id)) = rolled.take() {
                    if !view.record.diseases.contains(&id) {
                        return Out::Do(ConditionAction::AddDisease(id));
                    }
                }
            }
            Out::None
        }
        Act::PickDisease if activate => Out::PickDisease,
        Act::PickReading if activate => Out::PickReading,
        Act::Read(id) if activate => {
            let read = fallout_db::play::reading(view.perks, view.consumables, view.record);
            match read.into_iter().find(|x| x.id == id) {
                Some(x) => Out::Confirm(format!("remove {} from what they've read", x.name), ConditionAction::Read(id, false)),
                None => Out::None,
            }
        }
        _ => Out::None,
    }
}

/// The addictive consumables, for the "add an addiction" picker.
pub fn addictive(view: &ConditionsView) -> Vec<(i64, String)> {
    let mut list: Vec<(i64, String)> = view
        .conditions
        .addiction_of
        .keys()
        .map(|id| (*id, view.names.consumables.get(id).cloned().unwrap_or_else(|| format!("consumable {id}"))))
        .collect();
    list.sort_by(|a, b| a.1.cmp(&b.1));
    list
}

/// What they could have read, and whether that would add anything.
pub fn reading_options(view: &ConditionsView) -> Vec<(i64, String, bool)> {
    let read = fallout_db::play::reading(view.perks, view.consumables, view.record);
    let have = |id: i64| read.iter().any(|x| x.id == id && x.state != fallout_core::ReadingState::Forgotten);
    fallout_db::play::publications(view.perks, view.consumables).into_iter().map(|x| (x.id, x.name, !have(x.id))).collect()
}

/// Every disease, and whether the character could catch it (not had now).
pub fn disease_options(view: &ConditionsView) -> Vec<(i64, String, bool)> {
    view.conditions
        .diseases
        .iter()
        .map(|d| (d.id, d.name.clone(), !view.record.diseases.contains(&d.id)))
        .collect()
}
