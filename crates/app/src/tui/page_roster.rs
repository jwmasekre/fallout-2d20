//! A character's companion and allies in the terminal (the sheet's
//! "companion / allies" window). A child of `party_roster`, so changes go
//! through the roster's own `apply`.

use fallout_db::{
    dr_cell, Db, NpcBlock, NpcRole, NpcStats, PartyNpc, Reputation, DEFAULT_REPUTATION, REPUTATION_RANKS,
    SKILL_COLUMNS, SPECIAL_NAMES,
};
use ratatui::text::{Line, Span};
use tokio::runtime::Runtime;

use super::{Op, Roster};
use crate::tui::ui::{self, Item, Key, Picker, Prompt};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Add,
    Block(usize),
    Hp(usize),
    Luck(usize),
    Injury(usize, usize),
    AddInjury(usize),
    Notes(usize),
    Rank(usize, usize),
    Negative(usize, usize),
    RepNotes(usize, usize),
    SyncLevel(usize),
    SpendAttribute(usize),
    SpendSkill(usize),
    TakePerk(usize),
    Remove(usize),
    Close,
}

/// What a picker is choosing for the roster.
pub enum Pick {
    /// Codex entries (indexes into the roster's codex).
    Codex(Vec<usize>),
    Role,
    Injury(usize),
    Attribute(usize),
    Skill(usize),
    Perk(usize, Vec<usize>),
    Remove(usize),
}

/// What is being typed for the roster.
pub enum Type {
    Search,
    Notes(usize),
    RepNotes(usize, usize),
}

pub enum Out {
    None,
    Pick(Picker, Pick),
    Type(Prompt, Type),
    Close,
}

fn button(text: &str, act: Act) -> Item<Act> {
    Item::act(Line::styled(format!("[ {text} ]"), ui::accent()), act)
}

/// The NPC's stat block as text, for the detail pane.
pub fn block_text(block: &NpcBlock) -> String {
    let opt = |v: Option<i64>| v.map(|x| x.to_string()).unwrap_or_else(|| "-".into());
    let mut t = format!("{}\n{}\n", block.summary.name.to_uppercase(), block.level_line());
    match &block.stats {
        NpcStats::Creature { body, mind, melee, guns, other } => {
            t.push_str(&format!(
                "\nBODY {body}  MIND {mind}  MELEE {}  GUNS {}  OTHER {}\n",
                opt(*melee),
                opt(*guns),
                opt(*other)
            ));
        }
        NpcStats::Character { special, skills, carry_weight, melee_bonus, luck_points, .. } => {
            let s: Vec<String> = SPECIAL_NAMES.iter().zip(special.iter()).map(|(n, v)| format!("{n} {v}")).collect();
            t.push_str(&format!("\n{}\n", s.join("  ")));
            let sk: Vec<String> =
                skills.iter().map(|(n, r, tag)| format!("{}{n} {r}", if *tag { "*" } else { "" })).collect();
            if !sk.is_empty() {
                t.push_str(&format!("skills: {}\n", sk.join(", ")));
            }
            t.push_str(&format!(
                "carry {}  melee +{}CD  luck {}\n",
                opt(*carry_weight),
                melee_bonus.unwrap_or(0),
                opt(*luck_points)
            ));
        }
    }
    t.push_str(&format!(
        "HP {}  initiative {}  defense {}\n",
        opt(block.health),
        opt(block.initiative),
        opt(block.defense)
    ));
    t.push_str(&format!(
        "DR phys {}; energy {}; rad {}; poison {}\n",
        dr_cell(block.phys_dr, &block.phys_by_location),
        dr_cell(block.enrg_dr, &block.enrg_by_location),
        dr_cell(block.rads_dr, &block.rads_by_location),
        block.pois_dr.map(fallout_db::dr_text).unwrap_or_else(|| "-".into())
    ));
    if !block.attacks.is_empty() {
        t.push_str("\nattacks\n");
        for a in &block.attacks {
            t.push_str(&format!("{}: {}, {}\n", a.name.to_uppercase(), a.test(), a.damage_line()));
        }
    }
    if !block.abilities.is_empty() {
        t.push_str("\nspecial abilities\n");
        for a in &block.abilities {
            match &a.name {
                Some(n) => t.push_str(&format!("{n}: {}\n", a.text)),
                None => t.push_str(&format!("{}\n", a.text)),
            }
        }
    }
    if !block.items.is_empty() {
        t.push_str(&format!("\ninventory: {}\n", block.items.join(", ")));
    }
    t
}

