//! Consumables: their details, using one, and the effects that stay on a
//! character until ended (`character_effects`, migration 0005).

use std::collections::HashMap;

use fallout_core::perks::parse_string_list;
use fallout_core::{ConsumableInfo, NewEffect};
use sqlx::Row;

use crate::{Db, DbError};

/// An effect on a character, as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveEffect {
    pub id: i64,
    pub consumable_id: Option<i64>,
    pub name: String,
    pub effects: Vec<String>,
    /// Duration code as the consumable gave it (see `duration_label`).
    pub duration: String,
}

impl ActiveEffect {
    /// Without its id, as a character's record holds it.
    pub(crate) fn kept(self) -> NewEffect {
        NewEffect { consumable_id: self.consumable_id.unwrap_or(0), name: self.name, effects: self.effects, duration: self.duration }
    }
}

impl Db {
    /// Every consumable's healing, radiation, effects and duration.
    pub async fn load_consumables(&self) -> Result<HashMap<i64, ConsumableInfo>, DbError> {
        let rows = sqlx::query("SELECT id, name, heals, eff, rads, duration, addiction, p.perk_id FROM consumables c LEFT JOIN publication_perks p ON p.consumable_id = c.id")
            .fetch_all(&self.pool)
            .await?;
        let mut out = HashMap::new();
        for r in &rows {
            let id: i64 = r.try_get("id")?;
            out.insert(
                id,
                ConsumableInfo {
                    id,
                    name: r.try_get::<Option<String>, _>("name")?.unwrap_or_default(),
                    heals: r.try_get::<Option<i64>, _>("heals")?.unwrap_or(0),
                    rads: r.try_get::<Option<i64>, _>("rads")?.unwrap_or(0),
                    effects: parse_string_list(&r.try_get::<Option<String>, _>("eff")?.unwrap_or_default())
                        .into_iter()
                        .map(|e| fallout_core::fix_newlines(&e))
                        .collect(),
                    duration: r.try_get::<Option<String>, _>("duration")?.unwrap_or_default(),
                    addiction: r.try_get::<Option<i64>, _>("addiction")?.unwrap_or(0),
                    teaches: r.try_get("perk_id")?,
                },
            );
        }
        Ok(out)
    }

    pub async fn load_effects(&self, character_id: &str) -> Result<Vec<ActiveEffect>, DbError> {
        let rows = sqlx::query(
            "SELECT id, consumable_id, name, effects, duration FROM character_effects \
             WHERE character_id = ?1 ORDER BY id",
        )
        .bind(character_id)
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::new();
        for r in &rows {
            out.push(ActiveEffect {
                id: r.try_get("id")?,
                consumable_id: r.try_get("consumable_id")?,
                name: r.try_get::<Option<String>, _>("name")?.unwrap_or_default(),
                effects: parse_string_list(&r.try_get::<Option<String>, _>("effects")?.unwrap_or_default()),
                duration: r.try_get::<Option<String>, _>("duration")?.unwrap_or_default(),
            });
        }
        Ok(out)
    }

    /// Uses one of a consumable in one transaction: one fewer carried, the
    /// new health and radiation, and the lasting effect if there is one.
    /// Fails, changing nothing, when the character has none left.
    pub async fn use_consumable(
        &self,
        character_id: &str,
        consumable_id: i64,
        health: i64,
        rads: i64,
        lasting: Option<&NewEffect>,
    ) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        let have: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(quantity), 0) FROM character_consumables \
             WHERE character_id = ?1 AND consumable_id = ?2",
        )
        .bind(character_id)
        .bind(consumable_id)
        .fetch_one(&mut *tx)
        .await?;
        if have <= 0 {
            return Err(DbError::Invalid("there are none left to use".to_string()));
        }
        // one fewer in the first row that has any, so it keeps its place
        let row: i64 = sqlx::query_scalar(
            "SELECT id FROM character_consumables WHERE character_id = ?1 AND consumable_id = ?2 AND quantity > 0 ORDER BY id LIMIT 1",
        )
        .bind(character_id)
        .bind(consumable_id)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query("UPDATE character_consumables SET quantity = quantity - 1 WHERE id = ?1").bind(row).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM character_consumables WHERE id = ?1 AND quantity <= 0").bind(row).execute(&mut *tx).await?;
        sqlx::query("UPDATE characters SET current_health = ?1, rad_points = ?2 WHERE id = ?3")
            .bind(health)
            .bind(rads)
            .bind(character_id)
            .execute(&mut *tx)
            .await?;
        if let Some(effect) = lasting {
            let list = serde_json::to_string(&effect.effects).unwrap_or_else(|_| "[]".to_string());
            sqlx::query(
                "INSERT INTO character_effects (character_id, consumable_id, name, effects, duration) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .bind(character_id)
            .bind(effect.consumable_id)
            .bind(&effect.name)
            .bind(list)
            .bind(&effect.duration)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn end_effect(&self, character_id: &str, effect_id: i64) -> Result<(), DbError> {
        sqlx::query("DELETE FROM character_effects WHERE id = ?1 AND character_id = ?2")
            .bind(effect_id)
            .bind(character_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
