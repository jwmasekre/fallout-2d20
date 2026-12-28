//! The GM's own loot and encounter tables changed in a browser (8.21.0), as
//! `npc_changes` does for the codex. A table's id is the same everywhere.

use fallout_core::custom_tables::{CATEGORY, CUSTOM, MOST_D20S};
use fallout_core::encounter_tables::{EncounterTable, HowMany};
use fallout_core::loot::LootTable;
use fallout_core::{parse_quantity, Rng};
use serde::{Deserialize, Serialize};

use crate::{Db, DbError, GmTables};

/// More results than any dice give.
const MOST_ROWS: usize = 2000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OwnTable {
    Loot(LootTable),
    Encounters(EncounterTable),
}

/// One step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableChange {
    #[serde(default)]
    pub id: i64,
    /// None: it's a new one.
    pub was: Option<OwnTable>,
    /// None: it was deleted. (Never both.)
    pub now: Option<OwnTable>,
}

/// The dice and the results belong together; the name and the note don't.
macro_rules! over {
    ($here:expr, $was:expr, $there:expr) => {{
        let (here, was, there) = ($here, $was, $there);
        let mut out = here.clone();
        if here.name == was.name {
            out.name = there.name.clone();
        }
        if here.note == was.note {
            out.note = there.note.clone();
        }
        if (here.d20s, &here.rows) == (was.d20s, &was.rows) {
            (out.d20s, out.rows) = (there.d20s, there.rows.clone());
        }
        out
    }};
}

macro_rules! tidy {
    ($t:expr) => {{
        let t = &mut *$t;
        (t.category, t.sourcebook_id, t.page) = (CATEGORY.into(), CUSTOM, None);
        (t.name, t.note, t.d20s) = (t.name.trim().into(), t.note.trim().into(), t.d20s.max(1));
        t.rows.sort_by_key(|r| r.low);
    }};
}

impl OwnTable {
    pub fn id(&self) -> &str {
        match self {
            OwnTable::Loot(t) => &t.id,
            OwnTable::Encounters(t) => &t.id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            OwnTable::Loot(t) => &t.name,
            OwnTable::Encounters(t) => &t.name,
        }
    }

    /// One of the GM's own, not a book's.
    pub fn is_own(&self) -> bool {
        CUSTOM
            == match self {
                OwnTable::Loot(t) => t.sourcebook_id,
                OwnTable::Encounters(t) => t.sourcebook_id,
            }
    }

    pub fn same_kind(&self, other: &OwnTable) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    /// `self`, with what became of `was` in `there`. Changed on both sides,
    /// `self`'s counts.
    pub fn over(&self, was: &OwnTable, there: &OwnTable) -> OwnTable {
        match (self, was, there) {
            (OwnTable::Loot(a), OwnTable::Loot(b), OwnTable::Loot(c)) => OwnTable::Loot(over!(a, b, c)),
            (OwnTable::Encounters(a), OwnTable::Encounters(b), OwnTable::Encounters(c)) => OwnTable::Encounters(over!(a, b, c)),
            _ => self.clone(),
        }
    }

    /// As it comes back from the database.
    pub fn tidy(mut self) -> OwnTable {
        match &mut self {
            OwnTable::Loot(t) => {
                tidy!(t);
                for r in &mut t.rows {
                    (r.quantity, r.label, r.note) = (r.quantity.trim().into(), r.label.trim().into(), r.note.trim().into());
                }
            }
            OwnTable::Encounters(t) => {
                tidy!(t);
                t.deck = false;
                for r in &mut t.rows {
                    (r.title, r.text, r.times) = (r.title.trim().into(), r.text.trim().into(), r.times.max(1));
                }
            }
        }
        self
    }

    /// Why it can't be saved: what the editors ask for, too.
    pub fn problem(&self) -> Option<&'static str> {
        let (name, d20s, ranges) = match self {
            OwnTable::Loot(t) => (&t.name, t.d20s, t.rows.iter().map(|r| (r.low, r.high)).collect::<Vec<_>>()),
            OwnTable::Encounters(t) => (&t.name, t.d20s, t.rows.iter().map(|r| (r.low, r.high)).collect()),
        };
        if name.trim().is_empty() {
            return Some("give the table a name first");
        }
        if d20s > MOST_D20S || ranges.is_empty() || ranges.len() > MOST_ROWS || ranges.iter().any(|(low, high)| low > high) {
            return Some("those aren't results for a table");
        }
        let fine = match self {
            OwnTable::Loot(t) => t.rows.iter().all(|r| r.quantity.trim().is_empty() || parse_quantity(&r.quantity).is_some()),
            OwnTable::Encounters(t) => {
                let mut rng = Rng::new(1);
                t.rows.iter().all(|r| !r.title.trim().is_empty() && r.who.iter().all(|g| !g.npcs.is_empty() && HowMany::read(g.count.trim(), 4, &mut rng).is_some()))
            }
        };
        (!fine).then_some("every result needs a title or a number that reads")
    }
}