/// Loads the roster's NPCs the first time.
pub fn prepare(roster: &mut Roster, runtime: &Runtime, db: &Db) {
    if !roster.loaded {
        roster.reload(runtime, db);
    }
}

pub fn status(roster: &Roster) -> Option<String> {
    roster.message.as_ref().map(|(_, t)| t.clone())
}

pub fn rows(roster: &Roster, width: usize) -> Vec<Item<Act>> {
    let mut out: Vec<Item<Act>> = vec![Item::head("companion and allies"), Item::blank()];
    out.push(button("add from the codex...", Act::Add));
    out.push(Item::styled("the whole party's NPCs, and editing their stat blocks, are on the GUI's manage campaign page", ui::dim()));
    if roster.npcs.is_empty() {
        out.push(Item::blank());
        out.push(Item::styled("no companion or allies yet", ui::dim()));
    }
    for (i, npc) in roster.npcs.iter().enumerate() {
        out.push(Item::blank());
        let book = npc.source.clone().map(|s| format!("party copy of {s}")).unwrap_or_else(|| "party copy".into());
        out.push(
            Item::act(
                Line::from(vec![
                    Span::styled(npc.name().to_string(), ui::head()),
                    Span::styled(format!("  {}, level {} {}", npc.role.label(), npc.draft.level, npc.draft.rank_label()), ui::dim()),
                ]),
                Act::Block(i),
            )
            .detail(block_text(&npc.draft.to_block(&book))),
        );
        let max = npc.max_health();
        let hp_style = if npc.defeated() { ui::bad() } else { ui::strong() };
        out.push(
            Item::act(
                Line::from(vec![
                    Span::styled(format!("  {:<12}", "HP"), ui::dim()),
                    Span::styled(format!("< {}/{max} >", npc.current_health), hp_style),
                    Span::styled(if npc.defeated() { "  defeated (enter: 1 HP after the fight)" } else { "" }, ui::bad()),
                ]),
                Act::Hp(i),
            )
            .detail("left / right: one less / more"),
        );
        out.push(Item::act(format!("  {:<12}< {} >", "luck", npc.luck_points), Act::Luck(i)));
        for (k, inj) in npc.injuries.iter().enumerate() {
            out.push(Item::act(Line::styled(format!("  injured: {inj}   [ treated ]"), ui::bad()), Act::Injury(i, k)));
        }
        out.push(Item::act(format!("  [ add an injury ]"), Act::AddInjury(i)));
        let notes = if npc.notes.trim().is_empty() { "(none)".to_string() } else { ui::clip(&npc.notes.replace('\n', " "), width.saturating_sub(16)) };
        out.push(Item::act(format!("  {:<12}{notes}", "notes"), Act::Notes(i)).detail(format!("{}\n\nenter: edit", npc.notes)));
        // reputation with each party character
        if !roster.members.is_empty() {
            out.push(Item::styled("  reputation", ui::strong()));
            let rows = roster.reputation.get(&npc.id).cloned().unwrap_or_default();
            for (m, member) in roster.members.iter().enumerate() {
                let rep = rows.iter().find(|r| r.character_id == member.id);
                let rank = rep.map(|r| r.rank).unwrap_or(DEFAULT_REPUTATION).clamp(0, 5);
                let (name, text) = REPUTATION_RANKS[rank as usize];
                out.push(
                    Item::act(format!("    {:<20}< {rank} {name} >", ui::clip(&member.name, 19)), Act::Rank(i, m))
                        .detail(format!("{name}: {text}\n\na character may use ATTRIBUTE + reputation rank in place of a skill when dealing with this NPC")),
                );
                out.push(
                    Item::act(format!("    {:<20}< {} >", "negative influences", rep.map(|r| r.negative).unwrap_or(0)), Act::Negative(i, m))
                        .detail("each one increases the complication range of the next reputation test by 1"),
                );
                let rnotes = rep.map(|r| r.notes.clone()).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "(none)".into());
                out.push(Item::act(format!("    {:<20}{rnotes}", "notes"), Act::RepNotes(i, m)));
            }
        }
        if npc.role == NpcRole::Companion {
            out.push(Item::styled("  companion", ui::strong()));
            let owner_level = npc.owner_id.as_deref().and_then(|o| roster.member_level(o));
            match owner_level {
                Some(l) if l > npc.draft.level => {
                    out.push(Item::act(Line::styled(format!("    behind its owner (level {l})   [ level up to {l} ]"), ui::warn()), Act::SyncLevel(i)));
                }
                Some(l) => out.push(Item::styled(format!("    same level as its owner ({l})"), ui::dim())),
                None => out.push(Item::styled("    no owner", ui::dim())),
            }
            if npc.pending_attributes > 0 {
                out.push(Item::act(format!("    [ spend {} attribute point(s) ]", npc.pending_attributes), Act::SpendAttribute(i)));
            }
            if npc.pending_skills > 0 && !npc.draft.is_creature() {
                out.push(Item::act(format!("    [ spend {} skill rank(s) ]", npc.pending_skills), Act::SpendSkill(i)));
            }
            out.push(Item::text(format!(
                "    companion perks: {} of {}{}",
                npc.companion_perks.len(),
                npc.perks_allowed(),
                if npc.companion_perks.is_empty() { String::new() } else { format!(": {}", npc.companion_perks.join(", ")) }
            )));
            if npc.perks_left() > 0 {
                out.push(Item::act("    [ take a companion perk ]", Act::TakePerk(i)));
            }
        }
        out.push(Item::act(Line::styled(format!("  [ remove {} ]", npc.name()), ui::dim()), Act::Remove(i)));
    }
    out.push(Item::blank());
    out.push(button("close", Act::Close));
    out
}

