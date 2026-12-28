//! The GM's own items changed in a browser (8.19.0). The desktop app has the
//! items; the server writes what was changed there at once, and keeps a note of
//! each step until the desktop app has done the same.

use serde::{Deserialize, Serialize};

use crate::own_items::{own_id, write};
use crate::pieces::{merged, Kinds};
use crate::{Db, DbError, ItemDraft, ItemKind};

/// One step. An item is as `every_own_item` has it: a thrown weapon's
/// ammunition goes with it, before it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemChange {
    pub id: i64,
    /// Empty: it's a new one.
    pub was: Vec<ItemDraft>,
    /// Empty: it was deleted.
    pub now: Vec<ItemDraft>,
}

const KINDS: Kinds = Kinds { whole: &[], sums: &[], lists: &[] };

/// `here`, with what became of `was` in `there`. Changed on both sides,
/// `here`'s counts.
pub fn item_over(here: &ItemDraft, was: &ItemDraft, there: &ItemDraft) -> ItemDraft {
    let json = |d: &ItemDraft| serde_json::to_value(d).ok();
    merged(&KINDS, "", json(here).as_ref(), json(was).as_ref(), json(there).as_ref()).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_else(|| here.clone())
}

fn same(a: &ItemDraft, b: &ItemDraft) -> bool {
    (a.kind(), a.id) == (b.kind(), b.id)
}

impl ItemDraft {
    /// With an id, so that saving it twice makes one item.
    pub fn with_id(mut self) -> ItemDraft {
        self.id = self.id.or_else(|| Some(own_id()));
        self
    }
}

impl Db {
    /// Saves an item that was `was` when it was opened: what changed on it
    /// since then somewhere else stays.
    pub async fn save_item_over(&self, d: &ItemDraft, was: Option<&ItemDraft>) -> Result<i64, DbError> {
        if let (Some(id), Some(was)) = (d.id, was.filter(|w| same(w, d))) {
            if self.is_own(d.kind(), id).await? {
                return self.save_item(&item_over(d, was, &self.item_draft(d.kind(), id).await?)).await;
            }
        }
        self.save_item(d).await
    }

    /// One of the GM's own, for an `ItemChange`. Empty: there's no such item.
    pub async fn item_with_ammo(&self, kind: ItemKind, id: i64) -> Result<Vec<ItemDraft>, DbError> {
        use crate::{Shots, What};
        if !self.is_own(kind, id).await? {
            return Ok(Vec::new());
        }
        let mut out = vec![self.sent_item(kind, id).await?];
        let thrown = matches!(self.item_draft(kind, id).await?.what, What::Weapon(w) if w.shots == Shots::Itself);
        if let (true, What::Weapon(w)) = (thrown, &out[0].what) {
            if let Shots::Ammo(a) = w.shots {
                if self.is_own(ItemKind::Ammo, a).await? {
                    out.insert(0, self.sent_item(ItemKind::Ammo, a).await?);
                }
            }
        }
        Ok(out)
    }

    /// Does here what was done to an item somewhere else. What was changed here
    /// as well stays. Done twice, it's the same as once. Why something stayed,
    /// if it did.
    pub async fn take_item_change(&self, c: &ItemChange) -> Result<Option<String>, DbError> {
        match self.do_item_change(c).await {
            // (it would be refused every time)
            Err(DbError::Invalid(why)) => Ok(Some(why)),
            done => done,
        }
    }

    async fn do_item_change(&self, c: &ItemChange) -> Result<Option<String>, DbError> {
        for d in &c.now {
            let (kind, Some(id)) = (d.kind(), d.id) else { continue };
            let is_here = self.has_item(kind, id).await?;
            let mut now = d.clone();
            if is_here {
                // (a book's stays as it is; one that's new there and here
                // already came before)
                let was = c.was.iter().find(|w| same(w, d));
                let (true, Some(was)) = (self.is_own(kind, id).await?, was) else { continue };
                let here = self.sent_item(kind, id).await?;
                now = item_over(&here, was, d);
                if now == here {
                    continue;
                }
            }
            self.trim_item(&mut now).await?;
            let mut tx = self.pool().begin().await?;
            write(&mut tx, &now, id, !is_here, None).await?;
            tx.commit().await?;
        }
        // (a weapon before its ammunition)
        for d in c.was.iter().rev().filter(|w| !c.now.iter().any(|d| same(d, w))) {
            let (kind, Some(id)) = (d.kind(), d.id) else { continue };
            if !self.has_item(kind, id).await? {
                continue;
            }
            if self.sent_item(kind, id).await? != *d {
                return Ok(Some(format!("{} was deleted on the web, but changed here: it stays", d.name)));
            }
            match self.delete_item(kind, id).await {
                Err(DbError::Invalid(why)) => return Ok(Some(format!("{} was deleted on the web: {why}", d.name))),
                done => done?,
            }
        }
        Ok(None)
    }

    /// Deletes the GM's own items that aren't among `items`, unless a character
    /// here has them. True when something changed.
    pub async fn drop_other_items(&self, items: &[ItemDraft]) -> Result<bool, DbError> {
        let own: Vec<(String, i64)> = sqlx::query_as("SELECT kind, item_id FROM own_items ORDER BY kind = 'ammo'").fetch_all(self.pool()).await?;
        let mut changed = false;
        for (table, id) in own {
            let Some(kind) = ItemKind::ALL.into_iter().find(|k| k.table() == table) else { continue };
            if !items.iter().any(|d| d.kind() == kind && d.id == Some(id)) && self.has_item(kind, id).await? {
                changed |= self.delete_item(kind, id).await.is_ok();
            }
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::What;

    #[test]
    fn both_changes_to_an_item_stay() {
        let was = ItemDraft { name: "Old Gun".into(), cost: 10, ..ItemDraft::blank(ItemKind::Weapon) }.with_id();
        let (mut here, mut there) = (was.clone(), was.clone());
        (here.cost, there.cost, there.weight, there.party) = (20, 30, 4, Some("p".into()));
        let What::Weapon(w) = &mut there.what else { panic!() };
        (w.damage, w.effects) = (9, vec![(1, None)]);
        let now = item_over(&here, &was, &there);
        assert_eq!(now, ItemDraft { cost: 20, ..there.clone() });
        assert_eq!(item_over(&now, &was, &there), now);
        assert_eq!(item_over(&was, &was, &was), was);
    }
}
