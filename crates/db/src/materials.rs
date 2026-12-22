//! Specific junk (5.3.0): what part of a character's junk is known to be
//! something. The totals on the character count it too.

use fallout_core::junk::{generic, known, trim, Known, Material};
use sqlx::Row;

use crate::{Db, DbError};

type Tx<'a> = sqlx::Transaction<'a, sqlx::Sqlite>;

const COLUMNS: [&str; 3] = ["junk_c", "junk_u", "junk_r"];

fn column(slot: usize) -> Result<&'static str, DbError> {
    COLUMNS.get(slot).copied().ok_or_else(|| DbError::Invalid(format!("no junk slot {slot}")))
}

/// Which to use up first when only the rarity is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum First {
    Generic,
    /// Only what's known, with specific junk: generic junk can't be used until
    /// it's said what it is.
    Known,
}

impl Db {
    pub(crate) async fn materials_in(tx: &mut Tx<'_>, id: &str) -> Result<Known, DbError> {
        let rows = sqlx::query("SELECT material, quantity FROM character_materials WHERE character_id = ?1").bind(id).fetch_all(&mut **tx).await?;
        let mut out = Known::new();
        for r in &rows {
            // a newer version may know materials this one doesn't
            if let Some(m) = Material::named(&r.try_get::<String, _>("material")?) {
                out.insert(m, r.try_get::<i64, _>("quantity")?.max(0) as u32);
            }
        }
        out.retain(|_, n| *n > 0);
        Ok(out)
    }

    pub(crate) async fn save_materials(tx: &mut Tx<'_>, id: &str, k: &Known) -> Result<(), DbError> {
        sqlx::query("DELETE FROM character_materials WHERE character_id = ?1").bind(id).execute(&mut **tx).await?;
        for (m, n) in k.iter().filter(|(_, n)| **n > 0) {
            sqlx::query("INSERT INTO character_materials (character_id, material, quantity) VALUES (?1, ?2, ?3)")
                .bind(id)
                .bind(m.name())
                .bind(i64::from(*n))
                .execute(&mut **tx)
                .await?;
        }
        Ok(())
    }