fn save(npc: PartyNpc) -> Vec<Op> {
    vec![Op::Save(Box::new(npc))]
}

fn rep_of(roster: &Roster, i: usize, m: usize) -> Option<(String, Reputation)> {
    let npc = roster.npcs.get(i)?;
    let member = roster.members.get(m)?;
    let rep = roster
        .reputation
        .get(&npc.id)
        .and_then(|rows| rows.iter().find(|r| r.character_id == member.id).cloned())
        .unwrap_or(Reputation { character_id: member.id.clone(), rank: DEFAULT_REPUTATION, negative: 0, notes: String::new() });
    Some((npc.id.clone(), rep))
}

pub fn act(roster: &mut Roster, act: Act, key: Key, runtime: &Runtime, db: &Db) -> Out {
    let activate = matches!(key, Key::Activate);
    let step = match key {
        Key::Inc => Some(1),
        Key::Dec => Some(-1),
        _ => None,
    };
    let mut ops: Vec<Op> = Vec::new();
    let npc = |i: usize| roster.npcs.get(i).cloned();
    match act {
        Act::Close if activate => return Out::Close,
        Act::Add if activate => {
            return Out::Type(
                Prompt::new("add from the codex: search", roster.search.clone()).with_note("part of a name, keyword or family (empty lists everything)"),
                Type::Search,
            );
        }
        Act::Hp(i) => {
            let Some(mut n) = npc(i) else { return Out::None };
            let max = n.max_health();
            match (step, n.defeated(), activate) {
                (Some(d), _, _) => n.current_health = (n.current_health + d).clamp(0, max),
                (None, true, true) => n.current_health = 1,
                _ => return Out::None,
            }
            ops = save(n);
        }
        Act::Luck(i) => {
            let (Some(mut n), Some(d)) = (npc(i), step) else { return Out::None };
            n.luck_points = (n.luck_points + d).max(0);
            ops = save(n);
        }
        Act::Injury(i, k) if activate => {
            let Some(mut n) = npc(i) else { return Out::None };
            if k < n.injuries.len() {
                n.injuries.remove(k);
                ops = save(n);
            }
        }
        Act::AddInjury(i) if activate => {
            let Some(n) = npc(i) else { return Out::None };
            let options = n.draft.hits().locations().iter().map(|l| (l.to_string(), true)).collect();
            return Out::Pick(Picker::new("injured where?", options), Pick::Injury(i));
        }
        Act::Notes(i) if activate => {
            let Some(n) = npc(i) else { return Out::None };
            return Out::Type(Prompt::new(format!("notes: {}", n.name()), n.notes.clone()).multiline(), Type::Notes(i));
        }
        Act::Rank(i, m) => {
            let (Some((npc_id, mut rep)), Some(d)) = (rep_of(roster, i, m), step) else { return Out::None };
            rep.rank = (rep.rank + d).clamp(0, 5);
            ops.push(Op::SetRep(npc_id, rep));
        }
        Act::Negative(i, m) => {
            let (Some((npc_id, mut rep)), Some(d)) = (rep_of(roster, i, m), step) else { return Out::None };
            rep.negative = (rep.negative + d).max(0);
            ops.push(Op::SetRep(npc_id, rep));
        }
        Act::RepNotes(i, m) if activate => {
            let Some((_, rep)) = rep_of(roster, i, m) else { return Out::None };
            return Out::Type(Prompt::new("reputation notes", rep.notes), Type::RepNotes(i, m));
        }
        Act::SyncLevel(i) if activate => ops.push(Op::SyncLevel(i)),
        Act::SpendAttribute(i) if activate => {
            let Some(n) = npc(i) else { return Out::None };
            let creature = n.draft.is_creature();
            let names: Vec<&str> = if creature { vec!["Body", "Mind"] } else { SPECIAL_NAMES.to_vec() };
            let options = names
                .iter()
                .enumerate()
                .map(|(k, name)| {
                    let tip = if (creature && k == 0) || (!creature && k == 2) { " (also +1 HP)" } else { "" };
                    (format!("+1 {name}{tip}"), true)
                })
                .collect();
            return Out::Pick(Picker::new(format!("{} attribute point(s) to spend", n.pending_attributes), options), Pick::Attribute(i));
        }
        Act::SpendSkill(i) if activate => {
            let Some(n) = npc(i) else { return Out::None };
            let options = SKILL_COLUMNS.iter().enumerate().map(|(k, (_, name))| (format!("{name} ({})", n.draft.skills[k]), true)).collect();
            return Out::Pick(Picker::new(format!("{} skill rank(s) to spend", n.pending_skills), options), Pick::Skill(i));
        }
        Act::TakePerk(i) if activate => {
            let Some(n) = npc(i) else { return Out::None };
            let available: Vec<usize> = roster
                .companion_perks
                .iter()
                .enumerate()
                .filter(|(_, p)| !n.companion_perks.iter().any(|t| Some(t) == p.name.as_ref()))
                .map(|(k, _)| k)
                .collect();
            let options = available
                .iter()
                .map(|k| (roster.companion_perks[*k].name.clone().unwrap_or_default(), true))
                .collect();
            let mut p = Picker::new("companion perk", options);
            for k in &available {
                let perk = &roster.companion_perks[*k];
                p = p.with_note(format!("{}: {}", perk.name.clone().unwrap_or_default(), perk.text));
            }
            return Out::Pick(p, Pick::Perk(i, available));
        }
        Act::Remove(i) if activate => {
            let Some(n) = npc(i) else { return Out::None };
            return Out::Pick(
                Picker::new(format!("remove {}?", n.name()), vec![("yes, remove".into(), true), ("keep".into(), true)]),
                Pick::Remove(i),
            );
        }
        _ => {}
    }
    roster.apply(ops, runtime, db);
    Out::None
}

