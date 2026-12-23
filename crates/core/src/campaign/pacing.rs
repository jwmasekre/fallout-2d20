//! What level the characters will be at each point of a campaign (7.4.0).
//!
//! XP by the core rulebook (p. 329 and 334): everyone gets the whole total of
//! the enemies beaten or got past, challenges of difficulty 3 and up, and a
//! quest's own reward. Difficulty as in Winter of Atom (p. 42).

use std::collections::{HashMap, HashSet};

use super::model::{Fight, Kind, LinkKind, Node, Outline, Status};
use crate::derived::{level_for_xp, xp_for_level};
use crate::encounter_tables::{difficulty, xp_budget};
use crate::npc_rules::{xp, NpcType};
use crate::rewards::{challenge_xp, quest_xp};

/// The party as it is, from its characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Real {
    /// The average.
    pub xp: i64,
    /// The average, rounded up.
    pub level: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Point {
    xp: i64,
    level: i64,
}

/// Where the characters are when they get to a node, and after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct At {
    pub level: i64,
    pub xp: i64,
    pub level_after: i64,
    pub xp_after: i64,
    /// With only what's required before it, and with everything there is.
    pub low: i64,
    pub high: i64,
    /// It counts: not on a path they aren't expected to take.
    pub counted: bool,
}

