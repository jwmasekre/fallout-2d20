//! The GM's own items (8.16.0): weapons, apparel, consumables and the rest,
//! and mods, from scratch or from a copy of any other.
//!
//! They sit in the same tables as the books' (as sourcebook 2, "Custom"), so
//! everything that knows items knows these. New ones get a random negative
//! id: no update gives those to a book's item, and two GMs' don't clash.

use std::collections::{HashMap, HashSet};

use fallout_core::perks::parse_string_list;
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{Db, DbError, CUSTOM_BOOK};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Weapon,
    Apparel,
    Consumable,
    Ammo,
    Gear,
    Module,
    WeaponMod,
    ApparelMod,
}

impl ItemKind {
    pub const ALL: [ItemKind; 8] =
        [ItemKind::Weapon, ItemKind::Apparel, ItemKind::Consumable, ItemKind::Ammo, ItemKind::Gear, ItemKind::Module, ItemKind::WeaponMod, ItemKind::ApparelMod];

    /// The table they're in.
    pub fn table(self) -> &'static str {
        match self {
            ItemKind::Weapon => "weapons",
            ItemKind::Apparel => "apparel",
            ItemKind::Consumable => "consumables",
            ItemKind::Ammo => "ammo",
            ItemKind::Gear => "gear",
            ItemKind::Module => "robot_modules",
            ItemKind::WeaponMod => "weapon_mods",
            ItemKind::ApparelMod => "apparel_mods",
        }
    }

    pub fn many(self) -> &'static str {
        match self {
            ItemKind::Weapon => "weapons",
            ItemKind::Apparel => "apparel",
            ItemKind::Consumable => "consumables",
            ItemKind::Ammo => "ammunition",
            ItemKind::Gear => "gear",
            ItemKind::Module => "robot modules",
            ItemKind::WeaponMod => "weapon mods",
            ItemKind::ApparelMod => "apparel mods",
        }
    }

    pub fn is_mod(self) -> bool {
        matches!(self, ItemKind::WeaponMod | ItemKind::ApparelMod)
    }
}

