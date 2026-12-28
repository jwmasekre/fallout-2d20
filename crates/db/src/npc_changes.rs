//! The GM's own NPCs changed in a browser (8.20.0), as `item_changes` does for
//! items: the desktop app has the codex, the server writes what was changed
//! there at once, and keeps each step until the desktop app has done the same.

use serde::{Deserialize, Serialize};

use crate::own_items::own_id;
use crate::pieces::{merged, Kinds};
use crate::{CodexNpc, Db, DbError, NpcDraft, NpcKind, CUSTOM_BOOK};

/// One step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NpcChange {
    #[serde(default)]
    pub id: i64,
    pub kind: NpcKind,
    pub npc: String,
    /// None: it's a new one.
    pub was: Option<NpcDraft>,
    /// None: it was deleted.
    pub now: Option<NpcDraft>,
}

const KINDS: Kinds = Kinds { whole: &[], sums: &[], lists: &[] };

/// `here`, with what became of `was` in `there`. Changed on both sides,
/// `here`'s counts.
pub fn npc_over(here: &NpcDraft, was: &NpcDraft, there: &NpcDraft) -> NpcDraft {
    let json = |d: &NpcDraft| serde_json::to_value(d).ok();
    let both = merged(&KINDS, "", json(here).as_ref(), json(was).as_ref(), json(there).as_ref()).and_then(|v| serde_json::from_value::<NpcDraft>(v).ok());
    both.map_or_else(|| here.clone(), |d| NpcDraft { id: here.id.clone(), ..d })
}

/// The same, whatever ids they have.
fn same(a: &NpcDraft, b: &NpcDraft) -> bool {
    NpcDraft { id: None, ..a.clone() } == NpcDraft { id: None, ..b.clone() }
}

enum Becomes {
    Same,
    This(Box<NpcDraft>),
    Gone,
    /// Why it stays.
    Stays(String),
}

impl NpcChange {
    /// What to do with what's here.
    fn on(&self, here: Option<&NpcDraft>) -> Becomes {
        match (&self.now, here, &self.was) {
            (Some(now), Some(here), Some(was)) => {
                let both = npc_over(here, was, now).tidy();
                if same(&both, here) { Becomes::Same } else { Becomes::This(Box::new(both)) }
            }
            // (new there, and here already)
            (Some(_), Some(_), None) | (None, None, _) => Becomes::Same,
            (Some(now), None, _) => Becomes::This(Box::new(now.clone())),
            (None, Some(here), Some(was)) if !same(here, was) => Becomes::Stays(format!("{} was deleted on the web, but changed here: it stays", here.name)),
            (None, Some(_), _) => Becomes::Gone,
        }
    }

    /// Does it to a codex that isn't in a database. `book`: what the Custom
    /// book is called.
    pub fn apply(&self, codex: &mut Vec<CodexNpc>, book: &str) {
        let at = codex.iter().position(|n| n.kind == self.kind && n.id == self.npc);
        if at.is_some_and(|i| codex[i].book_id != CUSTOM_BOOK) {
            return;
        }
        match (self.on(at.map(|i| &codex[i].draft)), at) {
            (Becomes::This(d), Some(i)) => codex[i].draft = *d,
            (Becomes::This(d), None) => codex.push(CodexNpc { kind: self.kind, id: self.npc.clone(), book: book.into(), book_id: CUSTOM_BOOK, draft: *d }),
            (Becomes::Gone, Some(i)) => drop(codex.remove(i)),
            _ => {}
        }
        codex.sort_by_cached_key(CodexNpc::order);
    }
}

impl NpcDraft {
    /// With an id, so that saving it twice makes one NPC.
    pub fn with_id(mut self) -> NpcDraft {
        let new = || match self.kind {
            NpcKind::Creature => own_id().to_string(),
            NpcKind::Character => crate::new_id(),
        };
        self.id = Some(self.id.clone().unwrap_or_else(new));
        self
    }

    /// As it comes back from the database: only what's kept of its kind,
    /// without spaces around it.
    pub fn tidy(&self) -> NpcDraft {
        let text = |t: &Option<String>| t.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(String::from);
        let no = NpcDraft::new(self.kind);
        let mut d = NpcDraft {
            name: self.name.trim().into(),
            description: text(&self.description),
            family: text(&self.family),
            family_text: text(&self.family_text),
            defense_note: text(&self.defense_note),
            dr_note: text(&self.dr_note),
            salvage: text(&self.salvage),
            caps: text(&self.caps),
            hit_table: text(&self.hit_table),
            ..self.clone()
        };
        match self.kind {
            NpcKind::Creature => {
                (d.rank_override, d.butcher, d.junk) = (text(&self.rank_override), text(&self.butcher), text(&self.junk));
                (d.special, d.special_note, d.skills, d.tags) = (no.special, no.special_note, no.skills, no.tags);
                (d.carry_weight, d.melee_bonus, d.luck_points) = (no.carry_weight, no.melee_bonus, no.luck_points);
                (d.phys_loc, d.enrg_loc, d.rads_loc) = (no.phys_loc, no.enrg_loc, no.rads_loc);
                (d.health_note, d.loot_note) = (no.health_note, no.loot_note);
            }
            NpcKind::Character => {
                (d.special_note, d.health_note, d.loot_note) = (text(&self.special_note), text(&self.health_note), text(&self.loot_note));
                (d.body, d.mind, d.melee, d.guns, d.other) = (no.body, no.mind, no.melee, no.guns, no.other);
                (d.rank_override, d.butcher, d.junk, d.inventory_notes) = (no.rank_override, no.butcher, no.junk, no.inventory_notes);
            }
        }
        d
    }

