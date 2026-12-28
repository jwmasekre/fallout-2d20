//! Storefronts (3.6.0): a party's stores and what they have.

use fallout_core::store::{add_stock, Good, Goods, Stock, StoreKind, StoreSize};
use fallout_core::trade::sellables;
use sqlx::Row;

use crate::materials::First;
use crate::records::{ModKind, StackKind};
use crate::{Db, DbError, Gift, NpcDraft, NpcKind};

/// What changes hands. Goods are named by `Stock::key`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Deal {
    pub store_id: String,
    pub character_id: String,
    pub buy: Vec<(String, u32)>,
    pub sell: Vec<(String, u32)>,
    /// What the character pays; below 0, what they get.
    pub caps: i64,
}

/// What a trade is worth before haggling: the price of what's bought, and the
/// books' value of what's sold. `None` when something in it isn't there.
pub fn quote(store: &Store, owned: &[Stock], goods: &Goods, buy: &[(String, u32)], sell: &[(String, u32)]) -> Option<(i64, i64)> {
    let mut totals = (0, 0);
    for (key, n) in buy {
        let s = store.stock.iter().find(|s| s.key() == *key && s.quantity >= *n)?;
        totals.0 += goods.price(s, store.price_percent) * i64::from(*n);
    }
    for (key, n) in sell {
        let s = owned.iter().find(|s| s.key() == *key && s.quantity >= *n)?;
        totals.1 += goods.book_price(s) * i64::from(*n);
    }
    Some(totals)
}