/// What a weapon shoots.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shots {
    #[default]
    Nothing,
    Ammo(i64),
    /// It's thrown: it is its own ammunition, which has the same name.
    Itself,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeaponDraft {
    /// `skills.id`
    pub skill: i64,
    pub damage: i64,
    /// As in the table: Ph, En, Ph/En, ...
    pub damage_type: String,
    pub rate: i64,
    pub range: String,
    pub shots: Shots,
    /// (`dam_effects.id`, value)
    pub effects: Vec<(i64, Option<i64>)>,
    /// (`qualities.id`, value)
    pub qualities: Vec<(i64, Option<i64>)>,
    pub slots: Vec<i64>,
    pub mods: Vec<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApparelDraft {
    /// `apparel_types.id`
    pub class: i64,
    pub dog: bool,
    pub physical: i64,
    pub energy: i64,
    pub radiation: i64,
    /// Power armor has some.
    pub health: i64,
    pub frame: bool,
    /// `body_locations.id`
    pub covers: Vec<i64>,
    pub slots: Vec<i64>,
    pub mods: Vec<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsumableDraft {
    /// `consumable_types.id`
    pub class: i64,
    pub heals: i64,
    pub rads: i64,
    /// I, B, L or 0
    pub duration: String,
    pub addiction: i64,
    pub addiction_type: Option<i64>,
    /// A publication: the perk it teaches.
    pub teaches: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AmmoDraft {
    /// How much there is when it's found: "6+3CD".
    pub found: String,
    /// The kinds it can be loaded instead of.
    pub instead_of: Vec<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModDraft {
    pub slot: i64,
    /// Weapon mods: what it puts before the weapon's name.
    pub prefix: String,
    /// Apparel mods.
    pub physical: i64,
    pub energy: i64,
    pub radiation: i64,
    pub health: i64,
    /// Apparel mods: the skill for fitting it.
    pub skill: Option<i64>,
    /// (`perks.id`, rank) needed to make it.
    pub perks: Vec<(i64, i64)>,
    /// The weapons or apparel it goes on.
    pub fits: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    Weapon(WeaponDraft),
    Apparel(ApparelDraft),
    Consumable(ConsumableDraft),
    Ammo(AmmoDraft),
    Gear,
    /// The perks it needs.
    Module(Vec<(i64, i64)>),
    WeaponMod(ModDraft),
    ApparelMod(ModDraft),
}

/// An item being written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDraft {
    /// None: a new one.
    pub id: Option<i64>,
    pub name: String,
    pub weight: i64,
    pub cost: i64,
    /// Mods have none.
    pub rarity: i64,
    /// What it does: a weapon's special rules, a consumable's effects, what a
    /// mod changes.
    pub text: Vec<String>,
    /// Only the GM hands it out: it isn't in the players' lists, and stores
    /// don't get it by a roll.
    pub secret: bool,
    /// The only campaign it's in, a `parties.id` (8.17.0).
    #[serde(default)]
    pub party: Option<String>,
    pub what: What,
}

impl ItemDraft {
    /// The start of a new one.
    pub fn blank(kind: ItemKind) -> ItemDraft {
        let what = match kind {
            ItemKind::Weapon => What::Weapon(WeaponDraft { skill: fallout_core::Skill::SmallGuns.id(), damage: 3, damage_type: "Ph".into(), range: "C".into(), ..Default::default() }),
            ItemKind::Apparel => What::Apparel(ApparelDraft { class: 1, ..Default::default() }),
            ItemKind::Consumable => What::Consumable(ConsumableDraft { class: 1, duration: "0".into(), ..Default::default() }),
            ItemKind::Ammo => What::Ammo(AmmoDraft { found: "1".into(), instead_of: Vec::new() }),
            ItemKind::Gear => What::Gear,
            ItemKind::Module => What::Module(Vec::new()),
            ItemKind::WeaponMod => What::WeaponMod(ModDraft { slot: 1, ..Default::default() }),
            ItemKind::ApparelMod => What::ApparelMod(ModDraft { slot: 1, ..Default::default() }),
        };
        ItemDraft { id: None, name: String::new(), weight: 0, cost: 0, rarity: 0, text: Vec::new(), secret: !kind.is_mod(), party: None, what }
    }

    /// A new one that starts as this one is.
    pub fn copy(mut self) -> ItemDraft {
        self.id = None;
        self.name.push_str(" (copy)");
        self.secret = !self.kind().is_mod();
        self.party = None;
        self
    }

    pub fn kind(&self) -> ItemKind {
        match self.what {
            What::Weapon(_) => ItemKind::Weapon,
            What::Apparel(_) => ItemKind::Apparel,
            What::Consumable(_) => ItemKind::Consumable,
            What::Ammo(_) => ItemKind::Ammo,
            What::Gear => ItemKind::Gear,
            What::Module(_) => ItemKind::Module,
            What::WeaponMod(_) => ItemKind::WeaponMod,
            What::ApparelMod(_) => ItemKind::ApparelMod,
        }
    }

    /// Why it can't be saved.
    pub fn problem(&self) -> Option<String> {
        if self.name.trim().is_empty() {
            return Some("give it a name".into());
        }
        if self.name.chars().count() > 120 {
            return Some("its name is too long".into());
        }
        // (some of the books' robot armor weighs less than nothing)
        if !self.kind().is_mod() && self.cost < 0 {
            return Some("its cost can't be below 0".into());
        }
        match &self.what {
            What::Weapon(w) if fallout_core::Skill::from_id(w.skill).is_none() => Some("choose the skill it uses".into()),
            What::Weapon(w) if w.damage < 0 || w.rate < 0 => Some("its damage and fire rate can't be below 0".into()),
            What::Weapon(w) if !["C", "M", "L", "X", "R"].contains(&w.range.as_str()) => Some("choose its range".into()),
            What::Ammo(a) if fallout_core::parse_quantity(&a.found).is_none() => Some("how much is found is a number or dice, such as 6+3CD".into()),
            _ => None,
        }
    }
}

/// A line in the list of items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemLine {
    pub id: i64,
    pub name: String,
    /// One of the GM's own.
    pub own: bool,
}

/// A mod, as a choice for an item's slots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModPart {
    pub id: i64,
    pub name: String,
    pub slot: i64,
    /// What it does.
    pub text: String,
    /// The skills (weapons) or types (apparel) of what it goes on.
    pub goes_on: Vec<i64>,
}

/// What the parts of an item are chosen from, as (id, name).
#[derive(Debug, Clone, Default)]
pub struct ItemParts {
    pub effects: Vec<(i64, String)>,
    pub qualities: Vec<(i64, String)>,
    pub weapon_slots: Vec<(i64, String)>,
    pub apparel_slots: Vec<(i64, String)>,
    pub apparel_types: Vec<(i64, String)>,
    pub consumable_types: Vec<(i64, String)>,
    pub locations: Vec<(i64, String)>,
    pub addictions: Vec<(i64, String)>,
    pub perks: Vec<(i64, String)>,
    pub weapon_mods: Vec<ModPart>,
    pub apparel_mods: Vec<ModPart>,
}

/// A value for a column.
enum Set {
    N(i64),
    Maybe(Option<i64>),
    T(String),
}

type Tx<'a> = sqlx::Transaction<'a, sqlx::Sqlite>;

fn list(text: &[String]) -> String {
    serde_json::to_string(&text.iter().map(|t| t.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>()).unwrap_or_else(|_| "[]".into())
}

/// An id no book's item can have. (Within what a web page's numbers can hold.)
pub(crate) fn own_id() -> i64 {
    -((uuid::Uuid::now_v7().as_u128() & ((1 << 52) - 1)) as i64) - 1
}

async fn put(tx: &mut Tx<'_>, table: &str, id: i64, new: bool, set: Vec<(&str, Set)>) -> Result<(), DbError> {
    let sql = if new {
        let names: Vec<_> = set.iter().map(|(c, _)| *c).collect();
        let marks: Vec<_> = (0..set.len()).map(|i| format!("?{}", i + 2)).collect();
        format!("INSERT INTO {table} (id, {}) VALUES (?1, {})", names.join(", "), marks.join(", "))
    } else {
        let sets: Vec<_> = set.iter().enumerate().map(|(i, (c, _))| format!("{c} = ?{}", i + 2)).collect();
        format!("UPDATE {table} SET {} WHERE id = ?1", sets.join(", "))
    };
    let mut q = sqlx::query(&sql).bind(id);
    for (_, value) in set {
        q = match value {
            Set::N(n) => q.bind(n),
            Set::Maybe(n) => q.bind(n),
            Set::T(t) => q.bind(t),
        };
    }
    q.execute(&mut **tx).await?;
    Ok(())
}

/// The rows of a table that link an item to others: these instead of the ones
/// it had.
async fn link(tx: &mut Tx<'_>, table: &str, owner: &str, id: i64, columns: [&str; 2], rows: &[(i64, Option<i64>)]) -> Result<(), DbError> {
    sqlx::query(&format!("DELETE FROM {table} WHERE {owner} = ?1")).bind(id).execute(&mut **tx).await?;
    let mut seen = HashSet::new();
    for (to, value) in rows.iter().filter(|(to, _)| seen.insert(*to)) {
        if columns[1].is_empty() {
            sqlx::query(&format!("INSERT INTO {table} ({owner}, {}) VALUES (?1, ?2)", columns[0])).bind(id).bind(*to).execute(&mut **tx).await?;
        } else {
            sqlx::query(&format!("INSERT INTO {table} ({owner}, {}, {}) VALUES (?1, ?2, ?3)", columns[0], columns[1]))
                .bind(id)
                .bind(*to)
                .bind(*value)
                .execute(&mut **tx)
                .await?;
        }
    }
    Ok(())
}

fn plain(ids: &[i64]) -> Vec<(i64, Option<i64>)> {
    ids.iter().map(|i| (*i, None)).collect()
}

fn ranked(perks: &[(i64, i64)]) -> Vec<(i64, Option<i64>)> {
    perks.iter().map(|(p, r)| (*p, Some(*r))).collect()
}

fn number(r: &sqlx::sqlite::SqliteRow, column: &str) -> Result<i64, DbError> {
    Ok(r.try_get::<Option<i64>, _>(column)?.unwrap_or(0))
}

fn words(r: &sqlx::sqlite::SqliteRow, column: &str) -> Result<String, DbError> {
    Ok(r.try_get::<Option<String>, _>(column)?.unwrap_or_default().trim().to_string())
}

/// The rows a link table has for one item.
macro_rules! linked {
    ($db:expr, $sql:expr, $id:expr) => {
        sqlx::query($sql)
            .bind($id)
            .fetch_all($db.pool())
            .await?
            .iter()
            .map(|r| Ok((number(r, "a")?, r.try_get::<Option<i64>, _>("b")?)))
            .collect::<Result<Vec<_>, DbError>>()?
    };
}

impl Db {
    /// Every item of a kind, by name.
    pub async fn item_lines(&self, kind: ItemKind) -> Result<Vec<ItemLine>, DbError> {
        let own = if kind.is_mod() { "id < 0".to_string() } else { format!("sourcebook_id = {CUSTOM_BOOK}") };
        let rows = sqlx::query(&format!("SELECT id, name, COALESCE({own}, 0) AS own FROM {} ORDER BY name COLLATE NOCASE, id", kind.table())).fetch_all(self.pool()).await?;
        rows.iter().map(|r| Ok(ItemLine { id: r.try_get("id")?, name: words(r, "name")?, own: number(r, "own")? != 0 })).collect()
    }

    pub async fn item_parts(&self) -> Result<ItemParts, DbError> {
        let named = |sql: &'static str| async move {
            let rows = sqlx::query(sql).fetch_all(self.pool()).await?;
            rows.iter().map(|r| Ok((r.try_get("id")?, words(r, "name")?))).collect::<Result<Vec<(i64, String)>, DbError>>()
        };
        let mods = |what: &'static str| async move {
            let numbers = if what == "apparel" { "phys_dr, enrg_dr, rads_dr, health" } else { "0 AS phys_dr, 0 AS enrg_dr, 0 AS rads_dr, 0 AS health" };
            let items = if what == "apparel" { "apparel" } else { "weapons" };
            let mut on: HashMap<i64, Vec<i64>> = HashMap::new();
            for r in &sqlx::query(&format!("SELECT DISTINCT a.mod_id AS a, i.type AS b FROM {what}_mod_available a JOIN {items} i ON i.id = a.{what}_id")).fetch_all(self.pool()).await? {
                on.entry(number(r, "a")?).or_default().push(number(r, "b")?);
            }
            let rows = sqlx::query(&format!("SELECT id, name, slot, effects, {numbers} FROM {what}_mods ORDER BY name COLLATE NOCASE, id")).fetch_all(self.pool()).await?;
            rows.iter()
                .map(|r| {
                    let id: i64 = r.try_get("id")?;
                    let mut text = Vec::new();
                    for (column, says) in [("phys_dr", "physical DR"), ("enrg_dr", "energy DR"), ("rads_dr", "radiation DR"), ("health", "health")] {
                        let n = number(r, column)?;
                        if n != 0 {
                            text.push(format!("{n:+} {says}"));
                        }
                    }
                    text.extend(parse_string_list(&words(r, "effects")?));
                    Ok(ModPart { id, name: words(r, "name")?, slot: number(r, "slot")?, text: text.join(", "), goes_on: on.remove(&id).unwrap_or_default() })
                })
                .collect::<Result<Vec<_>, DbError>>()
        };
        Ok(ItemParts {
            effects: named("SELECT id, name FROM dam_effects ORDER BY name").await?,
            qualities: named("SELECT id, name FROM qualities ORDER BY name").await?,
            weapon_slots: named("SELECT id, name FROM weapon_slots ORDER BY id").await?,
            apparel_slots: named("SELECT id, name FROM apparel_slots ORDER BY id").await?,
            apparel_types: named("SELECT id, name FROM apparel_types ORDER BY id").await?,
            consumable_types: named("SELECT id, name FROM consumable_types ORDER BY id").await?,
            locations: named("SELECT id, name FROM body_locations ORDER BY id").await?,
            addictions: named("SELECT id, name FROM addiction_types ORDER BY name").await?,
            perks: named("SELECT id, name FROM perks ORDER BY name COLLATE NOCASE").await?,
            weapon_mods: mods("weapon").await?,
            apparel_mods: mods("apparel").await?,
        })
    }

    /// The items only the GM hands out: (table, id).
    pub async fn secret_items(&self) -> Result<HashSet<(String, i64)>, DbError> {
        let rows = sqlx::query("SELECT kind, item_id FROM own_items WHERE secret <> 0").fetch_all(self.pool()).await?;
        rows.iter().map(|r| Ok((r.try_get("kind")?, r.try_get("item_id")?))).collect()
    }

    /// The items of one campaign only: (table, id) and its party.
    pub async fn items_of_one_party(&self) -> Result<HashMap<(String, i64), String>, DbError> {
        let rows = sqlx::query("SELECT kind, item_id, party_id FROM own_items WHERE party_id IS NOT NULL").fetch_all(self.pool()).await?;
        rows.iter().map(|r| Ok(((r.try_get("kind")?, r.try_get("item_id")?), r.try_get("party_id")?))).collect()
    }

    /// An item as it is, to change or to copy.
    pub async fn item_draft(&self, kind: ItemKind, id: i64) -> Result<ItemDraft, DbError> {
        let table = kind.table();
        let gone = || DbError::Invalid("it's gone".into());
        let r = sqlx::query(&format!("SELECT * FROM {table} WHERE id = ?1")).bind(id).fetch_optional(self.pool()).await?.ok_or_else(gone)?;
        let text = match kind {
            ItemKind::Ammo | ItemKind::WeaponMod | ItemKind::ApparelMod => "effects",
            _ => "eff",
        };
        // what's listed, and the slots of the mods that go on it
        let ids = |rows: Vec<(i64, Option<i64>)>| {
            let mut ids: Vec<i64> = rows.into_iter().map(|(a, _)| a).filter(|a| *a != 0).collect();
            ids.sort_unstable();
            ids.dedup();
            ids
        };
        let what = match kind {
            ItemKind::Weapon => {
                let ammo: Option<i64> = r.try_get("ammo")?;
                let shots = match ammo {
                    None => Shots::Nothing,
                    Some(a) => {
                        let name: Option<Option<String>> = sqlx::query_scalar("SELECT name FROM ammo WHERE id = ?1").bind(a).fetch_optional(self.pool()).await?;
                        if name.flatten().is_some_and(|n| n.trim() == words(&r, "name").unwrap_or_default()) { Shots::Itself } else { Shots::Ammo(a) }
                    }
                };
                What::Weapon(WeaponDraft {
                    skill: number(&r, "type")?,
                    damage: words(&r, "dam")?.parse().unwrap_or(0),
                    damage_type: words(&r, "dtype")?,
                    rate: number(&r, "rate")?,
                    range: Some(words(&r, "range")?).filter(|x| !x.is_empty()).unwrap_or_else(|| "C".into()),
                    shots,
                    effects: linked!(self, "SELECT effect_id AS a, effect_val AS b FROM weapon_effects WHERE weapon_id = ?1 ORDER BY id", id),
                    qualities: linked!(self, "SELECT qual_id AS a, qual_val AS b FROM weapon_quals WHERE weapon_id = ?1 ORDER BY id", id),
                    slots: ids(linked!(
                        self,
                        "SELECT slot_id AS a, NULL AS b FROM weapon_slot_available WHERE weapon_id = ?1 \
                         UNION SELECT m.slot, NULL FROM weapon_mod_available a JOIN weapon_mods m ON m.id = a.mod_id WHERE a.weapon_id = ?1",
                        id
                    )),
                    mods: ids(linked!(self, "SELECT mod_id AS a, NULL AS b FROM weapon_mod_available WHERE weapon_id = ?1", id)),
                })
            }
            ItemKind::Apparel => What::Apparel(ApparelDraft {
                class: number(&r, "type")?,
                dog: number(&r, "dog")? != 0,
                physical: number(&r, "phys_dr")?,
                energy: number(&r, "enrg_dr")?,
                radiation: number(&r, "rads_dr")?,
                health: number(&r, "base_health")?,
                frame: number(&r, "is_frame")? != 0,
                covers: ids(linked!(self, "SELECT location_id AS a, NULL AS b FROM apparel_covers WHERE apparel_id = ?1", id)),
                slots: ids(linked!(
                    self,
                    "SELECT slot_id AS a, NULL AS b FROM apparel_slot_available WHERE apparel_id = ?1 \
                     UNION SELECT m.slot, NULL FROM apparel_mod_available a JOIN apparel_mods m ON m.id = a.mod_id WHERE a.apparel_id = ?1",
                    id
                )),
                mods: ids(linked!(self, "SELECT mod_id AS a, NULL AS b FROM apparel_mod_available WHERE apparel_id = ?1", id)),
            }),
            ItemKind::Consumable => What::Consumable(ConsumableDraft {
                class: number(&r, "type")?,
                heals: number(&r, "heals")?,
                rads: number(&r, "rads")?,
                duration: Some(words(&r, "duration")?).filter(|d| !d.is_empty()).unwrap_or_else(|| "0".into()),
                addiction: number(&r, "addiction")?,
                addiction_type: r.try_get("addiction_type")?,
                teaches: sqlx::query_scalar("SELECT perk_id FROM publication_perks WHERE consumable_id = ?1").bind(id).fetch_optional(self.pool()).await?,
            }),
            ItemKind::Ammo => What::Ammo(AmmoDraft {
                found: Some(words(&r, "roll_quantity")?).filter(|q| !q.is_empty()).unwrap_or_else(|| "1".into()),
                instead_of: ids(linked!(self, "SELECT base AS a, NULL AS b FROM ammo_variants WHERE variant = ?1", id)),
            }),
            ItemKind::Gear => What::Gear,
            ItemKind::Module => {
                let perks = linked!(self, "SELECT perk_id AS a, rank AS b FROM robot_module_perks WHERE robot_module_id = ?1 ORDER BY id", id);
                What::Module(perks.into_iter().map(|(p, r)| (p, r.unwrap_or(1))).collect())
            }
            ItemKind::WeaponMod => {
                let perks = linked!(self, "SELECT perk_id AS a, rank AS b FROM weapon_mod_perks WHERE mod_id = ?1 ORDER BY id", id);
                What::WeaponMod(ModDraft {
                    slot: number(&r, "slot")?,
                    prefix: words(&r, "prefix")?,
                    perks: perks.into_iter().map(|(p, r)| (p, r.unwrap_or(1))).collect(),
                    fits: ids(linked!(self, "SELECT weapon_id AS a, NULL AS b FROM weapon_mod_available WHERE mod_id = ?1", id)),
                    ..Default::default()
                })
            }
            ItemKind::ApparelMod => {
                let perks = linked!(self, "SELECT perk_id AS a, rank AS b FROM apparel_mod_perks WHERE mod_id = ?1 ORDER BY id", id);
                What::ApparelMod(ModDraft {
                    slot: number(&r, "slot")?,
                    prefix: String::new(),
                    physical: number(&r, "phys_dr")?,
                    energy: number(&r, "enrg_dr")?,
                    radiation: number(&r, "rads_dr")?,
                    health: number(&r, "health")?,
                    skill: r.try_get("skill")?,
                    perks: perks.into_iter().map(|(p, r)| (p, r.unwrap_or(1))).collect(),
                    fits: ids(linked!(self, "SELECT apparel_id AS a, NULL AS b FROM apparel_mod_available WHERE mod_id = ?1", id)),
                })
            }
        };
        let own = sqlx::query("SELECT secret, party_id FROM own_items WHERE kind = ?1 AND item_id = ?2").bind(table).bind(id).fetch_optional(self.pool()).await?;
        let (secret, party) = match &own {
            Some(o) => (number(o, "secret")? != 0, o.try_get("party_id")?),
            None => (false, None),
        };
        Ok(ItemDraft {
            id: Some(id),
            name: words(&r, "name")?,
            weight: number(&r, "wgt")?,
            cost: number(&r, "cost")?,
            rarity: if kind.is_mod() { 0 } else { number(&r, "rarity")? },
            text: parse_string_list(&words(&r, text)?).iter().map(|t| fallout_core::fix_newlines(t)).collect(),
            secret,
            party,
            what,
        })
    }

    /// One of the GM's own, which can be changed.
    pub(crate) async fn is_own(&self, kind: ItemKind, id: i64) -> Result<bool, DbError> {
        if kind.is_mod() {
            return Ok(id < 0);
        }
        let book: Option<Option<i64>> = sqlx::query_scalar(&format!("SELECT sourcebook_id FROM {} WHERE id = ?1", kind.table())).bind(id).fetch_optional(self.pool()).await?;
        Ok(book.flatten() == Some(CUSTOM_BOOK))
    }

    pub(crate) async fn has_item(&self, kind: ItemKind, id: i64) -> Result<bool, DbError> {
        let there: Option<i64> = sqlx::query_scalar(&format!("SELECT id FROM {} WHERE id = ?1", kind.table())).bind(id).fetch_optional(self.pool()).await?;
        Ok(there.is_some())
    }

    /// Saves one of the GM's own; the books' stay as they are. Returns its id.
    /// (One that a player asked for has its id before it's here.)
    pub async fn save_item(&self, d: &ItemDraft) -> Result<i64, DbError> {
        let bad = |why: &str| DbError::Invalid(why.to_string());
        if let Some(why) = d.problem() {
            return Err(DbError::Invalid(why));
        }
        let (kind, name) = (d.kind(), d.name.trim().to_string());
        let table = kind.table();
        // things are found by name in places (what an NPC drops, thrown weapons)
        let taken = |table: &'static str| {
            let name = name.clone();
            async move { sqlx::query_scalar::<_, i64>(&format!("SELECT id FROM {table} WHERE TRIM(name) = ?1 COLLATE NOCASE")).bind(name).fetch_all(self.pool()).await }
        };
        let others: Vec<i64> = taken(table).await?.into_iter().filter(|i| Some(*i) != d.id).collect();
        // (many mods share a name)
        let same: Option<Option<String>> = sqlx::query_scalar(&format!("SELECT name FROM {table} WHERE id = ?1")).bind(d.id.unwrap_or(0)).fetch_optional(self.pool()).await?;
        let renamed = same.flatten().is_none_or(|n| n.trim() != name);
        if !kind.is_mod() && renamed && !others.is_empty() {
            return Err(DbError::Invalid(format!("there already is something called {name}: give it another name")));
        }
        let new = match d.id {
            Some(id) => id < 0 && !self.has_item(kind, id).await?,
            None => true,
        };
        let id = match d.id {
            Some(id) if new => id,
            Some(id) if !self.is_own(kind, id).await? => return Err(bad("a book's item can't be changed: start from it instead")),
            Some(id) => id,
            None => own_id(),
        };
        // a thrown weapon's ammunition: the one it has, if it's the GM's own
        let mut own_ammo: Option<i64> = None;
        let mut gives_up = None;
        if let What::Weapon(w) = &d.what {
            if !new {
                own_ammo = sqlx::query_scalar("SELECT a.id FROM ammo a JOIN weapons w ON w.ammo = a.id AND w.name = a.name WHERE w.id = ?1 AND a.sourcebook_id = ?2")
                    .bind(id)
                    .bind(CUSTOM_BOOK)
                    .fetch_optional(self.pool())
                    .await?;
            }
            if w.shots == Shots::Itself {
                if taken("ammo").await?.iter().any(|a| Some(*a) != own_ammo) {
                    return Err(DbError::Invalid(format!("there already is ammunition called {name}: give it another name")));
                }
            } else {
                gives_up = own_ammo;
            }
        }
        if let Some(a) = gives_up {
            if let Some(who) = self.item_used(ItemKind::Ammo, a, Some(id)).await? {
                return Err(DbError::Invalid(format!("it has to stay its own ammunition: {who}")));
            }
        }

        let mut tx = self.pool().begin().await?;
        write(&mut tx, d, id, new, own_ammo).await?;
        if let Some(a) = gives_up {
            wipe(&mut tx, ItemKind::Ammo, a).await?;
        }
        tx.commit().await?;
        Ok(id)
    }

    /// Who or what has an item, in words. `but`: a weapon that doesn't count.
    async fn item_used(&self, kind: ItemKind, id: i64, but: Option<i64>) -> Result<Option<String>, DbError> {
        let have: &[&str] = match kind {
            ItemKind::Weapon => &[
                "SELECT character_id FROM character_weapons WHERE weapon_id = ?1",
                "SELECT character_id FROM character_carried_weapon_mods WHERE weapon_id = ?1",
            ],
            ItemKind::Apparel => &[
                "SELECT character_id FROM character_apparel WHERE apparel_id = ?1",
                "SELECT character_id FROM character_carried_apparel_mods WHERE apparel_id = ?1",
            ],
            ItemKind::Consumable => &[
                "SELECT character_id FROM character_consumables WHERE consumable_id = ?1",
                "SELECT character_id FROM character_addictions WHERE consumable_id = ?1",
            ],
            ItemKind::Ammo => &["SELECT character_id FROM character_ammo WHERE ammo_id = ?1", "SELECT character_id FROM character_weapons WHERE ammo_id = ?1"],
            ItemKind::Gear => &["SELECT character_id FROM character_gear WHERE gear_id = ?1"],
            ItemKind::Module => &["SELECT character_id FROM character_robot_modules WHERE module_id = ?1"],
            ItemKind::WeaponMod => &[
                "SELECT character_id FROM character_carried_weapon_mods WHERE mod_id = ?1",
                "SELECT w.character_id FROM character_weapon_mods m JOIN character_weapons w ON w.id = m.character_weapon_id WHERE m.mod_id = ?1",
            ],
            ItemKind::ApparelMod => &[
                "SELECT character_id FROM character_carried_apparel_mods WHERE mod_id = ?1",
                "SELECT a.character_id FROM character_apparel_mods m JOIN character_apparel a ON a.id = m.character_apparel_id WHERE m.mod_id = ?1",
            ],
        };
        for sql in have {
            let who: Option<Option<String>> = sqlx::query_scalar(&format!("SELECT character_name FROM characters WHERE id IN ({sql}) LIMIT 1")).bind(id).fetch_optional(self.pool()).await?;
            if let Some(who) = who {
                return Ok(Some(format!("{} has it", who.unwrap_or_else(|| "a character".into()))));
            }
        }
        // (a list of ids; one of the GM's own is long enough to be found as text)
        let within = "instr(x.mods, ?2) > 0";
        let table = kind.table();
        // (a trunk is a store too)
        let stock = match kind {
            ItemKind::WeaponMod | ItemKind::ApparelMod => format!("((x.kind = ?1 AND x.item_id = ?2) OR {within})"),
            ItemKind::Weapon | ItemKind::Apparel => "((x.kind = ?1 AND x.item_id = ?2) OR (x.for_item = ?2 AND x.kind = CASE ?1 WHEN 'weapons' THEN 'weapon_mods' ELSE 'apparel_mods' END))".into(),
            _ => "(x.kind = ?1 AND x.item_id = ?2)".into(),
        };
        let rows = if kind.is_mod() { format!("((x.kind = ?1 AND x.item_id = ?2) OR {within})") } else { "(x.kind = ?1 AND x.item_id = ?2)".into() };
        for (sql, says) in [
            (format!("SELECT s.name FROM store_stock x JOIN stores s ON s.id = x.store_id WHERE {stock} LIMIT 1"), "it's in"),
            (format!("SELECT t.name FROM loot_rows x JOIN loot_tables t ON t.id = x.table_id WHERE {rows} LIMIT 1"), "it's on the loot table"),
        ] {
            let name: Option<Option<String>> = sqlx::query_scalar(&sql).bind(table).bind(id).fetch_optional(self.pool()).await?;
            if let Some(name) = name {
                return Ok(Some(format!("{says} {}", name.unwrap_or_default())));
            }
        }
        if kind == ItemKind::Ammo {
            let name: Option<Option<String>> = sqlx::query_scalar("SELECT name FROM weapons WHERE ammo = ?1 AND id <> ?2 LIMIT 1").bind(id).bind(but.unwrap_or(0)).fetch_optional(self.pool()).await?;
            if let Some(name) = name {
                return Ok(Some(format!("the {} uses it", name.unwrap_or_default())));
            }
        }
        let recipe: Option<i64> = sqlx::query_scalar("SELECT id FROM recipes WHERE kind = ?1 AND item_id = ?2 LIMIT 1").bind(table).bind(id).fetch_optional(self.pool()).await?;
        Ok(recipe.map(|_| "it has a recipe".into()))
    }

    /// Deletes one of the GM's own, when nobody has it.
    pub async fn delete_item(&self, kind: ItemKind, id: i64) -> Result<(), DbError> {
        if !self.is_own(kind, id).await? {
            return Err(DbError::Invalid("a book's item can't be deleted".into()));
        }
        if let Some(who) = self.item_used(kind, id, None).await? {
            return Err(DbError::Invalid(format!("it can't be deleted: {who}")));
        }
        let mut ammo: Option<i64> = None;
        if kind == ItemKind::Weapon {
            ammo = sqlx::query_scalar("SELECT a.id FROM ammo a JOIN weapons w ON w.ammo = a.id AND w.name = a.name WHERE w.id = ?1 AND a.sourcebook_id = ?2")
                .bind(id)
                .bind(CUSTOM_BOOK)
                .fetch_optional(self.pool())
                .await?;
            if let Some(a) = ammo {
                if let Some(who) = self.item_used(ItemKind::Ammo, a, Some(id)).await? {
                    return Err(DbError::Invalid(format!("it can't be deleted: {who}")));
                }
            }
        }
        let mut tx = self.pool().begin().await?;
        wipe(&mut tx, kind, id).await?;
        if let Some(a) = ammo {
            wipe(&mut tx, ItemKind::Ammo, a).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

/// The item and all its parts, over what was there. `own_ammo`: the thrown
/// weapon's own ammunition, if it has some.
pub(crate) async fn write(tx: &mut Tx<'_>, d: &ItemDraft, id: i64, new: bool, own_ammo: Option<i64>) -> Result<(), DbError> {
    let (kind, name) = (d.kind(), d.name.trim().to_string());
    let table = kind.table();
    let text = list(&d.text);
    let mut set = vec![("name", Set::T(name.clone())), ("wgt", Set::N(d.weight)), ("cost", Set::N(d.cost))];
    if !kind.is_mod() {
        set.push(("rarity", Set::N(d.rarity)));
        set.push(("sourcebook_id", Set::N(CUSTOM_BOOK)));
    }
    match &d.what {
        What::Weapon(w) => {
            let ammo = match w.shots {
                Shots::Nothing => None,
                Shots::Ammo(a) => Some(a),
                Shots::Itself => {
                    let row = own_ammo.unwrap_or_else(own_id);
                    let mut its = vec![("name", Set::T(name.clone())), ("wgt", Set::N(d.weight)), ("cost", Set::N(d.cost)), ("rarity", Set::N(d.rarity))];
                    if own_ammo.is_none() {
                        its.extend([("roll_quantity", Set::T("1".into())), ("sourcebook_id", Set::N(CUSTOM_BOOK)), ("effects", Set::T("[]".into()))]);
                    }
                    put(tx, "ammo", row, own_ammo.is_none(), its).await?;
                    mark(tx, "ammo", row, d.secret, d.party.as_deref()).await?;
                    Some(row)
                }
            };
            set.extend([
                ("type", Set::N(w.skill)),
                ("dam", Set::T(w.damage.to_string())),
                ("dtype", Set::T(w.damage_type.clone())),
                ("rate", Set::N(w.rate)),
                ("range", Set::T(w.range.clone())),
                ("ammo", Set::Maybe(ammo)),
                ("eff", Set::T(text)),
            ]);
            put(tx, table, id, new, set).await?;
            link(tx, "weapon_effects", "weapon_id", id, ["effect_id", "effect_val"], &w.effects).await?;
            link(tx, "weapon_quals", "weapon_id", id, ["qual_id", "qual_val"], &w.qualities).await?;
            link(tx, "weapon_slot_available", "weapon_id", id, ["slot_id", ""], &plain(&w.slots)).await?;
            link(tx, "weapon_mod_available", "weapon_id", id, ["mod_id", ""], &plain(&w.mods)).await?;
            // a mod of a slot it doesn't have would bring the slot back
            off_slots(tx, "weapon", id, &w.slots).await?;
        }
        What::Apparel(a) => {
            set.extend([
                ("type", Set::N(a.class)),
                ("dog", Set::N(a.dog.into())),
                ("phys_dr", Set::N(a.physical)),
                ("enrg_dr", Set::N(a.energy)),
                ("rads_dr", Set::N(a.radiation)),
                ("base_health", Set::N(a.health)),
                ("is_frame", Set::N(a.frame.into())),
                ("eff", Set::T(text)),
            ]);
            put(tx, table, id, new, set).await?;
            link(tx, "apparel_covers", "apparel_id", id, ["location_id", ""], &plain(&a.covers)).await?;
            link(tx, "apparel_slot_available", "apparel_id", id, ["slot_id", ""], &plain(&a.slots)).await?;
            link(tx, "apparel_mod_available", "apparel_id", id, ["mod_id", ""], &plain(&a.mods)).await?;
            off_slots(tx, "apparel", id, &a.slots).await?;
        }
        What::Consumable(c) => {
            set.extend([
                ("type", Set::N(c.class)),
                ("heals", Set::N(c.heals)),
                ("rads", Set::N(c.rads)),
                ("duration", Set::T(c.duration.clone())),
                ("addiction", Set::N(c.addiction)),
                ("addiction_type", Set::Maybe(c.addiction_type)),
                ("eff", Set::T(text)),
            ]);
            put(tx, table, id, new, set).await?;
            link(tx, "publication_perks", "consumable_id", id, ["perk_id", ""], &plain(&c.teaches.into_iter().collect::<Vec<_>>())).await?;
        }
        What::Ammo(a) => {
            set.extend([("roll_quantity", Set::T(a.found.trim().to_string())), ("effects", Set::T(text))]);
            put(tx, table, id, new, set).await?;
            // (what a pair of kinds changes besides stays with the pair)
            let had: Vec<i64> = sqlx::query_scalar("SELECT base FROM ammo_variants WHERE variant = ?1").bind(id).fetch_all(&mut **tx).await?;
            for base in had.iter().filter(|b| !a.instead_of.contains(b)) {
                sqlx::query("DELETE FROM ammo_variants WHERE variant = ?1 AND base = ?2").bind(id).bind(*base).execute(&mut **tx).await?;
            }
            for base in a.instead_of.iter().filter(|b| !had.contains(b) && **b != id) {
                sqlx::query("INSERT INTO ammo_variants (variant, base) VALUES (?1, ?2)").bind(id).bind(*base).execute(&mut **tx).await?;
            }
        }
        What::Gear => {
            set.push(("eff", Set::T(text)));
            put(tx, table, id, new, set).await?;
        }
        What::Module(perks) => {
            set.push(("eff", Set::T(text)));
            put(tx, table, id, new, set).await?;
            link(tx, "robot_module_perks", "robot_module_id", id, ["perk_id", "rank"], &ranked(perks)).await?;
        }
        What::WeaponMod(m) => {
            set.extend([("slot", Set::N(m.slot)), ("prefix", Set::T(m.prefix.trim().to_string())), ("effects", Set::T(text))]);
            put(tx, table, id, new, set).await?;
            link(tx, "weapon_mod_perks", "mod_id", id, ["perk_id", "rank"], &ranked(&m.perks)).await?;
            link(tx, "weapon_mod_available", "mod_id", id, ["weapon_id", ""], &plain(&m.fits)).await?;
        }
        What::ApparelMod(m) => {
            set.extend([
                ("slot", Set::N(m.slot)),
                ("phys_dr", Set::N(m.physical)),
                ("enrg_dr", Set::N(m.energy)),
                ("rads_dr", Set::N(m.radiation)),
                ("health", Set::N(m.health)),
                ("skill", Set::Maybe(m.skill)),
                ("effects", Set::T(text)),
            ]);
            put(tx, table, id, new, set).await?;
            link(tx, "apparel_mod_perks", "mod_id", id, ["perk_id", "rank"], &ranked(&m.perks)).await?;
            link(tx, "apparel_mod_available", "mod_id", id, ["apparel_id", ""], &plain(&m.fits)).await?;
        }
    }
    mark(tx, table, id, d.secret && !kind.is_mod(), d.party.as_deref()).await?;
    Ok(())
}

async fn mark(tx: &mut Tx<'_>, table: &str, id: i64, secret: bool, party: Option<&str>) -> Result<(), DbError> {
    sqlx::query("INSERT INTO own_items (kind, item_id, secret, party_id) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (kind, item_id) DO UPDATE SET secret = ?3, party_id = ?4")
        .bind(table)
        .bind(id)
        .bind(i64::from(secret))
        .bind(party.map(str::to_string))
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Takes off the mods whose slot the item doesn't have.
async fn off_slots(tx: &mut Tx<'_>, what: &str, id: i64, slots: &[i64]) -> Result<(), DbError> {
    let slots: Vec<String> = slots.iter().map(i64::to_string).collect();
    sqlx::query(&format!(
        "DELETE FROM {what}_mod_available WHERE {what}_id = ?1 AND mod_id IN (SELECT id FROM {what}_mods WHERE slot IS NOT NULL AND slot NOT IN ({}))",
        slots.join(", ")
    ))
    .bind(id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// The item, and what belongs to it.
async fn wipe(tx: &mut Tx<'_>, kind: ItemKind, id: i64) -> Result<(), DbError> {
    let parts: &[(&str, &str)] = match kind {
        ItemKind::Weapon => &[("weapon_effects", "weapon_id"), ("weapon_quals", "weapon_id"), ("weapon_slot_available", "weapon_id"), ("weapon_mod_available", "weapon_id")],
        ItemKind::Apparel => &[("apparel_covers", "apparel_id"), ("apparel_slot_available", "apparel_id"), ("apparel_mod_available", "apparel_id")],
        ItemKind::Consumable => &[("publication_perks", "consumable_id")],
        ItemKind::Ammo => &[("ammo_variants", "variant"), ("ammo_variants", "base")],
        ItemKind::Gear => &[],
        ItemKind::Module => &[("robot_module_perks", "robot_module_id")],
        ItemKind::WeaponMod => &[("weapon_mod_perks", "mod_id"), ("weapon_mod_available", "mod_id")],
        ItemKind::ApparelMod => &[("apparel_mod_perks", "mod_id"), ("apparel_mod_available", "mod_id")],
    };
    for (table, column) in parts {
        sqlx::query(&format!("DELETE FROM {table} WHERE {column} = ?1")).bind(id).execute(&mut **tx).await?;
    }
    sqlx::query("DELETE FROM own_items WHERE kind = ?1 AND item_id = ?2").bind(kind.table()).bind(id).execute(&mut **tx).await?;
    sqlx::query(&format!("DELETE FROM {} WHERE id = ?1", kind.table())).bind(id).execute(&mut **tx).await?;
    Ok(())
}
