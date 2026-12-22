//! Storefronts (3.6.0): a party's stores and what they have.

use fallout_core::store::{Good, Goods, Stock, StoreKind, StoreSize};
use sqlx::Row;

use crate::{Db, DbError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    pub id: String,
    pub party_id: String,
    pub name: String,
    pub keeper: String,
    pub kind: StoreKind,
    pub size: StoreSize,
    pub office: bool,
    pub max_rarity: i64,
    pub caps: i64,
    pub price_percent: i64,
    pub notes: String,
    pub stock: Vec<Stock>,
}

impl Store {
    /// A new one, not saved yet.
    pub fn new(party_id: &str, name: &str, kind: StoreKind, size: StoreSize) -> Store {
        Store {
            id: uuid::Uuid::now_v7().to_string(),
            party_id: party_id.to_string(),
            name: name.to_string(),
            keeper: String::new(),
            kind,
            size,
            office: false,
            max_rarity: size.max_rarity(kind),
            caps: 0,
            price_percent: 100,
            notes: String::new(),
            stock: Vec::new(),
        }
    }

    /// The same under another name.
    pub fn copy(&self) -> Store {
        Store { id: uuid::Uuid::now_v7().to_string(), name: format!("{} (copy)", self.name), ..self.clone() }
    }
}

impl Db {
    /// A party's stores with their stock, by name.
    pub async fn stores(&self, party_id: &str) -> Result<Vec<Store>, DbError> {
        let mut out = Vec::new();
        for r in &sqlx::query("SELECT * FROM stores WHERE party_id = ?1 ORDER BY name COLLATE NOCASE, created")
            .bind(party_id)
            .fetch_all(&self.pool)
            .await?
        {
            let id: String = r.try_get("id")?;
            let kind: String = r.try_get("kind")?;
            let size: i64 = r.try_get("size")?;
            let mut stock = Vec::new();
            for s in &sqlx::query("SELECT * FROM store_stock WHERE store_id = ?1 ORDER BY id").bind(&id).fetch_all(&self.pool).await? {
                let mods: String = s.try_get("mods")?;
                stock.push(Stock {
                    kind: s.try_get("kind")?,
                    item: s.try_get("item_id")?,
                    label: s.try_get("label")?,
                    mods: serde_json::from_str(&mods).unwrap_or_default(),
                    for_item: s.try_get("for_item")?,
                    quantity: s.try_get("quantity")?,
                    price: s.try_get("price")?,
                    special: s.try_get::<i64, _>("special")? != 0,
                });
            }
            out.push(Store {
                kind: StoreKind::from_key(&kind).ok_or_else(|| DbError::Invalid(format!("store type {kind}")))?,
                size: StoreSize::from_number(size).ok_or_else(|| DbError::Invalid(format!("store size {size}")))?,
                id,
                party_id: party_id.to_string(),
                name: r.try_get("name")?,
                keeper: r.try_get("keeper")?,
                office: r.try_get::<i64, _>("office")? != 0,
                max_rarity: r.try_get("max_rarity")?,
                caps: r.try_get("caps")?,
                price_percent: r.try_get("price_percent")?,
                notes: r.try_get("notes")?,
                stock,
            });
        }
        Ok(out)
    }

    /// Saves a store, new or changed, with all its stock.
    pub async fn save_store(&self, s: &Store) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO stores (id, party_id, name, keeper, kind, size, office, max_rarity, caps, price_percent, notes) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
             ON CONFLICT (id) DO UPDATE SET name = ?3, keeper = ?4, kind = ?5, size = ?6, office = ?7, max_rarity = ?8, \
             caps = ?9, price_percent = ?10, notes = ?11",
        )
        .bind(&s.id)
        .bind(&s.party_id)
        .bind(&s.name)
        .bind(&s.keeper)
        .bind(s.kind.key())
        .bind(s.size.number())
        .bind(s.office)
        .bind(s.max_rarity)
        .bind(s.caps)
        .bind(s.price_percent)
        .bind(&s.notes)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM store_stock WHERE store_id = ?1").bind(&s.id).execute(&mut *tx).await?;
        for i in &s.stock {
            sqlx::query(
                "INSERT INTO store_stock (store_id, kind, item_id, label, mods, for_item, quantity, price, special) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )
            .bind(&s.id)
            .bind(&i.kind)
            .bind(i.item)
            .bind(&i.label)
            .bind(serde_json::to_string(&i.mods).unwrap_or_else(|_| "[]".into()))
            .bind(i.for_item)
            .bind(i.quantity)
            .bind(i.price)
            .bind(i.special)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn delete_store(&self, id: &str) -> Result<(), DbError> {
        // the stock goes with it
        sqlx::query("DELETE FROM stores WHERE id = ?1").bind(id).execute(&self.pool).await?;
        Ok(())
    }

    /// Everything a store can sell, by name within each kind.
    pub async fn load_goods(&self) -> Result<Goods, DbError> {
        let mut list = Vec::new();
        for (kind, sql) in [
            ("weapons", "SELECT id, name, cost, rarity, 0 AS class, sourcebook_id AS book, '' AS found, 0 AS thrown FROM weapons"),
            (
                "ammo",
                "SELECT id, name, cost, rarity, 0 AS class, sourcebook_id AS book, COALESCE(roll_quantity, '1') AS found, \
                 EXISTS (SELECT 1 FROM weapons w WHERE w.ammo = a.id AND w.name = a.name) AS thrown FROM ammo a",
            ),
            ("apparel", "SELECT id, name, cost, rarity, type AS class, sourcebook_id AS book, '' AS found, 0 AS thrown FROM apparel"),
            ("consumables", "SELECT id, name, cost, rarity, type AS class, sourcebook_id AS book, '' AS found, 0 AS thrown FROM consumables"),
            ("gear", "SELECT id, name, cost, rarity, 0 AS class, sourcebook_id AS book, '' AS found, 0 AS thrown FROM gear"),
            ("robot_modules", "SELECT id, name, cost, rarity, 0 AS class, sourcebook_id AS book, '' AS found, 0 AS thrown FROM robot_modules"),
            ("weapon_mods", "SELECT id, name, cost, NULL AS rarity, 0 AS class, NULL AS book, '' AS found, 0 AS thrown FROM weapon_mods"),
            ("apparel_mods", "SELECT id, name, cost, NULL AS rarity, 0 AS class, NULL AS book, '' AS found, 0 AS thrown FROM apparel_mods"),
        ] {
            for r in &sqlx::query(&format!("{sql} ORDER BY name COLLATE NOCASE, id")).fetch_all(&self.pool).await? {
                let name: String = r.try_get("name")?;
                list.push(Good {
                    kind: kind.to_string(),
                    id: r.try_get("id")?,
                    name: name.trim().to_string(),
                    cost: r.try_get::<Option<i64>, _>("cost")?.unwrap_or(0),
                    rarity: r.try_get("rarity")?,
                    class: r.try_get::<Option<i64>, _>("class")?.unwrap_or(0),
                    book: r.try_get("book")?,
                    found: r.try_get("found")?,
                    thrown: r.try_get::<i64, _>("thrown")? != 0,
                });
            }
        }
        // core p. 208
        for (id, name, cost) in [(0, "Common materials", 1), (1, "Uncommon materials", 3), (2, "Rare materials", 5)] {
            list.push(Good {
                kind: "materials".into(),
                id,
                name: name.into(),
                cost,
                rarity: None,
                class: 0,
                book: None,
                found: String::new(),
                thrown: false,
            });
        }
        Ok(Goods::new(list))
    }
}