/// What this many of a stock line add to a character.
fn stock_gifts(s: &Stock, n: u32, goods: &Goods) -> Vec<Gift> {
    let named = |text: &str| vec![Gift::Misc(if n > 1 { format!("{text} x{n}") } else { text.to_string() })];
    let Some(item) = s.item else { return named(&s.label) };
    let each = |g: Gift| vec![g; n as usize];
    match s.kind.as_str() {
        "consumables" => vec![Gift::Stack(StackKind::Consumable, item, n)],
        "gear" => vec![Gift::Stack(StackKind::Gear, item, n)],
        "ammo" => {
            let mut out = vec![Gift::Stack(StackKind::Ammo, item, n)];
            // sold as ammunition, but it is the weapon
            if let Some(a) = goods.get("ammo", item).filter(|g| g.thrown) {
                out.extend(goods.list.iter().find(|g| g.kind == "weapons" && g.name == a.name).map(|w| Gift::WeaponOnce(w.id)));
            }
            out
        }
        "materials" => vec![s.material().map(|m| Gift::Material(m, n)).unwrap_or(Gift::Junk(item as usize, n))],
        "robot_modules" => each(Gift::Module(item)),
        "apparel" if s.mods.is_empty() => each(Gift::Apparel(item)),
        "apparel" => each(Gift::ModdedApparel { id: item, mods: s.mods.clone() }),
        "weapons" => {
            let name = goods.get("weapons", item).map(|g| g.name.as_str()).unwrap_or_default();
            // grenades and knives are counted as ammunition
            match goods.list.iter().find(|g| g.kind == "ammo" && g.thrown && g.name == name) {
                Some(a) => vec![Gift::WeaponOnce(item), Gift::Stack(StackKind::Ammo, a.id, n)],
                None => each(Gift::Weapon { id: item, mods: s.mods.clone() }),
            }
        }
        "weapon_mods" | "apparel_mods" => {
            let kind = if s.kind == "weapon_mods" { ModKind::Weapon } else { ModKind::Apparel };
            match s.for_item {
                Some(for_item) => each(Gift::Mod { kind, id: item, for_item }),
                None => named(goods.of(s).map(|g| g.name.as_str()).unwrap_or("a mod")),
            }
        }
        _ => named(&s.label),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    pub id: String,
    pub party_id: String,
    pub name: String,
    pub keeper: String,
    /// The npc it's tied to, for `Db::store_keeper`.
    pub keeper_npc: Option<String>,
    pub kind: StoreKind,
    pub size: StoreSize,
    pub office: bool,
    pub max_rarity: i64,
    pub caps: i64,
    pub price_percent: i64,
    pub notes: String,
    /// Players in a hosted game see it.
    pub visible: bool,
    /// They buy without asking the GM.
    pub free: bool,
    /// The keeper's CHA + Barter, and the highest roll that's a critical.
    pub haggle_target: i64,
    pub haggle_critical: i64,
    /// Master Trader: one automatic success on opposed Barter tests.
    pub master_trader: bool,
    pub stock: Vec<Stock>,
    /// Goes up with every change; saving an older one is refused.
    pub rev: i64,
}

impl Store {
    /// A new one, not saved yet.
    pub fn new(party_id: &str, name: &str, kind: StoreKind, size: StoreSize) -> Store {
        Store {
            id: uuid::Uuid::now_v7().to_string(),
            party_id: party_id.to_string(),
            name: name.to_string(),
            keeper: String::new(),
            keeper_npc: None,
            kind,
            size,
            office: false,
            max_rarity: size.max_rarity(kind),
            caps: 0,
            price_percent: 100,
            notes: String::new(),
            visible: false,
            free: false,
            haggle_target: 13,
            haggle_critical: 1,
            master_trader: true,
            stock: Vec::new(),
            rev: 0,
        }
    }

    /// The same under another name.
    pub fn copy(&self) -> Store {
        Store { id: uuid::Uuid::now_v7().to_string(), name: format!("{} (copy)", self.name), rev: 0, visible: false, ..self.clone() }
    }
}

/// How a store points at a codex npc.
pub fn keeper_ref(kind: NpcKind, id: &str) -> String {
    format!("{}:{id}", if kind == NpcKind::Creature { "creature" } else { "character" })
}

impl Db {
    /// The npc a store is tied to, as they are now; None when they're gone.
    pub async fn store_keeper(&self, store: &Store) -> Result<Option<NpcDraft>, DbError> {
        let Some((from, id)) = store.keeper_npc.as_deref().and_then(|k| k.split_once(':')) else { return Ok(None) };
        let found = match from {
            "party" => self.party_npc(id).await.map(|n| n.draft),
            "creature" => self.npc_draft(NpcKind::Creature, id).await,
            _ => self.npc_draft(NpcKind::Character, id).await,
        };
        match found {
            Ok(d) => Ok(Some(d)),
            Err(DbError::NotFound(_) | DbError::Sqlx(sqlx::Error::RowNotFound)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// A party's stores with their stock, by name.
    pub async fn stores(&self, party_id: &str) -> Result<Vec<Store>, DbError> {
        // a settlement's stockpile isn't one
        self.stores_where("party_id = ?1 AND id NOT IN (SELECT id FROM settlements) AND id NOT IN (SELECT id FROM party_vehicles)", party_id).await
    }

    pub async fn store(&self, id: &str) -> Result<Store, DbError> {
        self.stores_where("id = ?1", id).await?.pop().ok_or_else(|| DbError::NotFound("that store".into()))
    }

    async fn stores_where(&self, condition: &str, value: &str) -> Result<Vec<Store>, DbError> {
        let mut out = Vec::new();
        for r in &sqlx::query(&format!("SELECT * FROM stores WHERE {condition} ORDER BY name COLLATE NOCASE, created"))
            .bind(value)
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
                party_id: r.try_get("party_id")?,
                name: r.try_get("name")?,
                keeper: r.try_get("keeper")?,
                keeper_npc: r.try_get("keeper_npc")?,
                office: r.try_get::<i64, _>("office")? != 0,
                max_rarity: r.try_get("max_rarity")?,
                caps: r.try_get("caps")?,
                price_percent: r.try_get("price_percent")?,
                notes: r.try_get("notes")?,
                visible: r.try_get::<i64, _>("visible")? != 0,
                free: r.try_get::<i64, _>("free")? != 0,
                haggle_target: r.try_get("haggle_target")?,
                haggle_critical: r.try_get("haggle_critical")?,
                master_trader: r.try_get::<i64, _>("master_trader")? != 0,
                stock,
                rev: r.try_get("rev")?,
            });
        }
        Ok(out)
    }

    /// Saves a store, new or changed, with all its stock. Returns its new
    /// `rev`; `DbError::Conflict` when it changed since it was read.
    pub async fn save_store(&self, s: &Store) -> Result<i64, DbError> {
        let mut tx = self.pool.begin().await?;
        let rev = Self::save_store_in(&mut tx, s).await?;
        tx.commit().await?;
        Ok(rev)
    }

    pub(crate) async fn save_store_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, s: &Store) -> Result<i64, DbError> {
        let done = sqlx::query(
            "INSERT INTO stores (id, party_id, name, keeper, kind, size, office, max_rarity, caps, price_percent, notes, \
             visible, free, haggle_target, haggle_critical, master_trader, keeper_npc, rev) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?18, ?17 + 1) \
             ON CONFLICT (id) DO UPDATE SET name = ?3, keeper = ?4, kind = ?5, size = ?6, office = ?7, max_rarity = ?8, \
             caps = ?9, price_percent = ?10, notes = ?11, visible = ?12, free = ?13, haggle_target = ?14, \
             haggle_critical = ?15, master_trader = ?16, keeper_npc = ?18, rev = ?17 + 1 WHERE rev = ?17",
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
        .bind(s.visible)
        .bind(s.free)
        .bind(s.haggle_target)
        .bind(s.haggle_critical)
        .bind(s.master_trader)
        .bind(s.rev)
        .bind(&s.keeper_npc)
        .execute(&mut **tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::Conflict);
        }
        sqlx::query("DELETE FROM store_stock WHERE store_id = ?1").bind(&s.id).execute(&mut **tx).await?;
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
            .execute(&mut **tx)
            .await?;
        }
        Ok(s.rev + 1)
    }

    /// A trade between a store and a character, all or nothing: goods and
    /// caps change hands, and the store keeps what it buys.
    pub async fn trade(&self, deal: &Deal, goods: &Goods) -> Result<(), DbError> {
        let refuse = |text: String| Err(DbError::Invalid(text));
        let id = deal.character_id.as_str();
        let mut store = self.store(&deal.store_id).await?;
        let character = self.load_character(id).await?;
        let owned = sellables(&character, goods);
        let mut gifts = Vec::new();
        for (key, n) in deal.buy.iter().filter(|(_, n)| *n > 0) {
            let Some(line) = store.stock.iter_mut().find(|s| s.key() == *key) else {
                return refuse("the store doesn't have that any more".into());
            };
            if line.quantity < *n {
                return refuse(format!("the store has only {} left of something in the trade", line.quantity));
            }
            line.quantity -= n;
            gifts.extend(stock_gifts(line, *n, goods));
        }
        let mut sold = Vec::new();
        for (key, n) in deal.sell.iter().filter(|(_, n)| *n > 0) {
            match owned.iter().find(|s| s.key() == *key) {
                Some(s) if s.quantity >= *n => sold.push(Stock { quantity: *n, ..s.clone() }),
                _ => return refuse(format!("{} doesn't have everything they're selling", character.name)),
            }
        }
        if character.caps < deal.caps {
            return refuse(format!("{} has {} caps, not {}", character.name, character.caps, deal.caps));
        }
        if store.caps < -deal.caps {
            return refuse(format!("{} has only {} caps", store.name, store.caps));
        }
        store.caps += deal.caps;
        for s in &sold {
            add_stock(&mut store.stock, s.clone());
        }
        let mut tx = self.pool.begin().await?;
        Self::save_store_in(&mut tx, &store).await?;
        sqlx::query("UPDATE characters SET caps = COALESCE(caps, 0) - ?1 WHERE id = ?2").bind(deal.caps).bind(id).execute(&mut *tx).await?;
        for s in &sold {
            Self::take_item(&mut tx, id, s).await?;
        }
        Self::give_in(&mut tx, id, &gifts).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Takes something `sellables` listed.
    async fn take_item(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, id: &str, s: &Stock) -> Result<(), DbError> {
        let gone = || DbError::Invalid("they don't have that any more".into());
        let item = s.item.ok_or_else(gone)?;
        let (rows, mods) = match s.kind.as_str() {
            "materials" => {
                return match s.material() {
                    Some(m) => Self::change_material(tx, id, m, -i64::from(s.quantity)).await,
                    None => Self::take_junk(tx, id, item as usize, s.quantity, First::Generic).await,
                }
            }
            "consumables" | "gear" | "ammo" => {
                let kind = match s.kind.as_str() {
                    "consumables" => StackKind::Consumable,
                    "gear" => StackKind::Gear,
                    _ => StackKind::Ammo,
                };
                let (table, column) = kind.table();
                return Self::take_stack(tx, id, table, column, item, s.quantity, "of something sold").await;
            }
            "weapon_mods" | "apparel_mods" => {
                let (table, column) = if s.kind == "weapon_mods" {
                    ("character_carried_weapon_mods", "weapon_id")
                } else {
                    ("character_carried_apparel_mods", "apparel_id")
                };
                for _ in 0..s.quantity {
                    let done = sqlx::query(&format!(
                        "UPDATE {table} SET quantity = quantity - 1 WHERE id = (SELECT id FROM {table} \
                         WHERE character_id = ?1 AND mod_id = ?2 AND {column} IS ?3 AND quantity > 0 ORDER BY id LIMIT 1)"
                    ))
                    .bind(id)
                    .bind(item)
                    .bind(s.for_item)
                    .execute(&mut **tx)
                    .await?;
                    if done.rows_affected() == 0 {
                        return Err(gone());
                    }
                }
                sqlx::query(&format!("DELETE FROM {table} WHERE character_id = ?1 AND quantity <= 0")).bind(id).execute(&mut **tx).await?;
                return Ok(());
            }
            "robot_modules" => ("SELECT id FROM character_robot_modules WHERE character_id = ?1 AND module_id = ?2 AND COALESCE(equipped, 0) = 0 ORDER BY id", None),
            "weapons" => (
                "SELECT id FROM character_weapons WHERE character_id = ?1 AND weapon_id = ?2 \
                 AND id NOT IN (SELECT character_weapon_id FROM character_weapon_legendary WHERE character_weapon_id IS NOT NULL) ORDER BY id",
                Some("SELECT mod_id FROM character_weapon_mods WHERE character_weapon_id = ?1 ORDER BY mod_id"),
            ),
            "apparel" => (
                "SELECT id FROM character_apparel WHERE character_id = ?1 AND apparel_id = ?2 AND COALESCE(equipped, 0) = 0 \
                 AND COALESCE(legendary, 0) = 0 AND frame_id IS NULL AND COALESCE(health_lost, 0) = 0 \
                 AND id NOT IN (SELECT frame_id FROM character_apparel WHERE frame_id IS NOT NULL) \
                 AND id NOT IN (SELECT character_apparel_id FROM character_armor_legendary WHERE character_apparel_id IS NOT NULL) ORDER BY id",
                Some("SELECT mod_id FROM character_apparel_mods WHERE character_apparel_id = ?1 ORDER BY mod_id"),
            ),
            _ => return Err(gone()),
        };
        let table = match s.kind.as_str() {
            "robot_modules" => "character_robot_modules",
            "weapons" => "character_weapons",
            _ => "character_apparel",
        };
        let mut left = s.quantity;
        for row in sqlx::query_scalar::<_, i64>(rows).bind(id).bind(item).fetch_all(&mut **tx).await? {
            if left == 0 {
                break;
            }
            if let Some(sql) = mods {
                let on: Vec<i64> = sqlx::query_scalar(sql).bind(row).fetch_all(&mut **tx).await?;
                if on != s.mods {
                    continue;
                }
            }
            // its mods go with it (ON DELETE CASCADE)
            sqlx::query(&format!("DELETE FROM {table} WHERE id = ?1")).bind(row).execute(&mut **tx).await?;
            left -= 1;
        }
        if left > 0 {
            return Err(gone());
        }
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
        let (secret, only_in) = (self.secret_items().await?, self.items_of_one_party().await?);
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
                let (name, id): (String, i64) = (r.try_get("name")?, r.try_get("id")?);
                list.push(Good {
                    kind: kind.to_string(),
                    id,
                    name: name.trim().to_string(),
                    cost: r.try_get::<Option<i64>, _>("cost")?.unwrap_or(0),
                    // (no roll finds a thing without one)
                    rarity: r.try_get::<Option<i64>, _>("rarity")?.filter(|_| {
                        // (nor, by a roll, what's in one campaign only: this list is everybody's)
                        let key = (kind.to_string(), id);
                        !secret.contains(&key) && !only_in.contains_key(&key)
                    }),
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
