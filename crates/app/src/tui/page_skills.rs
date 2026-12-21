//! The skill page in the terminal. A child of `skills_page`.

use std::collections::HashMap;

use fallout_core::{Skill, Special, TagSource};
use fallout_db::{SkillRow, SpecialRow, TraitRow};
use ratatui::text::{Line, Span};

use super::SkillsPage;
use crate::tui::ui::{self, Item, Key, Picker};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Tag(usize),
    Skill(Skill),
}

fn slot_label(page: &SkillsPage, slot: usize, traits: &HashMap<i64, TraitRow>) -> String {
    match page.plan.slots()[slot].source {
        TagSource::Trait(id) => match traits.get(&id) {
            Some(t) => format!("trait: {}", t.name),
            None => "trait tag".to_string(),
        },
        TagSource::Base => "tag skill".to_string(),
        TagSource::Perk(_) => "tag perk".to_string(),
    }
}

pub fn rows(
    page: &SkillsPage,
    skills: &[SkillRow],
    attributes: &[SpecialRow],
    traits: &HashMap<i64, TraitRow>,
    special: &Special,
    width: usize,
) -> Vec<Item<Act>> {
    let plan = &page.plan;
    let mut out: Vec<Item<Act>> = Vec::new();
    out.push(Item::head("skill assignment"));
    out.push(Item::blank());
    out.push(Item::styled("tag skills (+2 to the final value)", ui::strong()));
    for slot in 0..plan.slots().len() {
        let label = slot_label(page, slot, traits);
        let current = plan.tag(slot).map(|s| s.name()).unwrap_or("-");
        let locked = plan.slot_locked(slot);
        let fixed = plan.slot_is_fixed(slot);
        let note = if fixed {
            "  given by the trait"
        } else if locked {
            "  fill the trait tags first"
        } else {
            ""
        };
        let line = Line::from(vec![
            Span::styled(format!("  {label:<28}"), if locked || fixed { ui::dim() } else { ui::base() }),
            Span::styled(format!("< {current} >"), ui::strong()),
            Span::styled(note, ui::dim()),
        ]);
        out.push(Item::act(line, Act::Tag(slot)).detail("enter: choose the skill; left / right: step through them"));
    }
    out.push(Item::blank());
    out.push(Item::styled(
        format!("points remaining: {} of {}", plan.points_remaining(), plan.points_total()),
        ui::strong(),
    ));
    out.push(Item::styled(format!("  {:<18}{:<5}{:^6}  {:<22}{:>5}", "skill", "attr", "ranks", "final", "TN"), ui::dim()));
    for skill in Skill::ALL {
        let info = skills.iter().find(|r| r.id == skill.id());
        let attribute = skill.attribute();
        let attribute_name =
            attributes.iter().find(|a| a.id == attribute.id()).map(|a| a.name.as_str()).unwrap_or(attribute.name());
        let name = info.map(|r| r.name.as_str()).unwrap_or(skill.name());
        let tagged = plan.is_tagged(skill);
        let skilled = plan.skilled_bonus(skill);
        let mut notes = String::new();
        if tagged {
            notes.push_str(" tag+2");
        }
        if skilled > 0 {
            notes.push_str(&format!(" skilled+{skilled}"));
        }
        let fin = format!("{:>2}{} (max {})", plan.effective(skill), notes, plan.max_for(skill));
        let line = Line::from(vec![
            Span::styled(format!("{} {name:<17}", if tagged { '*' } else { ' ' }), ui::strong()),
            Span::styled(format!("{:<5}", attribute.abbreviation()), ui::dim()),
            Span::raw(format!(
                "{} {:>2} {}",
                if plan.can_decrease(skill) { "<" } else { " " },
                plan.base(skill),
                if plan.can_increase(skill) { ">" } else { " " }
            )),
            Span::raw(format!("  {fin:<22}")),
            Span::styled(format!("{:>5}", special[attribute] + plan.effective(skill)), ui::dim()),
        ]);
        let detail = match info {
            Some(r) => format!("{name} ({attribute_name})\n\nexamples: {}\n\n{}", r.examples, r.description),
            None => format!("{name} ({attribute_name})"),
        };
        out.push(Item::act(line, Act::Skill(skill)).detail(format!("{detail}\n\nleft / right: one rank less / more")));
    }
    out.push(Item::blank());
    if let Some(notice) = &page.notice {
        out.extend(ui::para(notice, width, 0, ui::warn()));
    }
    let status = if plan.is_complete() {
        ("all tags chosen and all points spent".to_string(), ui::accent())
    } else if plan.points_remaining() < 0 {
        (
            format!("{} more rank(s) are spent than you have points for: take some back", -plan.points_remaining()),
            ui::warn(),
        )
    } else if plan.tagged().len() < plan.slots().len() {
        ("choose every tag skill, trait tags first, to continue".to_string(), ui::warn())
    } else {
        ("spend every skill point to continue".to_string(), ui::warn())
    };
    out.extend(ui::para(&status.0, width, 0, status.1));
    out
}