enum Becomes {
    Same,
    This(Box<OwnTable>),
    Gone,
    /// Why it stays.
    Stays(String),
}

impl TableChange {
    /// The table it's about.
    pub fn table(&self) -> Option<&OwnTable> {
        self.now.as_ref().or(self.was.as_ref())
    }

    fn on(&self, here: Option<&OwnTable>) -> Becomes {
        match (&self.now, here, &self.was) {
            (Some(now), Some(here), Some(was)) => {
                let both = here.over(was, now).tidy();
                if both == *here { Becomes::Same } else { Becomes::This(Box::new(both)) }
            }
            // (new there, and here already)
            (Some(_), Some(_), None) | (None, None, _) => Becomes::Same,
            (Some(now), None, _) => Becomes::This(Box::new(now.clone().tidy())),
            (None, Some(here), Some(was)) if here != was => Becomes::Stays(format!("{} was deleted on the web, but changed here: it stays", here.name())),
            (None, Some(_), _) => Becomes::Gone,
        }
    }
}

macro_rules! put {
    ($list:expr, $t:expr) => {{
        $list.retain(|x| x.id != $t.id);
        $list.push($t);
        // (the books' stay in their order)
        $list.sort_by_cached_key(|x| if x.sourcebook_id == CUSTOM { (1, x.name.clone()) } else { (0, String::new()) });
    }};
}

impl GmTables {
    /// One of the same kind as `like`.
    pub fn own(&self, like: &OwnTable) -> Option<OwnTable> {
        match like {
            OwnTable::Loot(t) => self.loot.iter().find(|x| x.id == t.id).cloned().map(OwnTable::Loot),
            OwnTable::Encounters(t) => self.encounters.iter().find(|x| x.id == t.id).cloned().map(OwnTable::Encounters),
        }
    }

    pub fn put(&mut self, t: OwnTable) {
        match t {
            OwnTable::Loot(t) => put!(self.loot, t),
            OwnTable::Encounters(t) => put!(self.encounters, t),
        }
    }

    pub fn remove(&mut self, t: &OwnTable) {
        match t {
            OwnTable::Loot(t) => self.loot.retain(|x| x.id != t.id),
            OwnTable::Encounters(t) => self.encounters.retain(|x| x.id != t.id),
        }
    }

    /// All of the GM's own.
    pub fn every_own(&self) -> Vec<OwnTable> {
        let all = self.loot.iter().cloned().map(OwnTable::Loot).chain(self.encounters.iter().cloned().map(OwnTable::Encounters));
        all.filter(OwnTable::is_own).collect()
    }

    /// What leads to it: other tables, and the books' places.
    pub fn users(&self, t: &OwnTable) -> Vec<String> {
        let id = t.id();
        match t {
            OwnTable::Loot(_) => {
                let tables = self.loot.iter().filter(|x| x.id != id && x.rows.iter().any(|r| r.target.as_deref() == Some(id))).map(|x| x.name.clone());
                let places = self.places.iter().filter(|p| serde_json::to_string(p).is_ok_and(|p| p.contains(id))).map(|p| p.name.clone());
                tables.chain(places).collect()
            }
            OwnTable::Encounters(_) => self.encounters.iter().filter(|x| x.id != id && x.rows.iter().any(|r| r.target.as_deref() == Some(id))).map(|x| x.name.clone()).collect(),
        }
    }

    /// Does it here.
    pub fn apply(&mut self, c: &TableChange) {
        let Some(t) = c.table() else { return };
        let here = self.own(t);
        if here.as_ref().is_some_and(|h| !h.is_own()) {
            return;
        }
        match c.on(here.as_ref()) {
            Becomes::This(t) => self.put(*t),
            Becomes::Gone => self.remove(t),
            Becomes::Same | Becomes::Stays(_) => {}
        }
    }
}

impl Db {
    pub async fn own_table(&self, like: &OwnTable) -> Result<Option<OwnTable>, DbError> {
        Ok(match like {
            OwnTable::Loot(t) => self.loot_tables().await?.into_iter().find(|x| x.id == t.id).map(OwnTable::Loot),
            OwnTable::Encounters(t) => self.encounter_tables().await?.into_iter().find(|x| x.id == t.id).map(OwnTable::Encounters),
        })
    }

    async fn put_table(&self, t: &OwnTable) -> Result<(), DbError> {
        match t {
            OwnTable::Loot(t) => self.save_loot_table(t).await,
            OwnTable::Encounters(t) => self.save_encounter_table(t).await,
        }
    }

