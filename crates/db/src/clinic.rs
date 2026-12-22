//! Treatment in a medical store (6.4.0): what changes and what it costs, all
//! or nothing.

use crate::{Db, DbError, INJURY_COLUMNS};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Treatment {
    /// Their HP and rads afterwards.
    pub health: Option<i64>,
    pub rads: Option<i64>,
    /// An injury treated: its slot.
    pub injury: Option<usize>,
    /// The thirst state afterwards, for the glass of water.
    pub thirst: Option<i64>,
    /// The consumables whose addictions are gone.
    pub cured: Vec<i64>,
    pub caps: i64,
}

impl Db {
    /// `store`: whose till the caps go to.
    pub async fn treat(&self, id: &str, store: &str, t: &Treatment) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        let paid = sqlx::query("UPDATE characters SET caps = caps - ?1 WHERE id = ?2 AND COALESCE(caps, 0) >= ?1").bind(t.caps).bind(id).execute(&mut *tx).await?;
        if paid.rows_affected() == 0 && t.caps > 0 {
            return Err(DbError::Invalid("not enough caps".into()));
        }
        sqlx::query("UPDATE stores SET caps = caps + ?1, rev = rev + 1 WHERE id = ?2").bind(t.caps).bind(store).execute(&mut *tx).await?;
        for (column, value) in [("current_health", t.health), ("rad_points", t.rads), ("thirst", t.thirst)] {
            if let Some(v) = value {
                sqlx::query(&format!("UPDATE characters SET {column} = ?1 WHERE id = ?2")).bind(v).bind(id).execute(&mut *tx).await?;
            }
        }
        // no longer dehydrated, no more symptoms of it
        if t.thirst.is_some_and(|s| s < 3) {
            sqlx::query("UPDATE characters SET dehydration = 0 WHERE id = ?1").bind(id).execute(&mut *tx).await?;
        }
        if let Some(c) = t.injury.and_then(|i| INJURY_COLUMNS.get(i)) {
            sqlx::query(&format!("UPDATE characters SET {c} = MAX(0, COALESCE({c}, 0) - 1) WHERE id = ?1")).bind(id).execute(&mut *tx).await?;
        }
        for c in &t.cured {
            sqlx::query("DELETE FROM character_addictions WHERE character_id = ?1 AND consumable_id = ?2").bind(id).bind(c).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
