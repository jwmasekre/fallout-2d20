//! The campaign as Markdown, to print or read at the table.

use std::fmt::Write;

use super::model::{EntryKind, Kind, LinkKind, Node, Outline};
use super::pacing::{fight_advice, Pace};
use super::slots::{slots_of, Slot, CAMPAIGN};

/// An answer, so that its lines stay lines.
fn answer(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    match lines.as_slice() {
        [one] => format!(" {one}\n"),
        many => many.iter().fold("\n".to_string(), |s, l| s + "\n- " + l.trim_start_matches(['-', '*', ' '])) + "\n",
    }
}

fn answers(out: &mut String, slots: &[Slot], get: impl Fn(&str) -> String) {
    for s in slots {
        let text = get(s.key);
        if !text.trim().is_empty() {
            let _ = write!(out, "**{}:**{}\n", capital(s.label), answer(&text));
        }
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn node(o: &Outline, p: &Pace, n: &Node, depth: usize, out: &mut String) {
    let _ = writeln!(out, "{} {}\n", "#".repeat(depth.min(6)), n.title.trim());
    let mut facts: Vec<String> = Vec::new();
    if n.kind == Kind::Quest {
        facts.push(format!("{} quest, {}", if n.optional { "side" } else { "main" }, if n.major { "major" } else { "minor" }));
        facts.extend(n.levels_text().map(|l| format!("written for {l}")));
    } else if n.optional {
        facts.push("optional".into());
    }
    if let Some(a) = p.at.get(&n.id) {
        facts.push(format!("characters will be roughly level {}", a.text()));
    }
    let _ = writeln!(out, "*{}*\n", facts.join("; "));
    for l in o.links.iter().filter(|l| l.to == n.id) {
        if let Some(from) = o.node(&l.from) {
            let how = match l.kind {
                LinkKind::Unlocks => "After",
                LinkKind::Choice => "One way on from",
                LinkKind::Leads => "Pointed to by",
            };
            let label = if l.label.trim().is_empty() { String::new() } else { format!(" ({})", l.label.trim()) };
            let _ = writeln!(out, "{how}: {}{label}\n", from.title.trim());
        }
    }
    answers(out, slots_of(n.kind), |k| n.slot(k).to_string());
    let here: Vec<&str> = n.entries.iter().filter_map(|e| o.entry(e)).map(|e| e.name.trim()).collect();
    if !here.is_empty() {
        let _ = writeln!(out, "**In it:** {}\n", here.join(", "));
    }
    if !n.fight.foes.is_empty() {
        let level = p.at.get(&n.id).map_or(o.campaign.start_level, |a| a.level);
        let a = fight_advice(&n.fight, level, o.campaign.characters);
        let _ = writeln!(out, "**The fight:** {} XP, {} at level {level}\n", a.xp, a.word);
        for f in &n.fight.foes {
            let _ = writeln!(out, "- {} x {} (level {}, {} XP each)", f.count, f.name.trim(), f.level, f.xp);
        }
        out.push('\n');
    }
    if !n.fight.challenges.is_empty() {
        let list: Vec<String> = n.fight.challenges.iter().map(|d| d.to_string()).collect();
        let _ = writeln!(out, "**Challenges worth XP:** difficulty {}\n", list.join(", "));
    }
    for k in p.order.iter().filter_map(|id| o.node(id)).filter(|k| k.parent.as_deref() == Some(&n.id)) {
        node(o, p, k, depth + 1, out);
    }
}

/// The whole campaign, or one part of it.
pub fn markdown(o: &Outline, p: &Pace, only: Option<&str>) -> String {
    let mut out = String::new();
    if let Some(n) = only.and_then(|id| o.node(id)) {
        node(o, p, n, 1, &mut out);
        return out.trim_end().to_string() + "\n";
    }
    let c = &o.campaign;
    let _ = writeln!(out, "# {}\n", c.name.trim());
    let _ = writeln!(out, "*{} characters, starting at level {}, about level {} at the end*\n", c.characters, c.start_level, p.end.text());
    answers(&mut out, CAMPAIGN, |k| c.slots.get(k).cloned().unwrap_or_default());
    for n in p.order.iter().filter_map(|id| o.node(id)).filter(|n| n.parent.is_none()) {
        node(o, p, n, 2, &mut out);
    }
    for (kind, title) in [
        (EntryKind::Person, "People"),
        (EntryKind::Place, "Places"),
        (EntryKind::Faction, "Factions"),
        (EntryKind::Clue, "Clues"),
        (EntryKind::Deadline, "Deadlines"),
    ] {
        let list: Vec<_> = o.entries.iter().filter(|e| e.kind == kind).collect();
        if list.is_empty() {
            continue;
        }
        let _ = writeln!(out, "## {title}\n");
        for e in list {
            let notes: Vec<&str> = e.notes.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            let sep = if notes.is_empty() { "" } else { ": " };
            let _ = writeln!(out, "- **{}**{sep}{}", e.name.trim(), notes.join(" "));
        }
        out.push('\n');
    }
    if !o.log.is_empty() {
        let _ = writeln!(out, "## What happened\n");
        let mut session = None;
        for l in &o.log {
            if session != Some(l.session) {
                let _ = writeln!(out, "{}### Session {}\n", if session.is_some() { "\n" } else { "" }, l.session);
                session = Some(l.session);
            }
            let about = l.node.as_deref().and_then(|i| o.node(i)).map(|n| format!("{}: ", n.title.trim())).unwrap_or_default();
            let _ = writeln!(out, "- {}{about}{}", if l.kind == super::model::LogKind::Decision { "**Decision.** " } else { "" }, l.text.trim());
        }
    }
    out.trim_end().to_string() + "\n"
}

#[cfg(test)]
mod tests {
    use super::super::model::{Entry, Foe, LogLine};
    use super::super::pacing::pace;
    use super::super::templates::tests::sample;
    use super::*;
    use crate::npc_rules::NpcType;

    #[test]
    fn everything_filled_in_comes_out() {
        let mut o = sample("prize", 1, None);
        o.campaign.name = "Test".into();
        let mut wrote = Vec::new();
        for s in CAMPAIGN {
            wrote.push(format!("answer campaign {}", s.key));
            o.campaign.slots.insert(s.key.into(), wrote.last().unwrap().clone());
        }
        for n in o.nodes.iter_mut() {
            for s in slots_of(n.kind) {
                wrote.push(format!("answer {} {}", n.id, s.key));
                n.slots.insert(s.key.into(), wrote.last().unwrap().clone());
            }
        }
        let scene = o.nodes.iter().position(|n| n.kind == Kind::Scene).unwrap();
        o.nodes[scene].fight.foes = vec![Foe::made_up("Bandit", 1, NpcType::Normal, 8)];
        o.nodes[scene].entries = vec!["e".into()];
        o.entries.push(Entry { id: "e".into(), name: "Old Joe".into(), notes: "limps".into(), ..Default::default() });
        o.log.push(LogLine { session: 2, text: "they ran".into(), ..Default::default() });
        let text = markdown(&o, &pace(&o, None), None);
        for w in &wrote {
            assert!(text.lines().any(|l| l.ends_with(w.as_str())), "{w}");
        }
        for t in ["# Test", "- 8 x Bandit (level 1, 10 XP each)", "80 XP, average at level 1", "**In it:** Old Joe", "- **Old Joe**: limps", "### Session 2", "roughly level 1"] {
            assert!(text.contains(t), "{t}\n{text}");
        }
        let id = o.nodes[scene].id.clone();
        let part = markdown(&o, &pace(&o, None), Some(&id));
        assert!(part.starts_with(&format!("# {}", o.nodes[scene].title)) && !part.contains("Session 2"));
    }

    #[test]
    fn several_lines_become_a_list() {
        assert_eq!(answer("one"), " one\n");
        assert_eq!(answer("- a\n\nb"), "\n\n- a\n- b\n");
    }
}