/// A roster picker chose option `k`. May open the next picker.
pub fn picked(roster: &mut Roster, pick: Pick, k: usize, runtime: &Runtime, db: &Db) -> Option<(Picker, Pick)> {
    let mut ops: Vec<Op> = Vec::new();
    match pick {
        Pick::Codex(list) => {
            roster.pick = list.get(k).copied();
            let roles: Vec<(String, bool)> =
                NpcRole::ALL.iter().filter(|r| **r != NpcRole::Npc).map(|r| (r.label().to_string(), true)).collect();
            return Some((
                Picker::new("as a", roles).with_note("a companion follows one character (one each), is levelled up to their level, and takes companion perks"),
                Pick::Role,
            ));
        }
        Pick::Role => {
            roster.role = if k == 0 { NpcRole::Companion } else { NpcRole::Ally };
            roster.add(runtime, db);
        }
        Pick::Injury(i) => {
            if let Some(mut n) = roster.npcs.get(i).cloned() {
                if let Some(loc) = n.draft.hits().locations().get(k) {
                    n.injuries.push(loc.to_string());
                    ops = save(n);
                }
            }
        }
        Pick::Attribute(i) => {
            if let Some(mut n) = roster.npcs.get(i).cloned() {
                if n.spend_attribute(k).is_ok() {
                    ops = save(n);
                }
            }
        }
        Pick::Skill(i) => {
            if let Some(mut n) = roster.npcs.get(i).cloned() {
                if n.spend_skill(k).is_ok() {
                    ops = save(n);
                }
            }
        }
        Pick::Perk(i, available) => {
            if let (Some(mut n), Some(p)) = (roster.npcs.get(i).cloned(), available.get(k).and_then(|x| roster.companion_perks.get(*x)).cloned()) {
                match n.add_companion_perk(&p) {
                    Ok(()) => ops = save(n),
                    Err(e) => roster.message = Some((false, e)),
                }
            }
        }
        Pick::Remove(i) => {
            if k == 0 {
                if let Some(n) = roster.npcs.get(i) {
                    ops.push(Op::Remove(n.id.clone()));
                }
            }
        }
    }
    roster.apply(ops, runtime, db);
    None
}

