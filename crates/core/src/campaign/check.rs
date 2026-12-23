//! What's still missing from a campaign. Advice, never a limit.

use super::model::{Kind, LinkKind, Node, Outline};
use super::pacing::{fight_advice, fill_text, Pace};
use super::slots::{slots_of, CAMPAIGN};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advice {
    /// What it's about; `None` is the campaign itself.
    pub node: Option<String>,
    pub text: String,
}

/// The outcomes a GM wrote: one on each line.
fn lines(text: &str) -> usize {
    text.lines().filter(|l| !l.trim().is_empty()).count()
}

fn about(o: &Outline, n: &Node, p: &Pace, out: &mut Vec<String>) {
    let empty: Vec<&str> = slots_of(n.kind).iter().filter(|s| s.needed && n.slot(s.key).is_empty()).map(|s| s.label).collect();
    if !empty.is_empty() {
        out.push(format!("still open: {}", empty.join(", ")));
    }
    let kids = o.children(Some(&n.id));
    match n.kind {
        Kind::Chapter if kids.is_empty() => out.push("no quests in this chapter".into()),
        Kind::Quest => {
            if !n.slot("decision").is_empty() && lines(n.slot("outcomes")) == 1 {
                out.push("the big decision has only one outcome written down: one line for each choice".into());
            }
            if kids.is_empty() {
                out.push("no scenes in this quest".into());
            }
        }
        Kind::Act if kids.is_empty() => out.push("no scenes in this act".into()),
        Kind::Scene if !n.fight.foes.is_empty() && !n.fight.meant => {
            if let Some(a) = p.at.get(&n.id) {
                let advice = fight_advice(&n.fight, a.level, o.campaign.characters);
                if advice.word != "average" && advice.word != "hard" {
                    out.push(format!("the fight is {} for level {}", advice.word, a.level));
                }
            }
        }
        _ => {}
    }
    let choices = o.links.iter().filter(|l| l.from == n.id && l.kind == LinkKind::Choice).count();
    if choices == 1 {
        out.push("there's only one way on from here, though it's marked as a choice".into());
    }
}

/// In play order, the campaign's own first.
pub fn check(o: &Outline, p: &Pace) -> Vec<Advice> {
    let mut out = Vec::new();
    let empty: Vec<&str> = CAMPAIGN
        .iter()
        .filter(|s| s.needed && o.campaign.slots.get(s.key).is_none_or(|t| t.trim().is_empty()))
        .map(|s| s.label)
        .collect();
    if !empty.is_empty() {
        out.push(Advice { node: None, text: format!("still open: {}", empty.join(", ")) });
    }
    for id in &p.order {
        let Some(n) = o.node(id) else { continue };
        let mut texts = Vec::new();
        about(o, n, p, &mut texts);
        // in a circle, nothing in it can ever start
        if circle(o, id) {
            texts.push("it has to come before itself: check what unlocks it".into());
        }
        texts.extend(p.gaps.iter().filter(|g| g.node.as_deref() == Some(id)).map(|g| gap_text(o, g)));
        out.extend(texts.into_iter().map(|text| Advice { node: Some(id.clone()), text }));
    }
    out.extend(p.gaps.iter().filter(|g| g.node.is_none()).map(|g| Advice { node: None, text: gap_text(o, g) }));
    out
}

fn circle(o: &Outline, id: &str) -> bool {
    let next = |from: &str| o.links.iter().filter(|l| l.from == from && l.kind != LinkKind::Leads).map(|l| l.to.clone()).collect::<Vec<_>>();
    let mut seen = next(id);
    let mut k = 0;
    while k < seen.len() {
        for n in next(&seen[k].clone()) {
            if !seen.contains(&n) {
                seen.push(n);
            }
        }
        k += 1;
    }
    seen.iter().any(|s| s == id)
}

/// "they'll be level 4, and it's written for 6: 500 XP short. That's about
/// ..."
pub fn gap_text(o: &Outline, g: &super::pacing::Gap) -> String {
    let there = if g.node.is_some() { "it's written for" } else { "you want them to end at" };
    if g.over {
        return format!("they'll be about level {}, and {there} {}: raise the fights, or give less XP before this", g.have, g.want);
    }
    if o.campaign.milestones {
        let n = g.want - g.have;
        return format!("they'll be about level {}, and {there} {}: {n} more milestone{} before this", g.have, g.want, if n == 1 { "" } else { "s" });
    }
    format!(
        "they'll be about level {}, and {there} {}: {} XP short. That's {}",
        g.have,
        g.want,
        g.short,
        fill_text(g.short, g.have, o.campaign.characters)
    )
}

#[cfg(test)]
mod tests {
    use super::super::model::{Foe, Link};
    use super::super::pacing::pace;
    use super::super::templates::tests::sample;
    use super::*;
    use crate::npc_rules::NpcType;

    #[test]
    fn what_is_missing_is_found() {
        let mut o = sample("prize", 1, None);
        let has = |o: &Outline, id: &str, what: &str| check(o, &pace(o, None)).iter().any(|a| a.node.as_deref() == Some(id) && a.text.contains(what));
        let quest = o.nodes.iter().find(|n| n.title == "What it's for").unwrap().id.clone();
        let first = o.nodes.iter().find(|n| n.title == "A dangerous secret").unwrap().id.clone();
        let scene = o.nodes.iter().find(|n| n.kind == Kind::Scene).unwrap().id.clone();
        assert!(has(&o, &quest, "still open: goal, when it starts, the big decision, outcomes, rewards, fallout"));
        assert!(has(&o, &quest, "XP short"));
        let q = o.node_mut(&quest).unwrap();
        q.slots.insert("decision".into(), "keep it or share it".into());
        q.slots.insert("outcomes".into(), "kept: war".into());
        assert!(has(&o, &quest, "only one outcome"));
        o.node_mut(&quest).unwrap().slots.insert("outcomes".into(), "kept: war\n\nshared: peace".into());
        assert!(!has(&o, &quest, "only one outcome"));
        o.node_mut(&scene).unwrap().fight.foes = vec![Foe::made_up("boss", 9, NpcType::Major, 4)];
        assert!(has(&o, &scene, "beyond hard"));
        o.node_mut(&scene).unwrap().fight.meant = true;
        assert!(!has(&o, &scene, "beyond hard"));
        o.links.push(Link { id: "x".into(), from: quest.clone(), to: first.clone(), ..Default::default() });
        assert!(has(&o, &first, "before itself"));
    }

    #[test]
    fn a_goal_for_the_end_is_checked() {
        let mut o = sample("blank", 3, Some(5));
        let text = |o: &Outline| check(o, &pace(o, None)).pop().unwrap();
        assert!(text(&o).node.is_none());
        assert!(text(&o).text.contains("you want them to end at 5"), "{}", text(&o).text);
        o.campaign.milestones = true;
        assert!(text(&o).text.contains("1 more milestone before"), "{}", text(&o).text);
    }
}