impl At {
    /// "4", or "4 (3 to 5)"
    pub fn text(&self) -> String {
        if self.low < self.high {
            format!("{} ({} to {})", self.level, self.low, self.high)
        } else {
            self.level.to_string()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sources {
    pub fights: i64,
    pub quests: i64,
    pub challenges: i64,
    pub allowance: i64,
}

impl Sources {
    pub fn total(&self) -> i64 {
        self.fights + self.quests + self.challenges + self.allowance
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    /// What they aren't ready for; `None` is the end of the campaign.
    pub node: Option<String>,
    pub want: i64,
    pub have: i64,
    /// XP still missing once the gaps before it are filled; 0 when they're
    /// past it, or with milestones.
    pub short: i64,
    /// Levels too high instead of too low.
    pub over: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pace {
    pub at: HashMap<String, At>,
    pub end: At,
    pub sources: Sources,
    pub gaps: Vec<Gap>,
    /// Every node, in the order they're played.
    pub order: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Required,
    Expected,
    Everything,
}

/// Of each set of choices (by the node they come from), the link taken.
type Picks = HashMap<String, String>;

struct Walk<'a> {
    o: &'a Outline,
    kids: &'a HashMap<Option<String>, Vec<&'a Node>>,
    mode: Mode,
    live: HashSet<String>,
    /// What's behind them is in the real XP already.
    real: bool,
    at: HashMap<String, At>,
    sources: Sources,
}

/// Siblings in the order they're played: the GM's, but nothing before what
/// unlocks it.
fn in_order<'a>(o: &'a Outline) -> HashMap<Option<String>, Vec<&'a Node>> {
    let mut kids: HashMap<Option<String>, Vec<&Node>> = HashMap::new();
    for n in &o.nodes {
        kids.entry(n.parent.clone()).or_default().push(n);
    }
    // for each link, the siblings it puts in order: the first pair of
    // ancestors with the same parent
    let mut before: HashSet<(String, String)> = HashSet::new();
    for l in o.links.iter() {
        let (from, to) = (o.lineage(&l.from), o.lineage(&l.to));
        for a in &from {
            if let Some(b) = to.iter().find(|b| b.parent == a.parent) {
                if a.id != b.id {
                    before.insert((a.id.clone(), b.id.clone()));
                }
                break;
            }
        }
    }
    for list in kids.values_mut() {
        list.sort_by_key(|n| n.sort);
        let mut left = std::mem::take(list);
        while !left.is_empty() {
            // going around in circles: the GM's order will do
            let k = left
                .iter()
                .position(|n| !left.iter().any(|m| before.contains(&(m.id.clone(), n.id.clone()))))
                .unwrap_or(0);
            list.push(left.remove(k));
        }
    }
    kids
}

/// The choices, by where they start, each in play order.
fn choices(o: &Outline) -> HashMap<String, Vec<(&str, &Node, bool)>> {
    let mut out: HashMap<String, Vec<(&str, &Node, bool)>> = HashMap::new();
    for l in o.links.iter().filter(|l| l.kind == LinkKind::Choice) {
        if let (Some(_), Some(to)) = (o.node(&l.from), o.node(&l.to)) {
            out.entry(l.from.clone()).or_default().push((&l.id, to, l.likely));
        }
    }
    for list in out.values_mut() {
        list.sort_by_key(|(_, n, _)| n.sort);
    }
    out
}

/// What the GM expects: a way already taken, the likely one, or the first.
fn expected_picks(groups: &HashMap<String, Vec<(&str, &Node, bool)>>) -> Picks {
    groups
        .iter()
        .map(|(from, list)| {
            let taken = list.iter().find(|(_, n, _)| matches!(n.status, Status::Active | Status::Done | Status::Failed));
            let open = || list.iter().filter(|(_, n, _)| n.status != Status::Skipped);
            let pick = taken.or_else(|| open().find(|(_, _, likely)| *likely)).or_else(|| open().next()).unwrap_or(&list[0]);
            (from.clone(), pick.0.to_string())
        })
        .collect()
}

/// The nodes that happen with these choices.
fn live(o: &Outline, picks: &Picks) -> HashSet<String> {
    let mut out: HashSet<String> = HashSet::new();
    let ways: HashMap<&str, Vec<&super::model::Link>> = o.links.iter().filter(|l| l.kind != LinkKind::Leads && o.node(&l.from).is_some()).fold(
        HashMap::new(),
        |mut m, l| {
            m.entry(l.to.as_str()).or_default().push(l);
            m
        },
    );
    loop {
        let before = out.len();
        for n in &o.nodes {
            if out.contains(&n.id) || !n.parent.as_ref().is_none_or(|p| out.contains(p)) {
                continue;
            }
            let open = ways.get(n.id.as_str()).is_none_or(|ls| {
                ls.iter().any(|l| out.contains(&l.from) && (l.kind == LinkKind::Unlocks || picks.get(&l.from) == Some(&l.id)))
            });
            if open {
                out.insert(n.id.clone());
            }
        }
        if out.len() == before {
            return out;
        }
    }
}

impl Walk<'_> {
    fn level(&self, p: &Point) -> i64 {
        if self.o.campaign.milestones {
            p.level
        } else {
            i64::from(level_for_xp(p.xp.max(0) as u64))
        }
    }

    fn all(&mut self, start: Point) -> Point {
        let mut p = start;
        for n in self.kids.get(&None).cloned().unwrap_or_default() {
            self.node(n, &mut p, true, false);
        }
        p
    }

    /// `count` is false inside something that doesn't count, `over` inside
    /// something that's finished.
    fn node(&mut self, n: &Node, p: &mut Point, count: bool, over: bool) {
        let wanted = match self.mode {
            Mode::Required => !n.optional,
            Mode::Expected => !n.optional || n.expected,
            Mode::Everything => true,
        } || matches!(n.status, Status::Active | Status::Done | Status::Failed);
        let count_it = count && wanted && n.status != Status::Skipped && self.live.contains(&n.id);
        let over = over || n.status.over();
        let start = *p;
        let level = self.level(&start);
        // finished, and in the XP they have
        let gains = !(over && self.real);

        let kids = self.kids.get(&Some(n.id.clone())).cloned().unwrap_or_default();
        let shares = kids.len().max(1) as i64;
        let mut handed = 0;
        for (i, k) in kids.iter().enumerate() {
            // what happens on the way, spread over the chapter
            let part = n.allowance * (i as i64 + 1) / shares - handed;
            handed += part;
            if gains {
                p.xp += part;
            }
            self.node(k, p, count_it, over);
        }
        if gains {
            p.xp += n.allowance - handed;
            if count_it {
                self.sources.allowance += n.allowance;
            }
            let foes = n.fight.foes_xp();
            let challenges: i64 = n.fight.challenges.iter().map(|d| challenge_xp(level, *d)).sum();
            let quest = if n.kind == Kind::Quest && n.status != Status::Failed { quest_reward(self.o, n, level) } else { 0 };
            p.xp += foes + challenges + quest;
            if count_it {
                self.sources.fights += foes;
                self.sources.challenges += challenges;
                self.sources.quests += quest;
            }
            if n.milestone {
                p.level += 1;
            }
        }
        let after = self.level(p);
        self.at.insert(
            n.id.clone(),
            At { level, xp: start.xp, level_after: after, xp_after: p.xp, low: level, high: level, counted: count_it },
        );
        if !count_it {
            *p = start;
        }
    }
}

/// What finishing a quest is worth to a party that starts it at this level.
/// The quest's own level counts, and its NPCs decide that (core rulebook
/// p. 329): what it's written for, or else its enemies' average. If it went by the party's, one big reward would lead to the next.
pub fn quest_reward(o: &Outline, quest: &Node, level: i64) -> i64 {
    let its_own = match (quest.level, quest.level_to) {
        (Some(a), Some(b)) => level.clamp(a.min(b), b.max(a)),
        (Some(a), None) => a,
        (None, Some(b)) => level.min(b),
        (None, None) => {
            let inside = o.subtree(&quest.id);
            let foes = inside.iter().filter_map(|id| o.node(id)).flat_map(|n| &n.fight.foes).filter(|f| f.count > 0 && f.level > 0);
            let (heads, levels) = foes.fold((0, 0), |(h, l), f| (h + f.count, l + f.count * f.level));
            if heads > 0 {
                (levels + heads / 2) / heads
            } else {
                level
            }
        }
    };
    quest_xp(its_own, quest.major)
}

/// Goes through the whole campaign. `real` is the linked party: what's
/// finished is in its XP, and everything after is counted from there.
pub fn pace(o: &Outline, real: Option<Real>) -> Pace {
    let kids = in_order(o);
    let groups = choices(o);
    let start = Point { xp: xp_for_level(o.campaign.start_level.max(1) as u32) as i64, level: o.campaign.start_level.max(1) };
    let run = |mode: Mode, picks: &Picks, real: Option<Real>| {
        let mut w = Walk { o, kids: &kids, mode, live: live(o, picks), real: real.is_some(), at: HashMap::new(), sources: Sources::default() };
        let end = w.all(real.map_or(start, |r| Point { xp: r.xp, level: r.level }));
        let level = w.level(&end);
        (w, At { level, xp: end.xp, level_after: level, xp_after: end.xp, low: level, high: level, counted: true })
    };

    let expected = expected_picks(&groups);
    // the choices worth the least and the most, one set at a time
    let extreme = |mode: Mode, most: bool| {
        let mut picks = expected.clone();
        let mut from: Vec<&String> = groups.keys().collect();
        from.sort();
        for g in from {
            let settled = groups[g].iter().any(|(_, n, _)| matches!(n.status, Status::Active | Status::Done | Status::Failed));
            if settled {
                continue;
            }
            let worth = |link: &str| {
                let mut p = picks.clone();
                p.insert(g.clone(), link.to_string());
                let end = run(mode, &p, real).1;
                (end.level, end.xp)
            };
            let ways = groups[g].iter().filter(|(_, n, _)| n.status != Status::Skipped).map(|(l, _, _)| *l);
            let best = if most { ways.max_by_key(|l| worth(l)) } else { ways.min_by_key(|l| worth(l)) };
            if let Some(l) = best.map(str::to_string) {
                picks.insert(g.clone(), l);
            }
        }
        picks
    };
    let (least, most) = (extreme(Mode::Required, false), extreme(Mode::Everything, true));

    // the way they're expected to go, then every way they aren't
    let (base, mut end) = run(Mode::Expected, &expected, real);
    let sources = run(Mode::Expected, &expected, None).0.sources;
    let mut at = base.at.clone();
    let mut known: HashMap<String, Picks> = base.live.iter().map(|id| (id.clone(), expected.clone())).collect();
    let mut todo = vec![expected.clone()];
    while let Some(picks) = todo.pop() {
        let there = live(o, &picks);
        for (g, list) in groups.iter().filter(|(g, _)| there.contains(*g)) {
            for (link, _, _) in list.iter().filter(|(l, _, _)| picks.get(g).map(String::as_str) != Some(l)) {
                let mut other = picks.clone();
                other.insert(g.clone(), link.to_string());
                let (w, _) = run(Mode::Expected, &other, real);
                let new: Vec<String> = w.live.iter().filter(|id| !known.contains_key(*id)).cloned().collect();
                if new.is_empty() {
                    continue;
                }
                for id in new {
                    if let Some(a) = w.at.get(&id) {
                        at.insert(id.clone(), At { counted: false, ..*a });
                    }
                    known.insert(id, other.clone());
                }
                todo.push(other);
            }
        }
    }

    // with as little and as much as possible before it
    let mut cache: Vec<(Picks, Walk, Walk)> = Vec::new();
    let (low, low_end) = run(Mode::Required, &least, real);
    let (high, high_end) = run(Mode::Everything, &most, real);
    for (id, a) in at.iter_mut() {
        if let Some(picks) = known.get(id) {
            if !cache.iter().any(|(p, _, _)| p == picks) {
                cache.push((picks.clone(), run(Mode::Required, picks, real).0, run(Mode::Everything, picks, real).0));
            }
            let (_, l, h) = cache.iter().find(|(p, _, _)| p == picks).expect("just added");
            for w in [l, h, &low, &high].into_iter().filter(|w| w.live.contains(id)) {
                if let Some(x) = w.at.get(id) {
                    a.low = a.low.min(x.level);
                    a.high = a.high.max(x.level);
                }
            }
        }
    }
    end.low = end.level.min(low_end.level);
    end.high = end.level.max(high_end.level);

    // what's finished shows how it was planned, not the party now
    if real.is_some() {
        let plan = pace(o, None);
        for (id, a) in at.iter_mut() {
            if o.lineage(id).iter().any(|n| n.status.over()) {
                if let Some(p) = plan.at.get(id) {
                    *a = *p;
                }
            }
        }
    }

    let mut order = Vec::new();
    let mut stack: Vec<&Node> = kids.get(&None).cloned().unwrap_or_default().into_iter().rev().collect();
    while let Some(n) = stack.pop() {
        order.push(n.id.clone());
        stack.extend(kids.get(&Some(n.id.clone())).cloned().unwrap_or_default().into_iter().rev());
    }
    let gaps = gaps(o, &order, &at, &end);
    Pace { at, end, sources, gaps, order }
}

fn gaps(o: &Outline, order: &[String], at: &HashMap<String, At>, end: &At) -> Vec<Gap> {
    let mut out = Vec::new();
    let (mut filled, mut raised) = (0, 0);
    let milestones = o.campaign.milestones;
    // `top` is what they were meant to be at most, `most` what's still fine
    let mut look = |node: Option<String>, a: &At, want: i64, top: i64, most: i64, counted: bool| {
        let short = xp_for_level(want.max(1) as u32) as i64 - a.xp;
        let missing = if milestones { want - a.level - raised } else { short - filled };
        if a.level < want && missing > 0 {
            out.push(Gap { node, want, have: a.level, short: if milestones { 0 } else { missing }, over: false });
            if counted {
                filled += if milestones { 0 } else { missing };
                raised += if milestones { missing } else { 0 };
            }
        } else if a.level > most {
            out.push(Gap { node, want: top, have: a.level, short: 0, over: true });
        }
    };
    for id in order {
        let (Some(n), Some(a)) = (o.node(id), at.get(id)) else { continue };
        if o.lineage(id).iter().any(|n| n.status.over()) || (n.level.is_none() && n.level_to.is_none()) {
            continue;
        }
        let want = n.level.unwrap_or(1);
        let top = n.level_to.unwrap_or(want).max(want);
        // "level 6" on its own is where it starts
        let most = if n.level_to.is_some() { top } else { want + 2 };
        look(Some(id.clone()), a, want, top, most, a.counted);
    }
    if let Some(want) = o.campaign.end_level {
        look(None, end, want, want, want + 1, true);
    }
    out
}

fn plural(n: i64, one: &str, many: &str) -> String {
    if n == 1 {
        format!("one {one}")
    } else {
        format!("{n} {many}")
    }
}

/// Minor side quests to make up `short` XP: (how many, average fights in
/// each).
pub fn side_quests_for(short: i64, level: i64, pcs: i64) -> (i64, i64) {
    let (fight, quest) = (xp_budget(level, pcs), quest_xp(level, false));
    let up = |a: i64, b: i64| (a.max(0) + b - 1) / b;
    let fights = up(short - quest, fight);
    if fights <= 4 {
        (1, fights)
    } else {
        (up(short, quest + 3 * fight), 3)
    }
}

/// "about 3 average fights, or one minor side quest with 2 average fights"
pub fn fill_text(short: i64, level: i64, pcs: i64) -> String {
    if short <= 0 {
        return String::new();
    }
    let fight = xp_budget(level, pcs);
    let fights = plural((short + fight - 1) / fight, "average fight", "average fights");
    let (quests, each) = side_quests_for(short, level, pcs);
    let quest = plural(quests, "minor side quest", "minor side quests");
    let inside = match (quests, each) {
        (_, 0) => String::new(),
        (1, n) => format!(" with {} in it", plural(n, "average fight", "average fights")),
        (_, n) => format!(" with {} in each", plural(n, "average fight", "average fights")),
    };
    format!("about {fights}, or {quest}{inside}")
}

/// Everything there is to say about a fight at this level.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FightAdvice {
    pub xp: i64,
    /// See `encounter_tables::difficulty`.
    pub word: &'static str,
    /// What would make it average, and what XP alone doesn't show.
    pub notes: Vec<String>,
}