/// Text was typed for the roster. May open a picker.
pub fn typed(roster: &mut Roster, what: Type, text: String, runtime: &Runtime, db: &Db) -> Option<(Picker, Pick)> {
    match what {
        Type::Search => {
            roster.search = text.trim().to_string();
            let search = roster.search.to_lowercase();
            let list: Vec<usize> = roster
                .codex
                .iter()
                .enumerate()
                .filter(|(_, s)| search.is_empty() || s.matches(&search))
                .map(|(i, _)| i)
                .collect();
            if list.is_empty() {
                roster.message = Some((false, "nothing in the codex matches that".into()));
                return None;
            }
            let options =
                list.iter().map(|i| { let s = &roster.codex[*i]; (format!("{}  ({} {}, {})", s.name, s.level, s.rank, s.sourcebook), true) }).collect();
            return Some((Picker::new("add from the codex", options), Pick::Codex(list)));
        }
        Type::Notes(i) => {
            if let Some(mut n) = roster.npcs.get(i).cloned() {
                n.notes = text;
                roster.apply(save(n), runtime, db);
            }
        }
        Type::RepNotes(i, m) => {
            if let Some((npc_id, mut rep)) = rep_of(roster, i, m) {
                rep.notes = text;
                roster.apply(vec![Op::SetRep(npc_id, rep)], runtime, db);
            }
        }
    }
    None
}
