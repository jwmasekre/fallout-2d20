//! The addiction roll after an addictive consumable, in the terminal. A
//! child of `conditions_window`.

use fallout_core::{combat_face_label, roll_addiction, Rng};

use super::{AddictionPrompt, PromptOutcome, Stage};
use crate::tui::ui::{self, Item, Key};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Ok,
    SelfRoll,
    RollForMe,
    Yes,
    No,
    Doses,
    Roll,
    Reroll,
}

pub fn title(p: &AddictionPrompt) -> String {
    format!("{}: addiction roll", p.name)
}

pub fn rows(p: &AddictionPrompt, width: usize) -> Vec<Item<Act>> {
    let mut out: Vec<Item<Act>> = Vec::new();
    let doses_word = if p.alcohol { "alcoholic drink" } else { "dose" };
    if let Some(why) = p.rules.immune {
        out.extend(ui::para(&format!("{} is addictive, but no roll is needed.", p.name), width, 0, ui::base()));
        out.extend(ui::para(why, width, 0, ui::dim()));
        out.push(Item::act("[ ok ]", Act::Ok));
        return out;
    }
    out.extend(ui::para(
        &format!(
            "{} is addictive ({}). Roll one combat die per {doses_word} this session; {} or more Effects means addicted.",
            p.name, p.rating, p.rating
        ),
        width,
        0,
        ui::base(),
    ));
    if p.rules.fewer_dice > 0 {
        out.push(Item::styled(format!("Chem Resistant: roll {} fewer.", p.rules.fewer_dice), ui::dim()));
    }
    if p.rules.reroll {
        out.push(Item::styled("Blood Cleanser: you may re-roll the addiction roll.", ui::dim()));
    }
    out.push(Item::blank());
    match &p.stage {
        Stage::Choose => {
            out.push(Item::act("[ I'll roll ]", Act::SelfRoll));
            out.push(Item::act("[ roll for me ]", Act::RollForMe));
        }
        Stage::AskSelf => {
            out.push(Item::text("are you now addicted?"));
            out.push(Item::act("[ yes ]", Act::Yes));
            out.push(Item::act("[ no ]", Act::No));
        }
        Stage::Doses(text) => {
            out.push(Item::act(format!("{doses_word}s this session, this one included: < {text} >"), Act::Doses));
            out.push(Item::act("[ roll ]", Act::Roll));
        }
        Stage::Result(roll) => {
            if roll.faces.is_empty() {
                out.push(Item::text("no dice to roll"));
            } else {
                let faces: Vec<&str> = roll.faces.iter().map(|f| combat_face_label(*f)).collect();
                out.push(Item::text(format!("rolled {} ({} Effects)", faces.join("  "), roll.effects)));
            }
            if roll.addicted {
                out.push(Item::styled(format!("addicted to {}", p.name), ui::bad()));
            } else {
                out.push(Item::text("not addicted"));
            }
            out.push(Item::act("[ ok ]", Act::Ok));
            if p.rules.reroll && !p.rerolled && !roll.faces.is_empty() {
                out.push(Item::act("[ re-roll (Blood Cleanser) ]", Act::Reroll));
            }
        }
    }
    out
}

pub fn act(p: &mut AddictionPrompt, act: Act, key: Key) -> PromptOutcome {
    if let (Act::Doses, Stage::Doses(text)) = (act, &mut p.stage) {
        let n = text.trim().parse::<u32>().unwrap_or(1);
        match key {
            Key::Inc => *text = (n + 1).min(50).to_string(),
            Key::Dec => *text = n.saturating_sub(1).max(1).to_string(),
            Key::Char(c) if c.is_ascii_digit() => {
                let typed = format!("{}{c}", if n == 1 && text.trim() == "1" { String::new() } else { text.trim().to_string() });
                *text = typed.parse::<u32>().unwrap_or(1).clamp(1, 50).to_string();
            }
            _ => {}
        }
        return PromptOutcome::Open;
    }
    if !matches!(key, Key::Activate) {
        return PromptOutcome::Open;
    }
    match act {
        Act::Ok => {
            if let Stage::Result(roll) = &p.stage {
                return if roll.addicted { PromptOutcome::Addicted } else { PromptOutcome::NotAddicted };
            }
            return PromptOutcome::NotAddicted;
        }
        Act::SelfRoll => p.stage = Stage::AskSelf,
        Act::RollForMe => p.stage = Stage::Doses("1".to_string()),
        Act::Yes => return PromptOutcome::Addicted,
        Act::No => return PromptOutcome::NotAddicted,
        Act::Roll => {
            if let Stage::Doses(text) = &p.stage {
                if let Some(d) = text.trim().parse::<u32>().ok().filter(|d| (1..=50).contains(d)) {
                    p.doses = d;
                    p.stage = Stage::Result(roll_addiction(&mut Rng::from_time(), p.rules.dice(d), p.rating));
                }
            }
        }
        Act::Reroll => {
            p.rerolled = true;
            p.stage = Stage::Result(roll_addiction(&mut Rng::from_time(), p.rules.dice(p.doses), p.rating));
        }
        Act::Doses => {}
    }
    PromptOutcome::Open
}