/// The level of the Normal NPC worth closest to this much.
pub fn normal_level_worth(each: i64) -> i64 {
    (1..=40).min_by_key(|l| (xp(*l, NpcType::Normal) - each).abs()).unwrap_or(1)
}

pub fn fight_advice(f: &Fight, level: i64, pcs: i64) -> FightAdvice {
    let party = pcs.max(1) + f.allies.max(0);
    let total = f.foes_xp();
    let word = difficulty(total, level, party);
    let mut notes = Vec::new();
    let average = |xp: i64| difficulty(xp, level, party) == "average";
    let (from, to) = (xp_budget(level - 1, party) + 1, xp_budget(level + 1, party));
    let range = format!("an average fight here is {from} to {to} XP");
    if f.foes.is_empty() {
        let each = xp_budget(level, party) / party;
        notes.push(format!("{range}: {party} normal NPCs of about level {}, say", normal_level_worth(each)));
    } else if !average(total) && !f.meant {
        let low = total < from;
        let mut best: Option<(i64, &str)> = None;
        for foe in f.foes.iter().filter(|x| x.xp > 0) {
            let most = if low { 30 } else { foe.count - 1 };
            let by = (1..=most).find(|n| average(if low { total + n * foe.xp } else { total - n * foe.xp }));
            if let Some(n) = by.filter(|n| best.is_none_or(|(b, _)| *n < b)) {
                best = Some((n, &foe.name));
            }
        }
        notes.push(match best {
            Some((n, name)) => format!("{n} {} {name} would make it average", if low { "more" } else { "fewer" }),
            None if low => {
                let missing = xp_budget(level, party) - total;
                format!("{range}: there's room for a normal NPC of about level {}, or several lower ones", normal_level_worth(missing))
            }
            None => format!("{range}: try lower levels, or minions"),
        });
    }
    for foe in f.foes.iter().filter(|x| x.count > 0 && x.level > level + 5) {
        notes.push(format!(
            "{} is level {}: the characters may not get through its armor or outlast it, whatever the XP says",
            foe.name, foe.level
        ));
    }
    if f.heads() > 0 && f.heads() * 2 <= party && word != "simple" {
        notes.push("so few enemies are easier than their XP: the characters act more often than they do".into());
    }
    FightAdvice { xp: total, word, notes }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::model::{Foe, Link};

    /// A tree from (id, parent, kind).
    fn outline(start: i64, pcs: i64, list: &[(&str, &str, Kind)]) -> Outline {
        let mut o = Outline::default();
        (o.campaign.start_level, o.campaign.characters) = (start, pcs);
        for (i, (id, parent, kind)) in list.iter().enumerate() {
            let mut n = Node::new(id.to_string(), *kind, id);
            n.sort = i as i64;
            n.parent = (!parent.is_empty()).then(|| parent.to_string());
            o.nodes.push(n);
        }
        o
    }

    fn worth(o: &mut Outline, id: &str, xp: i64) {
        o.node_mut(id).unwrap().fight.foes = vec![Foe { name: "Foe".into(), level: 0, xp, count: 1, ..Default::default() }];
    }

    fn link(o: &mut Outline, from: &str, to: &str, kind: LinkKind) {
        o.links.push(Link { id: format!("{from}>{to}"), from: from.into(), to: to.into(), kind, ..Default::default() });
    }

    #[test]
    fn a_level_is_gained_partway_through_a_quest() {
        let mut o = outline(1, 4, &[("c", "", Kind::Chapter), ("q", "c", Kind::Quest), ("a", "q", Kind::Scene), ("b", "q", Kind::Scene)]);
        worth(&mut o, "a", 90);
        worth(&mut o, "b", 15);
        let p = pace(&o, None);
        assert_eq!((p.at["a"].level, p.at["b"].level, p.at["b"].xp), (1, 1, 90));
        // 90 + 15 = 105, and a minor quest at level 1 is 20
        assert_eq!((p.at["b"].level_after, p.end.xp, p.end.level), (2, 125, 2));
        assert_eq!(p.sources, Sources { fights: 105, quests: 20, challenges: 0, allowance: 0 });
    }

    #[test]
    fn a_reward_goes_by_the_quests_level_not_theirs() {
        let mut o = outline(10, 4, &[("c", "", Kind::Chapter), ("q", "c", Kind::Quest), ("s", "q", Kind::Scene)]);
        let reward = |o: &Outline| quest_reward(o, o.node("q").unwrap(), 10);
        assert_eq!(reward(&o), 1100);
        // three at level 2 and one at level 6
        let foe = |level, count| Foe { level, count, ..Default::default() };
        o.node_mut("s").unwrap().fight.foes = vec![foe(2, 3), foe(6, 1)];
        assert_eq!(reward(&o), 120);
        o.node_mut("q").unwrap().level = Some(5);
        assert_eq!(reward(&o), 300);
        o.node_mut("q").unwrap().level_to = Some(7);
        assert_eq!(reward(&o), 560);
    }

    #[test]
    fn they_can_start_above_level_one() {
        let mut o = outline(5, 4, &[("c", "", Kind::Chapter), ("q", "c", Kind::Quest), ("a", "q", Kind::Scene)]);
        o.node_mut("a").unwrap().fight.challenges = vec![3, 2];
        let p = pace(&o, None);
        assert_eq!((p.at["a"].level, p.at["a"].xp), (5, 1000));
        // a difficulty 3 challenge at level 5 is 19, a minor quest 300
        assert_eq!(p.end.xp, 1319);
    }

    #[test]
    fn side_quests_make_the_range() {
        let mut o = outline(1, 4, &[("c", "", Kind::Chapter), ("main", "c", Kind::Quest), ("side", "c", Kind::Quest), ("s", "side", Kind::Scene), ("last", "c", Kind::Quest)]);
        worth(&mut o, "s", 300);
        o.node_mut("side").unwrap().optional = true;
        let p = pace(&o, None);
        // 20 for the main quest, 300 and 20 for the side quest
        assert_eq!((p.at["last"].xp, p.at["last"].level), (340, 3));
        assert_eq!((p.at["last"].low, p.at["last"].high), (1, 3));
        o.node_mut("side").unwrap().expected = false;
        let p = pace(&o, None);
        assert_eq!((p.at["last"].level, p.at["last"].low, p.at["last"].high), (1, 1, 3));
        // it still says what they'd be inside it
        assert_eq!((p.at["s"].xp, p.at["s"].counted), (20, false));
        assert_eq!(p.sources.fights, 0);
        assert_eq!(p.at["last"].text(), "1 (1 to 3)");
    }

    #[test]
    fn only_one_of_two_ways_counts() {
        let list = [("c", "", Kind::Chapter), ("start", "c", Kind::Quest), ("north", "c", Kind::Quest), ("n", "north", Kind::Scene), ("south", "c", Kind::Quest), ("s", "south", Kind::Scene), ("deep", "c", Kind::Quest), ("end", "c", Kind::Quest)];
        let mut o = outline(1, 4, &list);
        worth(&mut o, "n", 100);
        worth(&mut o, "s", 1000);
        link(&mut o, "start", "north", LinkKind::Choice);
        link(&mut o, "start", "south", LinkKind::Choice);
        // only on the way south
        link(&mut o, "south", "deep", LinkKind::Unlocks);
        link(&mut o, "north", "end", LinkKind::Unlocks);
        link(&mut o, "deep", "end", LinkKind::Unlocks);
        let p = pace(&o, None);
        // start 20, north 100 + 20 at level 1
        assert_eq!((p.at["end"].xp, p.at["end"].low, p.at["end"].high), (140, 2, 5));
        // the way south starts where the ways part, without the north
        assert_eq!((p.at["south"].xp, p.at["south"].counted), (20, false));
        assert_eq!((p.at["deep"].xp, p.at["deep"].counted), (1040, false));
        assert_eq!(p.sources.fights, 100);
        o.links[1].likely = true;
        let p = pace(&o, None);
        assert_eq!(p.sources.fights, 1000);
        assert_eq!((p.at["north"].xp, p.at["north"].counted), (20, false));
    }

    #[test]
    fn what_unlocks_something_comes_first() {
        let mut o = outline(1, 4, &[("c", "", Kind::Chapter), ("second", "c", Kind::Quest), ("first", "c", Kind::Quest)]);
        link(&mut o, "first", "second", LinkKind::Unlocks);
        let p = pace(&o, None);
        assert_eq!(p.order, ["c", "first", "second"]);
        assert_eq!(p.at["second"].xp, 20);
        // a circle doesn't hang
        link(&mut o, "second", "first", LinkKind::Unlocks);
        pace(&o, None);
    }

    #[test]
    fn milestones_instead_of_xp() {
        let mut o = outline(3, 4, &[("c", "", Kind::Chapter), ("q", "c", Kind::Quest), ("a", "q", Kind::Scene), ("r", "c", Kind::Quest)]);
        o.campaign.milestones = true;
        worth(&mut o, "a", 100_000);
        o.node_mut("q").unwrap().milestone = true;
        o.node_mut("r").unwrap().level = Some(6);
        let p = pace(&o, None);
        assert_eq!((p.at["a"].level, p.at["r"].level, p.end.level), (3, 4, 4));
        assert_eq!(p.gaps, [Gap { node: Some("r".into()), want: 6, have: 4, short: 0, over: false }]);
    }

    #[test]
    fn the_real_party_takes_over_from_where_they_are() {
        let mut o = outline(1, 4, &[("c", "", Kind::Chapter), ("q", "c", Kind::Quest), ("a", "q", Kind::Scene), ("b", "q", Kind::Scene), ("r", "c", Kind::Quest)]);
        worth(&mut o, "a", 50);
        worth(&mut o, "b", 60);
        o.node_mut("a").unwrap().status = Status::Done;
        o.node_mut("q").unwrap().status = Status::Active;
        let p = pace(&o, Some(Real { xp: 700, level: 4 }));
        // the scene that's done is in the 700 already
        assert_eq!((p.at["a"].xp, p.at["b"].xp, p.at["b"].level), (0, 700, 4));
        // b 60, then a minor quest at level 4 (the level they started it at)
        assert_eq!(p.at["r"].xp, 700 + 60 + 200);
    }

    #[test]
    fn filling_a_gap_as_suggested_closes_it() {
        for (start, want, pcs) in [(1, 3, 4), (3, 6, 5), (7, 12, 3), (12, 15, 6)] {
            let mut o = outline(start, pcs, &[("c", "", Kind::Chapter), ("early", "c", Kind::Quest), ("big", "c", Kind::Quest)]);
            o.node_mut("big").unwrap().level = Some(want);
            let p = pace(&o, None);
            let gap = p.gaps[0].clone();
            // the first quest alone can be worth a level
            assert_eq!((gap.node.as_deref(), gap.want, gap.have), (Some("big"), want, p.at["big"].level));
            let (quests, fights) = side_quests_for(gap.short, gap.have, pcs);
            for k in 0..quests {
                let mut n = Node::new(format!("side{k}"), Kind::Quest, "side");
                (n.parent, n.optional, n.sort) = (Some("c".into()), true, 1);
                o.nodes.push(n);
                for f in 0..fights {
                    let mut s = Node::new(format!("side{k}-{f}"), Kind::Scene, "fight");
                    s.parent = Some(format!("side{k}"));
                    o.nodes.push(s);
                    worth(&mut o, &format!("side{k}-{f}"), xp_budget(gap.have, pcs));
                }
            }
            assert!(pace(&o, None).gaps.iter().all(|g| g.over), "{start} to {want}: {}", fill_text(gap.short, gap.have, pcs));
        }
    }

    #[test]
    fn a_second_gap_only_asks_for_the_rest() {
        let mut o = outline(1, 4, &[("c", "", Kind::Chapter), ("a", "c", Kind::Quest), ("b", "c", Kind::Quest)]);
        o.node_mut("a").unwrap().level = Some(3);
        o.node_mut("b").unwrap().level = Some(4);
        let p = pace(&o, None);
        // 300 for level 3; a is then worth 120, and b needs 600
        assert_eq!(p.gaps.iter().map(|g| g.short).collect::<Vec<_>>(), [300, 180]);
        o.campaign.start_level = 9;
        assert!(pace(&o, None).gaps.iter().all(|g| g.over));
    }

    #[test]
    fn random_fights_are_spread_over_a_chapter() {
        let mut o = outline(1, 4, &[("c", "", Kind::Chapter), ("a", "c", Kind::Quest), ("b", "c", Kind::Quest)]);
        o.node_mut("c").unwrap().allowance = 101;
        let p = pace(&o, None);
        assert_eq!((p.at["a"].xp, p.at["b"].xp), (50, 121));
        // the second quest is at level 2: 60
        assert_eq!((p.at["b"].level, p.end.xp), (2, 181));
    }

    #[test]
    fn the_books_example_is_average() {
        // Winter of Atom p. 45: five level 7 characters, 392 of 400 XP
        let foe = |name: &str, level, t, count| Foe::made_up(name, level, t, count);
        let mut f = Fight {
            foes: vec![
                foe("veteran", 8, NpcType::Notable, 1),
                foe("psycho", 7, NpcType::Normal, 1),
                foe("scavver", 7, NpcType::Normal, 1),
                foe("raider", 3, NpcType::Normal, 7),
            ],
            ..Default::default()
        };
        let a = fight_advice(&f, 7, 5);
        assert_eq!((a.xp, a.word, a.notes.len()), (392, "average", 0));
        // too easy later on, and the way back
        let a = fight_advice(&f, 9, 5);
        assert_eq!(a.word, "simple");
        assert_eq!(a.notes, ["1 more veteran would make it average"]);
        f.foes[0].count = 2;
        assert_eq!(fight_advice(&f, 9, 5).word, "average");
    }

    #[test]
    fn a_fight_far_above_them_says_so() {
        let f = Fight { foes: vec![Foe::made_up("deathclaw", 9, NpcType::Mighty, 1)], ..Default::default() };
        let a = fight_advice(&f, 2, 4);
        assert_eq!((a.xp, a.word), (134, "average"));
        assert!(a.notes.iter().any(|n| n.contains("level 9")), "{:?}", a.notes);
        assert!(a.notes.iter().any(|n| n.contains("so few")), "{:?}", a.notes);
        // friends help
        let f = Fight { allies: 4, ..f };
        assert_eq!(fight_advice(&f, 2, 4).word, "simple");
        assert!(fight_advice(&Fight::default(), 7, 5).notes[0].contains("351 to 450 XP"));
    }

    #[test]
    fn filling_in_words() {
        assert_eq!(fill_text(80, 1, 4), "about one average fight, or one minor side quest with one average fight in it");
        assert_eq!(fill_text(300, 5, 4), "about 2 average fights, or one minor side quest");
        assert!(fill_text(5000, 5, 4).contains("minor side quests with 3 average fights in each"));
    }
}
