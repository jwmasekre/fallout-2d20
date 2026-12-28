//! What a campaign is made of.

use std::collections::BTreeMap;

use crate::npc_rules::{xp, NpcType};

macro_rules! names {
    ($name:ident { $($variant:ident = $text:literal, $label:literal;)+ }) => {
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// As it's stored.
            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }

            pub fn from_text(text: &str) -> Option<$name> {
                match text { $($text => Some($name::$variant),)+ _ => None }
            }

            pub fn label(self) -> &'static str {
                match self { $($name::$variant => $label),+ }
            }
        }

        #[cfg(feature = "serde")]
        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.as_str())
            }
        }

        #[cfg(feature = "serde")]
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<$name, D::Error> {
                let text = <String as serde::Deserialize>::deserialize(d)?;
                $name::from_text(&text).ok_or_else(|| <D::Error as serde::de::Error>::custom(format!("\"{text}\" isn't one this version knows")))
            }
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub enum Kind {
    #[default]
    Chapter,
    Quest,
    Act,
    Scene,
}
names!(Kind {
    Chapter = "chapter", "chapter";
    Quest = "quest", "quest";
    Act = "act", "act";
    Scene = "scene", "scene";
});

impl Kind {
    /// What can go directly inside.
    pub fn holds(self) -> &'static [Kind] {
        match self {
            Kind::Chapter => &[Kind::Quest],
            Kind::Quest => &[Kind::Act, Kind::Scene],
            Kind::Act => &[Kind::Scene],
            Kind::Scene => &[],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Status {
    #[default]
    Planned,
    Active,
    Done,
    Failed,
    Skipped,
}
names!(Status {
    Planned = "planned", "planned";
    Active = "active", "under way";
    Done = "done", "done";
    Failed = "failed", "failed";
    Skipped = "skipped", "skipped";
});

impl Status {
    /// Behind the party, one way or another.
    pub fn over(self) -> bool {
        matches!(self, Status::Done | Status::Failed | Status::Skipped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LinkKind {
    /// The first has to be finished before the second is available.
    #[default]
    Unlocks,
    /// One of several ways on: only one of them happens.
    Choice,
    /// Points the way, without being needed.
    Leads,
}
names!(LinkKind {
    Unlocks = "unlocks", "unlocks";
    Choice = "choice", "or else (only one happens)";
    Leads = "leads", "points to";
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EntryKind {
    #[default]
    Person,
    Place,
    Faction,
    Clue,
    Deadline,
}
names!(EntryKind {
    Person = "person", "person";
    Place = "place", "place";
    Faction = "faction", "faction";
    Clue = "clue", "clue";
    Deadline = "deadline", "deadline";
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LogKind {
    #[default]
    Note,
    Decision,
    Status,
}
names!(LogKind {
    Note = "note", "note";
    Decision = "decision", "decision";
    Status = "status", "progress";
});

/// Some of one NPC in a fight.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Foe {
    /// "creature" or "character", and its id in the codex; both empty for
    /// one the GM only named.
    pub kind: String,
    pub id: String,
    pub name: String,
    pub level: i64,
    /// XP for one of them.
    pub xp: i64,
    pub count: i64,
}

impl Foe {
    /// One that isn't in the codex (yet).
    pub fn made_up(name: &str, level: i64, t: NpcType, count: i64) -> Foe {
        Foe { name: name.into(), level, xp: xp(level, t), count, ..Default::default() }
    }

    pub fn in_codex(&self) -> bool {
        !self.id.is_empty()
    }
}

/// What a scene is worth.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Fight {
    pub foes: Vec<Foe>,
    /// Allies who count as characters when it comes to difficulty.
    pub allies: i64,
    /// Challenges without a fight, by the difficulty of the test (3 to 5).
    pub challenges: Vec<i64>,
    /// The GM means it to be this easy or hard.
    pub meant: bool,
}

impl Fight {
    pub fn foes_xp(&self) -> i64 {
        self.foes.iter().map(|f| f.xp.max(0) * f.count.max(0)).sum()
    }

    pub fn heads(&self) -> i64 {
        self.foes.iter().map(|f| f.count.max(0)).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.foes.is_empty() && self.challenges.is_empty()
    }
}

/// A chapter, quest, act or scene.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Node {
    pub id: String,
    pub parent: Option<String>,
    pub kind: Kind,
    pub sort: i64,
    pub title: String,
    /// What this part is for, from its template.
    pub guide: String,
    /// A side quest, or a scene that can be missed.
    pub optional: bool,
    /// Optional, but the GM expects them to do it.
    pub expected: bool,
    /// A major quest: three to five sessions, and double the XP.
    pub major: bool,
    /// The levels it's written for.
    pub level: Option<i64>,
    pub level_to: Option<i64>,
    /// With milestones: they gain a level when it's finished.
    pub milestone: bool,
    /// A chapter's XP from random encounters and the like.
    pub allowance: i64,
    pub status: Status,
    /// Answers by `Slot::key`.
    pub slots: BTreeMap<String, String>,
    pub fight: Fight,
    /// `Entry::id`s that appear in it.
    pub entries: Vec<String>,
    /// Where the GM put it on the map; `None` is worked out.
    pub place: Option<(f32, f32)>,
}

impl Node {
    pub fn new(id: String, kind: Kind, title: &str) -> Node {
        Node { id, kind, title: title.into(), expected: true, ..Default::default() }
    }

    pub fn slot(&self, key: &str) -> &str {
        self.slots.get(key).map(|s| s.trim()).unwrap_or("")
    }

    /// "level 6", "levels 6 to 10"
    pub fn levels_text(&self) -> Option<String> {
        match (self.level, self.level_to) {
            (Some(a), Some(b)) if b > a => Some(format!("levels {a} to {b}")),
            (Some(a), _) => Some(format!("level {a}")),
            (None, Some(b)) => Some(format!("up to level {b}")),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Link {
    pub id: String,
    pub from: String,
    pub to: String,
    pub kind: LinkKind,
    pub label: String,
    /// Of several choices, the one the GM expects.
    pub likely: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Entry {
    pub id: String,
    pub kind: EntryKind,
    pub name: String,
    pub notes: String,
    /// In the database: ("creature", id), ("character", id), ("location", id)
    /// or ("faction", id).
    pub source: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct LogLine {
    pub id: String,
    pub session: i64,
    pub date: String,
    pub node: Option<String>,
    pub kind: LogKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Campaign {
    pub id: String,
    pub party_id: Option<String>,
    pub name: String,
    /// `templates::Shape::key` it was made from.
    pub template: String,
    pub start_level: i64,
    pub characters: i64,
    /// Where the GM wants them to end up.
    pub end_level: Option<i64>,
    /// Levels come from milestones instead of XP.
    pub milestones: bool,
    pub session: i64,
    pub slots: BTreeMap<String, String>,
}

impl Default for Campaign {
    fn default() -> Campaign {
        Campaign {
            id: String::new(),
            party_id: None,
            name: String::new(),
            template: String::new(),
            start_level: 1,
            characters: 4,
            end_level: None,
            milestones: false,
            session: 1,
            slots: BTreeMap::new(),
        }
    }
}

/// A campaign with everything in it.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Outline {
    pub campaign: Campaign,
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub entries: Vec<Entry>,
    pub log: Vec<LogLine>,
}

impl Outline {
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Everything in the order it's always kept in, so that two of the same
    /// are equal.
    pub fn tidy(&mut self) {
        self.nodes.sort_by(|a, b| (a.sort, &a.id).cmp(&(b.sort, &b.id)));
        self.links.sort_by(|a, b| a.id.cmp(&b.id));
        self.entries.sort_by(|a, b| a.id.cmp(&b.id));
        self.log.sort_by(|a, b| (a.session, &a.id).cmp(&(b.session, &b.id)));
    }

    /// What's directly inside, in the GM's order.
    pub fn children(&self, parent: Option<&str>) -> Vec<&Node> {
        let mut out: Vec<&Node> = self.nodes.iter().filter(|n| n.parent.as_deref() == parent).collect();
        out.sort_by_key(|n| n.sort);
        out
    }

    /// The node and everything it's inside, innermost first.
    pub fn lineage(&self, id: &str) -> Vec<&Node> {
        let mut out: Vec<&Node> = Vec::new();
        let mut at = self.node(id);
        while let Some(n) = at {
            if out.iter().any(|o| o.id == n.id) {
                break;
            }
            out.push(n);
            at = n.parent.as_deref().and_then(|p| self.node(p));
        }
        out
    }

    /// The node and everything inside it, outermost first.
    pub fn subtree(&self, id: &str) -> Vec<String> {
        let mut out = vec![id.to_string()];
        let mut k = 0;
        while k < out.len() {
            let inside: Vec<String> = self.children(Some(&out[k])).iter().map(|n| n.id.clone()).collect();
            for i in inside {
                if !out.contains(&i) {
                    out.push(i);
                }
            }
            k += 1;
        }
        out
    }

    /// The sort for a new last child.
    pub fn next_sort(&self, parent: Option<&str>) -> i64 {
        self.children(parent).last().map_or(0, |n| n.sort + 1)
    }

    /// Whether everything that has to come first is finished.
    pub fn unlocked(&self, id: &str) -> bool {
        let Some(node) = self.node(id) else { return false };
        let done = |i: &str| self.node(i).is_some_and(|n| matches!(n.status, Status::Done | Status::Failed));
        let own = self.links.iter().filter(|l| l.to == node.id && l.kind != LinkKind::Leads).collect::<Vec<_>>();
        let needed = own.iter().filter(|l| l.kind == LinkKind::Unlocks).all(|l| done(&l.from));
        // any one of the ways here will do
        let choices: Vec<_> = own.iter().filter(|l| l.kind == LinkKind::Choice).collect();
        let chosen = choices.is_empty() || choices.iter().any(|l| done(&l.from));
        needed && chosen && node.parent.as_deref().is_none_or(|p| self.unlocked(p))
    }

    /// Deletes a node with everything in it, and the links to them.
    pub fn remove(&mut self, id: &str) -> Vec<String> {
        let gone = self.subtree(id);
        self.nodes.retain(|n| !gone.contains(&n.id));
        self.links.retain(|l| !gone.contains(&l.from) && !gone.contains(&l.to));
        // what happened, happened
        for l in &mut self.log {
            l.node.take_if(|n| gone.contains(n));
        }
        gone
    }
}
