//! A store on two sides (8.7.0): the GM's database, and the web server's,
//! where players trade while the GM changes it here. What was traded there is
//! taken over as differences, so neither side's changes are lost. Since 8.15.0
//! the GM also runs them in a browser: what was changed on one side only is
//! taken over, and for anything changed on both this side's counts.

use std::collections::HashMap;

use fallout_core::store::{Stock, StoreKind, StoreSize};
use serde::{Deserialize, Serialize};

use crate::{fingerprint_text, Db, DbError, Store};

/// What the web server gets of a store. Players only ever get a `ShopView` of
/// it, and only while it's open. What came with 8.15.0 has defaults: the last
/// version both sides agreed on may be an older one's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SharedStore {
    id: String,
    party_id: String,
    name: String,
    keeper: String,
    kind: String,
    size: i64,
    caps: i64,
    price_percent: i64,
    free: bool,
    haggle_target: i64,
    haggle_critical: i64,
    master_trader: bool,
    stock: Vec<Stock>,
    #[serde(default = "open")]
    visible: bool,
    #[serde(default)]
    office: bool,
    /// `None`: what's usual for its type and size.
    #[serde(default)]
    max_rarity: Option<i64>,
    #[serde(default)]
    keeper_npc: Option<String>,
    #[serde(default)]
    notes: String,
}

/// Before 8.15.0 only the open ones were shared.
fn open() -> bool {
    true
}

pub fn store_text(s: &Store) -> String {
    let shared = SharedStore {
        id: s.id.clone(),
        party_id: s.party_id.clone(),
        name: s.name.clone(),
        keeper: s.keeper.clone(),
        kind: s.kind.key().into(),
        size: s.size.number(),
        caps: s.caps,
        price_percent: s.price_percent,
        free: s.free,
        haggle_target: s.haggle_target,
        haggle_critical: s.haggle_critical,
        master_trader: s.master_trader,
        // what's sold out isn't news, and one side may keep the line
        stock: s.stock.iter().filter(|l| l.quantity > 0).cloned().collect(),
        visible: s.visible,
        office: s.office,
        max_rarity: Some(s.max_rarity),
        keeper_npc: s.keeper_npc.clone(),
        notes: s.notes.clone(),
    };
    serde_json::to_string(&shared).unwrap_or_default()
}

pub fn store_from_text(text: &str) -> Result<Store, DbError> {
    let bad = |what: &str| DbError::Invalid(format!("that isn't a store: {what}"));
    let s: SharedStore = serde_json::from_str(text).map_err(|e| bad(&e.to_string()))?;
    let kind = StoreKind::from_key(&s.kind).ok_or_else(|| bad("its type"))?;
    let size = StoreSize::from_number(s.size).ok_or_else(|| bad("its size"))?;
    let new = Store::new(&s.party_id, &s.name, kind, size);
    Ok(Store {
        id: s.id,
        keeper: s.keeper,
        caps: s.caps,
        price_percent: s.price_percent,
        visible: s.visible,
        office: s.office,
        max_rarity: s.max_rarity.unwrap_or(new.max_rarity),
        keeper_npc: s.keeper_npc,
        notes: s.notes,
        free: s.free,
        haggle_target: s.haggle_target,
        haggle_critical: s.haggle_critical,
        master_trader: s.master_trader,
        stock: s.stock,
        ..new
    })
}

/// Which version of a store a text is.
pub fn store_rev(text: &str) -> String {
    fingerprint_text(text)
}

/// The same thing, also when it has another price now.
fn alike(a: &Stock, b: &Stock) -> bool {
    (&a.kind, a.item, a.label.to_lowercase(), &a.mods, a.for_item) == (&b.kind, b.item, b.label.to_lowercase(), &b.mods, b.for_item)
}

/// Lines that only have another price there now, or are special now: here too,
/// and in what was agreed, so that their numbers are counted as one line's.
fn repriced(here: &mut Store, agreed: &mut Store, there: &Store) {
    let has = |s: &Store, key: &str| s.stock.iter().any(|l| l.key() == key);
    for i in 0..agreed.stock.len() {
        let was = agreed.stock[i].clone();
        let key = was.key();
        if has(there, &key) {
            continue;
        }
        let Some(now) = there.stock.iter().find(|l| alike(l, &was) && !has(agreed, &l.key())) else { continue };
        for l in here.stock.iter_mut().filter(|l| l.key() == key) {
            (l.price, l.special) = (now.price, now.special);
        }
        (agreed.stock[i].price, agreed.stock[i].special) = (now.price, now.special);
    }
}

/// `here`, with what was done on the web between `agreed` and `there`: traded,
/// or changed by the GM.
pub fn with_trades(here: &Store, agreed: &Store, there: &Store) -> Store {
    let (mut out, mut agreed) = (here.clone(), agreed.clone());
    macro_rules! theirs {
        ($($field:ident),*) => {
            $(if there.$field != agreed.$field && here.$field == agreed.$field {
                out.$field = there.$field.clone();
            })*
        };
    }
    theirs!(name, keeper, keeper_npc, kind, size, office, max_rarity, price_percent, notes, visible, free, haggle_target, haggle_critical, master_trader);
    repriced(&mut out, &mut agreed, there);
    let agreed = &agreed;
    out.caps = (here.caps + there.caps - agreed.caps).max(0);
    let count = |s: &Store, key: &str| s.stock.iter().filter(|l| l.key() == key).map(|l| i64::from(l.quantity)).sum::<i64>();
    let mut seen: Vec<String> = Vec::new();
    for line in agreed.stock.iter().chain(&there.stock) {
        let key = line.key();
        if seen.contains(&key) {
            continue;
        }
        let mut by = count(there, &key) - count(agreed, &key);
        seen.push(key.clone());
        if by == 0 {
            continue;
        }
        // the same line first, then what it's called now
        let mut order: Vec<usize> = (0..out.stock.len()).filter(|i| out.stock[*i].key() == key).collect();
        order.extend((0..out.stock.len()).filter(|i| out.stock[*i].key() != key && alike(&out.stock[*i], line)));
        if by > 0 {
            match order.first() {
                Some(i) => out.stock[*i].quantity = out.stock[*i].quantity.saturating_add(by as u32),
                None => out.stock.push(Stock { quantity: by as u32, ..line.clone() }),
            }
            continue;
        }
        for i in order {
            let had = i64::from(out.stock[i].quantity);
            let left = (had + by).max(0);
            by += had - left;
            out.stock[i].quantity = left as u32;
        }
    }
    out
}

