//! Giving found loot to a character (3.4.0): everything in one transaction,
//! added to what they have.

use sqlx::Row;

use crate::records::{ModKind, StackKind};
use crate::{Db, DbError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gift {
    Stack(StackKind, i64, u32),
    Weapon { id: i64, mods: Vec<i64> },
    /// Only when they have none (thrown weapons: the number is their ammo).
    WeaponOnce(i64),
    Apparel(i64),
    /// A piece with mods on it.
    ModdedApparel { id: i64, mods: Vec<i64> },
    Module(i64),
    /// A loose mod made for this weapon or piece of apparel.
    Mod { kind: ModKind, id: i64, for_item: i64 },
    Caps(u32),
    /// Common, uncommon or rare (0, 1, 2) junk.
    Junk(usize, u32),
    /// Junk of a kind that's known (5.3.0).
    Material(fallout_core::junk::Material, u32),
    Misc(String),
}

impl Db {
    pub async fn give(&self, id: &str, gifts: &[Gift]) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        Self::give_in(&mut tx, id, gifts).await?;
        tx.commit().await?;
        Ok(())
    }

    /// The same as part of something bigger.
    pub(crate) async fn give_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, id: &str, gifts: &[Gift]) -> Result<(), DbError> {
        let row = sqlx::query("SELECT misc FROM characters WHERE id = ?1")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or_else(|| DbError::NotFound(format!("character {id}")))?;
        let mut misc: Vec<String> =
            serde_json::from_str(&row.try_get::<Option<String>, _>("misc")?.unwrap_or_default()).unwrap_or_default();
        let had = misc.len();
        for gift in gifts {
            match gift {
                Gift::Stack(_, _, 0) => {}
                Gift::Stack(kind, item, quantity) => {
                    let (table, column) = kind.table();
                    let have: Option<i64> = sqlx::query_scalar(&format!(
                        "SELECT SUM(quantity) FROM {table} WHERE character_id = ?1 AND {column} = ?2"
                    ))
                    .bind(id)
                    .bind(item)
                    .fetch_one(&mut **tx)
                    .await?;
                    sqlx::query(&format!("DELETE FROM {table} WHERE character_id = ?1 AND {column} = ?2"))
                        .bind(id)
                        .bind(item)
                        .execute(&mut **tx)
                        .await?;
                    sqlx::query(&format!("INSERT INTO {table} ({column}, quantity, character_id) VALUES (?1, ?2, ?3)"))
                        .bind(item)
                        .bind(have.unwrap_or(0).max(0) + i64::from(*quantity))
                        .bind(id)
                        .execute(&mut **tx)
                        .await?;
                }
                Gift::Weapon { id: weapon, mods } => {
                    let done = sqlx::query("INSERT INTO character_weapons (weapon_id, character_id) VALUES (?1, ?2)")
                        .bind(weapon)
                        .bind(id)
                        .execute(&mut **tx)
                        .await?;
                    for m in mods {
                        sqlx::query("INSERT INTO character_weapon_mods (character_weapon_id, mod_id) VALUES (?1, ?2)")
                            .bind(done.last_insert_rowid())
                            .bind(m)
                            .execute(&mut **tx)
                            .await?;
                    }
                }
                Gift::WeaponOnce(weapon) => {
                    sqlx::query(
                        "INSERT INTO character_weapons (weapon_id, character_id) SELECT ?1, ?2 \
                         WHERE NOT EXISTS (SELECT 1 FROM character_weapons WHERE weapon_id = ?1 AND character_id = ?2)",
                    )
                    .bind(weapon)
                    .bind(id)
                    .execute(&mut **tx)
                    .await?;
                }
                Gift::Apparel(item) => {
                    sqlx::query("INSERT INTO character_apparel (apparel_id, character_id, equipped, legendary) VALUES (?1, ?2, 0, 0)")
                        .bind(item)
                        .bind(id)
                        .execute(&mut **tx)
                        .await?;
                }
                Gift::ModdedApparel { id: item, mods } => {
                    let done = sqlx::query("INSERT INTO character_apparel (apparel_id, character_id, equipped, legendary) VALUES (?1, ?2, 0, 0)")
                        .bind(item)
                        .bind(id)
                        .execute(&mut **tx)
                        .await?;
                    for m in mods {
                        sqlx::query("INSERT INTO character_apparel_mods (character_apparel_id, mod_id) VALUES (?1, ?2)")
                            .bind(done.last_insert_rowid())
                            .bind(m)
                            .execute(&mut **tx)
                            .await?;
                    }
                }
                Gift::Module(item) => {
                    sqlx::query("INSERT INTO character_robot_modules (module_id, character_id, equipped) VALUES (?1, ?2, 0)")
                        .bind(item)
                        .bind(id)
                        .execute(&mut **tx)
                        .await?;
                }
                Gift::Mod { kind, id: m, for_item } => Self::carry_mod(tx, *kind, id, *m, Some(*for_item)).await?,
                Gift::Caps(n) => {
                    sqlx::query("UPDATE characters SET caps = COALESCE(caps, 0) + ?1 WHERE id = ?2")
                        .bind(i64::from(*n))
                        .bind(id)
                        .execute(&mut **tx)
                        .await?;
                }
                Gift::Junk(slot, n) => {
                    let column = ["junk_c", "junk_u", "junk_r"]
                        .get(*slot)
                        .ok_or_else(|| DbError::Invalid(format!("no junk slot {slot}")))?;
                    sqlx::query(&format!("UPDATE characters SET {column} = COALESCE({column}, 0) + ?1 WHERE id = ?2"))
                        .bind(i64::from(*n))
                        .bind(id)
                        .execute(&mut **tx)
                        .await?;
                }
                Gift::Material(m, n) => Self::change_material(tx, id, *m, i64::from(*n)).await?,
                Gift::Misc(text) => misc.push(text.clone()),
            }
        }
        if misc.len() > had {
            sqlx::query("UPDATE characters SET misc = ?1 WHERE id = ?2")
                .bind(serde_json::to_string(&misc).unwrap_or_else(|_| "[]".to_string()))
                .bind(id)
                .execute(&mut **tx)
                .await?;
        }
        Ok(())
    }
}