/// The options a tag slot offers: "-" first, then the skills.
fn tag_options(page: &SkillsPage, slot: usize) -> Vec<Option<Skill>> {
    let mut options: Vec<Option<Skill>> = vec![None];
    options.extend(page.plan.slot_options(slot).into_iter().map(Some));
    if let Some(current) = page.plan.tag(slot) {
        if !options.contains(&Some(current)) {
            options.push(Some(current));
        }
    }
    options
}

/// The picker for a tag slot (enter on it), or `None` when it can't change.
pub fn tag_picker(page: &SkillsPage, slot: usize, traits: &HashMap<i64, TraitRow>) -> Option<Picker> {
    if page.plan.slot_locked(slot) || page.plan.slot_is_fixed(slot) {
        return None;
    }
    let current = page.plan.tag(slot);
    let options = tag_options(page, slot);
    let at = options.iter().position(|o| *o == current).unwrap_or(0);
    let labels = options.iter().map(|o| (o.map(|s| s.name()).unwrap_or("-").to_string(), true)).collect();
    Some(Picker::new(slot_label(page, slot, traits), labels).at(at))
}

/// The slot's option `index` was picked.
pub fn set_tag_index(page: &mut SkillsPage, slot: usize, index: usize) {
    let options = tag_options(page, slot);
    if let Some(choice) = options.get(index) {
        set_tag(page, slot, *choice);
    }
}

fn set_tag(page: &mut SkillsPage, slot: usize, skill: Option<Skill>) {
    match page.plan.set_tag(slot, skill) {
        Ok(0) => page.notice = None,
        Ok(returned) => {
            let name = skill.map(|s| s.name()).unwrap_or("that skill");
            page.notice = Some(format!(
                "tagging {name} would put it over its maximum, so {returned} rank(s) went back to your pool"
            ));
        }
        Err(e) => page.notice = Some(format!("cannot do that: {e:?}")),
    }
}

pub fn act(page: &mut SkillsPage, act: Act, key: Key) {
    match act {
        Act::Tag(slot) => {
            if page.plan.slot_locked(slot) || page.plan.slot_is_fixed(slot) {
                return;
            }
            let options = tag_options(page, slot);
            let n = options.len();
            let i = options.iter().position(|o| *o == page.plan.tag(slot)).unwrap_or(0);
            let next = match key {
                Key::Inc => (i + 1) % n,
                Key::Dec => (i + n - 1) % n,
                _ => return,
            };
            set_tag(page, slot, options[next]);
        }
        Act::Skill(skill) => match key {
            Key::Inc | Key::Activate => {
                if page.plan.can_increase(skill) {
                    page.plan.increase(skill);
                    page.notice = None;
                }
            }
            Key::Dec => {
                if page.plan.can_decrease(skill) {
                    page.plan.decrease(skill);
                    page.notice = None;
                }
            }
            Key::Char(_) => {}
        },
    }
}