impl Db {
    /// What each store was when it was last the same at `host`.
    pub async fn agreed_stores(&self, host: &str) -> Result<HashMap<String, String>, DbError> {
        Ok(sqlx::query_as::<_, (String, String)>("SELECT store_id, agreed FROM web_stores WHERE host = ?1").bind(host).fetch_all(self.pool()).await?.into_iter().collect())
    }

    /// Notes what a store is at `host`, and saves it as it became here: both
    /// or neither, so nothing traded there is counted twice.
    pub async fn agree_store(&self, id: &str, host: &str, agreed: &str, now: Option<&Store>) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        if let Some(s) = now {
            Self::save_store_in(&mut tx, s).await?;
        }
        sqlx::query("INSERT INTO web_stores (store_id, host, agreed) VALUES (?1, ?2, ?3) ON CONFLICT (store_id, host) DO UPDATE SET agreed = ?3")
            .bind(id)
            .bind(host)
            .bind(agreed)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn forget_agreed(&self, id: &str, host: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM web_stores WHERE store_id = ?1 AND host = ?2").bind(id).bind(host).execute(self.pool()).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(caps: i64, stock: &[(&str, u32, Option<i64>)]) -> Store {
        let mut s = Store::new("p", "Moe's", StoreKind::General, StoreSize::Shop);
        s.id = "s".into();
        s.caps = caps;
        s.stock = stock.iter().map(|(label, quantity, price)| Stock { kind: "text".into(), label: label.to_string(), quantity: *quantity, price: *price, ..Default::default() }).collect();
        s
    }

    #[test]
    fn both_sides_changes_count() {
        let agreed = store(100, &[("rope", 5, None), ("lamp", 2, None), ("hat", 1, None)]);
        // on the web: 2 ropes, the last hat, and a boot sold to the store
        let there = store(130, &[("rope", 3, None), ("lamp", 2, None), ("boot", 1, None)]);
        // here: more ropes, another price for the hat, no lamps, caps paid out
        let here = store(90, &[("rope", 9, None), ("hat", 1, Some(7))]);
        let now = with_trades(&here, &agreed, &there);
        assert_eq!(now.caps, 120);
        let have = |label: &str| now.stock.iter().filter(|s| s.label == label).map(|s| s.quantity).sum::<u32>();
        assert_eq!((have("rope"), have("hat"), have("lamp"), have("boot")), (7, 0, 0, 1));
        // nothing traded: as it is here, and more than there is can't go
        assert_eq!(with_trades(&here, &agreed, &agreed), here);
        assert_eq!(with_trades(&store(5, &[("rope", 1, None)]), &agreed, &store(60, &[("rope", 1, None)])).stock[0].quantity, 0);
    }

    #[test]
    fn text_and_back() {
        let mut s = store(10, &[("rope", 5, None), ("gone", 0, None)]);
        (s.notes, s.free, s.max_rarity) = ("he's a synth".into(), true, 5);
        let text = store_text(&s);
        assert!(!text.contains("gone"));
        let back = store_from_text(&text).unwrap();
        assert!(back.free && !back.visible && back.stock.len() == 1 && back.notes == s.notes && back.max_rarity == 5);
        assert_eq!(store_text(&back), text);
        assert!(store_from_text("{}").is_err());
        // one from before 8.15.0 was open
        let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
        for new in ["visible", "office", "max_rarity", "keeper_npc", "notes"] {
            old.as_object_mut().unwrap().remove(new);
        }
        let old = store_from_text(&old.to_string()).unwrap();
        assert!(old.visible && old.notes.is_empty() && old.max_rarity == StoreSize::Shop.max_rarity(StoreKind::General));
    }

    #[test]
    fn the_gm_changes_it_there() {
        let agreed = store(100, &[("rope", 5, None), ("lamp", 2, Some(3))]);
        // there: another name, open, rope for 9 now and one sold, no lamps
        let there = Store { name: "Moe's Bats".into(), visible: true, notes: "a synth".into(), ..store(109, &[("rope", 4, Some(9))]) };
        assert_eq!(store_text(&with_trades(&agreed, &agreed, &there)), store_text(&there));
        // here meanwhile: another name too, and more rope
        let here = Store { name: "Moe".into(), keeper: "Moe".into(), ..store(100, &[("rope", 8, None), ("lamp", 2, Some(3))]) };
        let now = with_trades(&here, &agreed, &there);
        assert_eq!((now.name.as_str(), now.keeper.as_str(), now.notes.as_str(), now.visible, now.caps), ("Moe", "Moe", "a synth", true, 109));
        let left: Vec<_> = now.stock.iter().filter(|s| s.quantity > 0).map(|s| (s.label.as_str(), s.quantity, s.price)).collect();
        assert_eq!(left, [("rope", 7, Some(9))]);
    }
}