    /// Why the codex can't have it.
    pub fn problem(&self) -> Option<&'static str> {
        let types = if self.kind == NpcKind::Creature { 1..=3 } else { 1..=4 };
        if self.name.trim().is_empty() {
            return Some("give the npc a name first");
        }
        (!types.contains(&self.npc_type)).then_some("there's no npc of that type")
    }
}

impl Db {
    async fn custom_npc(&self, kind: NpcKind, id: &str) -> Result<Option<NpcDraft>, DbError> {
        if !self.npc_is_custom(kind, id).await? {
            return Ok(None);
        }
        self.npc_draft(kind, id).await.map(Some)
    }

    /// Saves an NPC that was `was` when it was opened: what changed on it since
    /// then somewhere else stays.
    pub async fn save_npc_over(&self, d: &NpcDraft, was: &NpcDraft) -> Result<String, DbError> {
        if let Some(id) = d.id.as_ref().filter(|_| was.id == d.id) {
            if let Some(now) = self.custom_npc(d.kind, id).await? {
                return self.save_npc(&npc_over(d, was, &now)).await;
            }
        }
        self.save_npc(d).await
    }

    /// Does here what was done to an NPC somewhere else. Done twice, it's the
    /// same as once. Why it stayed as it was, if it did.
    pub async fn take_npc_change(&self, c: &NpcChange) -> Result<Option<String>, DbError> {
        let here = self.custom_npc(c.kind, &c.npc).await?;
        if here.is_none() && self.npc_exists(c.kind, &c.npc).await? {
            return Ok(None);
        }
        match c.on(here.as_ref()) {
            Becomes::Same => {}
            Becomes::Stays(why) => return Ok(Some(why)),
            Becomes::Gone => self.delete_custom_npc(c.kind, &c.npc).await?,
            Becomes::This(d) => {
                if let Some(why) = d.problem() {
                    return Ok(Some(format!("{}: {why}", d.name)));
                }
                self.save_npc(&NpcDraft { id: Some(c.npc.clone()), ..*d }).await?;
            }
        }
        Ok(None)
    }

    /// A browser's codex: the GM's own NPCs as they are on the server. True
    /// when something changed.
    pub async fn take_npcs(&self, npcs: &[CodexNpc]) -> Result<bool, DbError> {
        let mut changed = false;
        for n in npcs {
            let here = self.custom_npc(n.kind, &n.id).await?;
            if !here.as_ref().is_some_and(|h| same(h, &n.draft.tidy())) && (here.is_some() || !self.npc_exists(n.kind, &n.id).await?) {
                self.save_npc(&NpcDraft { id: Some(n.id.clone()), ..n.draft.clone() }).await?;
                changed = true;
            }
        }
        for d in self.custom_npc_drafts().await? {
            let Some(id) = &d.id else { continue };
            if !npcs.iter().any(|n| n.kind == d.kind && n.id == *id) {
                self.delete_custom_npc(d.kind, id).await?;
                changed = true;
            }
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_does_the_same_twice() {
        let was = NpcDraft { name: "Rat".into(), ..NpcDraft::new(NpcKind::Creature) }.with_id();
        let id = was.id.clone().unwrap();
        let step = |was: Option<&NpcDraft>, now: Option<&NpcDraft>| NpcChange { id: 1, kind: NpcKind::Creature, npc: id.clone(), was: was.cloned(), now: now.cloned() };
        let mut codex = Vec::new();
        for _ in 0..2 {
            step(None, Some(&was)).apply(&mut codex, "Custom");
            assert_eq!((codex.len(), codex[0].book_id, codex[0].draft.name.as_str()), (1, CUSTOM_BOOK, "Rat"));
        }
        // the health changed here, the name and body there
        codex[0].draft.health = Some(40);
        let now = NpcDraft { name: " Big Rat".into(), body: 9, health: Some(12), ..was.clone() };
        for _ in 0..2 {
            step(Some(&was), Some(&now)).apply(&mut codex, "Custom");
            let d = &codex[0].draft;
            assert_eq!((d.name.as_str(), d.body, d.health), ("Big Rat", 9, Some(40)));
        }
        // not the one that was deleted there
        step(Some(&now), None).apply(&mut codex, "Custom");
        assert_eq!(codex.len(), 1);
        step(Some(&codex[0].draft.clone()), None).apply(&mut codex, "Custom");
        assert!(codex.is_empty());
        // a book's stays
        codex.push(CodexNpc { kind: NpcKind::Creature, id: id.clone(), book: "Core".into(), book_id: 1, draft: was.clone() });
        step(Some(&was), None).apply(&mut codex, "Custom");
        step(Some(&was), Some(&now)).apply(&mut codex, "Custom");
        assert_eq!((codex.len(), codex[0].draft.name.as_str()), (1, "Rat"));
    }
}