    async fn junk_in(tx: &mut Tx<'_>, id: &str) -> Result<([i64; 3], bool), DbError> {
        let r = sqlx::query(
            "SELECT COALESCE(junk_c, 0) AS c, COALESCE(junk_u, 0) AS u, COALESCE(junk_r, 0) AS r, \
             COALESCE((SELECT specific_junk FROM parties p WHERE p.id = characters.party_id), 0) AS specific \
             FROM characters WHERE id = ?1",
        )
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| DbError::NotFound(format!("character {id}")))?;
        Ok(([r.try_get("c")?, r.try_get("u")?, r.try_get("r")?], r.try_get::<i64, _>("specific")? != 0))
    }

    async fn write_total(tx: &mut Tx<'_>, id: &str, slot: usize, value: i64) -> Result<(), DbError> {
        sqlx::query(&format!("UPDATE characters SET {} = ?1 WHERE id = ?2", column(slot)?)).bind(value.max(0)).bind(id).execute(&mut **tx).await?;
        Ok(())
    }

    /// Takes junk of a rarity, whichever it is.
    pub(crate) async fn take_junk(tx: &mut Tx<'_>, id: &str, slot: usize, n: u32, first: First) -> Result<(), DbError> {
        column(slot)?;
        let (totals, specific) = Self::junk_in(tx, id).await?;
        let mut k = Self::materials_in(tx, id).await?;
        let spare = generic(&totals, &k, slot);
        if totals[slot] < i64::from(n) {
            return Err(DbError::Invalid("not enough materials".into()));
        }
        let from_known = if specific && first == First::Known {
            if known(&k, slot) < n {
                return Err(DbError::Invalid("not enough materials: say what their generic junk is first".into()));
            }
            n
        } else {
            n.saturating_sub(spare)
        };
        if from_known > 0 {
            trim(&mut k, slot, from_known);
            Self::save_materials(tx, id, &k).await?;
        }
        Self::write_total(tx, id, slot, totals[slot] - i64::from(n)).await
    }

    /// Adds (or takes) a specific material; the total goes with it.
    pub(crate) async fn change_material(tx: &mut Tx<'_>, id: &str, m: Material, by: i64) -> Result<(), DbError> {
        let (totals, _) = Self::junk_in(tx, id).await?;
        let mut k = Self::materials_in(tx, id).await?;
        let have = i64::from(k.get(&m).copied().unwrap_or(0));
        if have + by < 0 {
            return Err(DbError::Invalid(format!("not enough {}", m.name())));
        }
        k.insert(m, (have + by).min(i64::from(u32::MAX)) as u32);
        Self::save_materials(tx, id, &k).await?;
        Self::write_total(tx, id, m.rarity(), totals[m.rarity()] + by).await
    }

    /// Sets one junk total: slot 0, 1 or 2 (common, uncommon, rare). Below
    /// what's known, that shrinks too.
    pub async fn set_junk(&self, id: &str, slot: usize, value: i64) -> Result<(), DbError> {
        column(slot)?;
        let mut tx = self.pool.begin().await?;
        Self::junk_in(&mut tx, id).await?;
        let mut k = Self::materials_in(&mut tx, id).await?;
        let over = i64::from(known(&k, slot)) - value.max(0);
        if over > 0 {
            trim(&mut k, slot, over as u32);
            Self::save_materials(&mut tx, id, &k).await?;
        }
        Self::write_total(&mut tx, id, slot, value).await?;
        tx.commit().await?;
        Ok(())
    }

    /// One more or less of a specific material.
    pub async fn add_material(&self, id: &str, m: Material, by: i64) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        Self::change_material(&mut tx, id, m, by).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Says what some of the generic junk is. The totals stay.
    pub async fn identify_junk(&self, id: &str, what: &Known) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        let (totals, _) = Self::junk_in(&mut tx, id).await?;
        let mut k = Self::materials_in(&mut tx, id).await?;
        for slot in 0..3 {
            if known(what, slot) > generic(&totals, &k, slot) {
                return Err(DbError::Invalid("they don't have that much generic junk any more".into()));
            }
        }
        for (m, n) in what {
            *k.entry(*m).or_insert(0) += n;
        }
        Self::save_materials(&mut tx, id, &k).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Breaks a junk item from their other things (misc) down.
    pub async fn salvage_junk_item(&self, id: &str, item: &str, into: &Known) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        let misc: Option<Option<String>> = sqlx::query_scalar("SELECT misc FROM characters WHERE id = ?1").bind(id).fetch_optional(&mut *tx).await?;
        let misc: Vec<String> = serde_json::from_str(&misc.flatten().unwrap_or_default()).unwrap_or_default();
        let left = fallout_core::crafting::take_misc(&misc, item, 1).ok_or_else(|| DbError::Invalid(format!("they don't have a {item} any more")))?;
        sqlx::query("UPDATE characters SET misc = ?1 WHERE id = ?2")
            .bind(serde_json::to_string(&left).unwrap_or_else(|_| "[]".into()))
            .bind(id)
            .execute(&mut *tx)
            .await?;
        for (m, n) in into {
            Self::change_material(&mut tx, id, *m, i64::from(*n)).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    // -------------------------------------------------------- the party's

    pub async fn specific_junk(&self, party_id: &str) -> Result<bool, DbError> {
        let on: Option<i64> = sqlx::query_scalar("SELECT specific_junk FROM parties WHERE id = ?1").bind(party_id).fetch_optional(&self.pool).await?;
        Ok(on.unwrap_or(0) != 0)
    }

    pub async fn set_specific_junk(&self, party_id: &str, on: bool) -> Result<(), DbError> {
        sqlx::query("UPDATE parties SET specific_junk = ?1 WHERE id = ?2").bind(on).bind(party_id).execute(&self.pool).await?;
        Ok(())
    }
}