    /// Not when something leads to it.
    pub async fn delete_own_table(&self, t: &OwnTable) -> Result<(), DbError> {
        match t {
            OwnTable::Loot(t) => self.delete_loot_table(&t.id).await,
            OwnTable::Encounters(t) => self.delete_encounter_table(&t.id).await,
        }
    }

    /// Saves a table that was `was` when it was opened: what changed on it since
    /// then somewhere else stays.
    pub async fn save_table_over(&self, t: &OwnTable, was: Option<&OwnTable>) -> Result<(), DbError> {
        if let Some(was) = was {
            if let Some(now) = self.own_table(t).await? {
                return self.put_table(&t.over(was, &now)).await;
            }
        }
        self.put_table(t).await
    }

    /// Does here what was done to a table somewhere else. Done twice, it's the
    /// same as once. Why it stayed as it was, if it did.
    pub async fn take_table_change(&self, c: &TableChange) -> Result<Option<String>, DbError> {
        let Some(t) = c.table() else { return Ok(None) };
        let here = self.own_table(t).await?;
        if here.as_ref().is_some_and(|h| !h.is_own()) {
            return Ok(None);
        }
        let done = match c.on(here.as_ref()) {
            Becomes::Same => return Ok(None),
            Becomes::Stays(why) => return Ok(Some(why)),
            Becomes::Gone => self.delete_own_table(t).await,
            Becomes::This(t) => match t.problem() {
                Some(why) => return Ok(Some(format!("{}: {why}", t.name()))),
                None => self.put_table(&t).await,
            },
        };
        match done {
            // (something here leads to it)
            Err(DbError::Invalid(why)) => Ok(Some(format!("{}: {why}", t.name()))),
            done => done.map(|_| None),
        }
    }

    /// A browser's tables: the GM's own as they are on the server. True when
    /// something changed.
    pub async fn take_tables(&self, tables: &[OwnTable]) -> Result<bool, DbError> {
        let here = self.gm_tables().await?.every_own();
        let mut changed = false;
        for t in tables.iter().filter(|t| t.is_own() && !here.contains(t)) {
            self.put_table(t).await?;
            changed = true;
        }
        for t in here.iter().filter(|h| !tables.iter().any(|t| t.same_kind(h) && t.id() == h.id())) {
            match t {
                OwnTable::Loot(t) => self.drop_loot_table(&t.id).await?,
                OwnTable::Encounters(t) => self.drop_encounter_table(&t.id).await?,
            }
            changed = true;
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fallout_core::loot::LootRow;

    #[test]
    fn a_step_does_the_same_twice() {
        let row = |low: u32, label: &str| LootRow { low, high: low, kind: "text".into(), label: label.into(), ..Default::default() };
        let table = |name: &str, rows: Vec<LootRow>| OwnTable::Loot(LootTable { id: "a".into(), name: name.into(), d20s: 1, rows, ..Default::default() }).tidy();
        let was = table("Shelf", vec![row(1, "dust")]);
        let step = |was: Option<&OwnTable>, now: Option<&OwnTable>| TableChange { id: 1, was: was.cloned(), now: now.cloned() };
        let mut all = GmTables::default();
        for _ in 0..2 {
            all.apply(&step(None, Some(&was)));
            assert_eq!(all.every_own(), [was.clone()]);
        }
        // the name changed here, the results there
        all.loot[0].name = "Cupboard".into();
        let now = table("Shelves", vec![row(3, "a cup"), row(1, "dust")]);
        for _ in 0..2 {
            all.apply(&step(Some(&was), Some(&now)));
            assert_eq!((all.loot[0].name.as_str(), all.loot[0].rows.len(), all.loot[0].rows[0].low), ("Cupboard", 2, 1));
        }
        all.apply(&step(Some(&now), None));
        assert_eq!(all.loot.len(), 1, "changed here: it stays");
        // one leads to it
        let other = OwnTable::Loot(LootTable { id: "b".into(), name: "Room".into(), rows: vec![LootRow { target: Some("a".into()), ..row(1, "") }], ..Default::default() });
        all.put(other.clone().tidy());
        assert_eq!((all.users(&was), all.users(&other)), (vec!["Room".to_string()], vec![]));
        let last = all.own(&was).unwrap();
        all.apply(&step(Some(&last), None));
        assert_eq!(all.loot.len(), 1);
        // a book's stays
        all.encounters.push(EncounterTable { id: "book".into(), sourcebook_id: 1, ..Default::default() });
        all.apply(&step(None, Some(&OwnTable::Encounters(EncounterTable { id: "book".into(), name: "Mine".into(), ..Default::default() }))));
        assert_eq!(all.encounters[0].name, "");
        assert!(table("", vec![row(1, "x")]).problem().is_some() && table("x", vec![]).problem().is_some() && was.problem().is_none());
    }
}
