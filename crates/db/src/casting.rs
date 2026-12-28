//! Who turns up in a result of the random encounter tables, and how many, until
//! it's a fight: for the desktop app's page and the web (8.13.0).

use std::collections::HashMap;

use fallout_core::encounter_tables::{count_text, fit, party_level, xp_budget, EncounterRow, EncounterTable, Group, Hit, HowMany};
use fallout_core::Rng;
use serde::{Deserialize, Serialize};

use crate::{NpcKind, NpcSummary};

/// The table that starts with a combat die to see if anything happens.
pub const CHECKED: &str = "tk_type";

/// The codex, by kind and id.
pub type Codex = HashMap<(NpcKind, String), NpcSummary>;

/// Some NPCs in a result, open to change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cast {
    pub group: Group,
    /// Which of the group's NPCs.
    pub pick: usize,
    pub n: u32,
    pub how: HowMany,
    /// The number is the GM's now.
    pub touched: bool,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub hit: Hit,
    pub cast: Vec<Cast>,
}

pub fn kind_of(kind: &str) -> NpcKind {
    if kind == "creature" {
        NpcKind::Creature
    } else {
        NpcKind::Character
    }
}

/// `kind_of`, the other way.
pub fn kind_key(kind: NpcKind) -> &'static str {
    match kind {
        NpcKind::Creature => "creature",
        NpcKind::Character => "character",
    }
}

/// The party, as far as a fight's difficulty goes: (how many, level).
pub fn party_size(levels: &[i64]) -> (i64, i64) {
    ((levels.len() as i64).max(1), party_level(levels))
}

pub fn npc<'a>(codex: &'a Codex, group: &Group, pick: usize) -> Option<&'a NpcSummary> {
    let (kind, id) = group.npcs.get(pick)?;
    codex.get(&(kind_of(kind), id.clone()))
}

/// "3+3 CD Raider", "Deathclaw / Yao Guai / Radscorpion"
pub fn who_text(codex: &Codex, row: &EncounterRow) -> String {
    let group = |g: &Group| {
        let names: Vec<&str> = (0..g.npcs.len()).filter_map(|i| npc(codex, g, i)).map(|n| n.name.as_str()).collect();
        let count = count_text(&g.count);
        if count.is_empty() {
            names.join(" / ")
        } else {
            format!("{count} x {}", names.join(" / "))
        }
    };
    row.who.iter().map(group).collect::<Vec<_>>().join("; ")
}

/// The row a roll came to.
pub fn row<'a>(tables: &'a [EncounterTable], hit: &Hit) -> Option<(&'a EncounterTable, &'a EncounterRow)> {
    let t = tables.iter().find(|t| t.id == hit.table())?;
    Some((t, t.at(hit.value())?))
}

/// Settles who turns up.
pub fn found_of(tables: &[EncounterTable], codex: &Codex, hit: Hit, party: (i64, i64), rng: &mut Rng) -> Option<Found> {
    let row = row(tables, &hit)?.1.clone();
    let cast = row
        .who
        .into_iter()
        .map(|group| {
            let how = HowMany::read(&group.count, party.0 as u32, rng).unwrap_or(HowMany::Ours(1));
            let n = match how {
                HowMany::Book(n) | HowMany::Ours(n) => n,
                HowMany::Fit => 1,
            };
            Cast { pick: 0, n, how, touched: false, on: n > 0, group }
        })
        .collect();
    let mut found = Found { hit, cast };
    fill(codex, &mut found, party);
    Some(found)
}

/// Where the book leaves the number open: enough for an average fight.
pub fn fill(codex: &Codex, found: &mut Found, (pcs, level): (i64, i64)) {
    let xp = |c: &Cast| npc(codex, &c.group, c.pick).map(|n| n.xp).unwrap_or(0);
    let open = |c: &Cast| c.how == HowMany::Fit && !c.touched;
    let taken: i64 = found.cast.iter().filter(|c| !open(c) && c.on && !c.group.friendly).map(|c| xp(c) * i64::from(c.n)).sum();
    let xps: Vec<i64> = found.cast.iter().filter(|c| open(c)).map(xp).collect();
    let counts = fit(&xps, xp_budget(level, pcs) - taken, (pcs as u32 * 2).max(3));
    for (c, n) in found.cast.iter_mut().filter(|c| open(c)).zip(counts) {
        c.n = n;
    }
}

/// What a fight with all of them is worth.
pub fn worth(codex: &Codex, found: &[Found]) -> i64 {
    let fighting = found.iter().flat_map(|f| &f.cast).filter(|c| c.on && !c.group.friendly);
    fighting.filter_map(|c| Some(npc(codex, &c.group, c.pick)?.xp * i64::from(c.n))).sum()
}

/// What to call the fight, and its notes.
pub fn scene(tables: &[EncounterTable], found: &[Found]) -> (String, String) {
    let rows: Vec<&EncounterRow> = found.iter().filter_map(|f| Some(row(tables, &f.hit)?.1)).collect();
    let notes = rows.iter().map(|r| if r.text.is_empty() { r.title.clone() } else { format!("{}: {}", r.title, r.text) }).collect::<Vec<_>>();
    (rows.iter().map(|r| r.title.to_lowercase()).collect::<Vec<_>>().join(", "), notes.join("\n"))
}

/// Who goes into it: (kind, id, name, how many).
pub fn fighters(codex: &Codex, found: &[Found]) -> Vec<(NpcKind, String, String, i64)> {
    let going = found.iter().flat_map(|f| &f.cast).filter(|c| c.on && c.n > 0);
    going.filter_map(|c| npc(codex, &c.group, c.pick).map(|n| (n.kind, n.id.clone(), n.name.clone(), i64::from(c.n)))).collect()
}
