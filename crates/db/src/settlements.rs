//! Settlements (4.3.0). The stockpile is a store with the settlement's id,
//! left out of the storefronts, so things move between it and characters as
//! in a trade without caps.

use fallout_core::settlement::Settlement;
use fallout_core::store::{StoreKind, StoreSize};
use sqlx::Row;

use crate::{Db, DbError, Store};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettlementRecord {
    pub id: String,
    pub party_id: String,
    pub name: String,
    pub visible: bool,
    pub state: Settlement,
}

impl Db {
    pub async fn settlements(&self, party_id: &str) -> Result<Vec<SettlementRecord>, DbError> {
        let rows = sqlx::query("SELECT * FROM settlements WHERE party_id = ?1 ORDER BY name COLLATE NOCASE, created").bind(party_id).fetch_all(self.pool()).await?;
        rows.iter()
            .map(|r| {
                let name: String = r.try_get("name")?;
                Ok(SettlementRecord {
                    id: r.try_get("id")?,
                    party_id: r.try_get("party_id")?,
                    visible: r.try_get::<i64, _>("visible")? != 0,
                    state: serde_json::from_str(&r.try_get::<String, _>("state")?).map_err(|e| DbError::Invalid(format!("{name} can't be read: {e}")))?,
                    name,
                })
            })
            .collect()
    }

    /// A new one, with an empty stockpile.
    pub async fn create_settlement(&self, party_id: &str, name: &str, state: &Settlement) -> Result<SettlementRecord, DbError> {
        let record = SettlementRecord { id: uuid::Uuid::now_v7().to_string(), party_id: party_id.into(), name: name.into(), visible: true, state: state.clone() };
        self.save_settlement(&record).await?;
        let stock = Store { id: record.id.clone(), ..Store::new(party_id, name, StoreKind::General, StoreSize::Merchant) };
        self.save_store(&stock).await?;
        Ok(record)
    }

    pub async fn save_settlement(&self, s: &SettlementRecord) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_settlement_in(&mut tx, s).await?;
        tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn save_settlement_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, s: &SettlementRecord) -> Result<(), DbError> {
        let state = serde_json::to_string(&s.state).map_err(|e| DbError::Invalid(e.to_string()))?;
        sqlx::query(
            "INSERT INTO settlements (id, party_id, name, visible, state) VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (id) DO UPDATE SET name = ?3, visible = ?4, state = ?5",
        )
        .bind(&s.id)
        .bind(&s.party_id)
        .bind(&s.name)
        .bind(s.visible)
        .bind(state)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    /// Deletes it, stockpile and all.
    pub async fn delete_settlement(&self, id: &str) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        for table in ["settlements", "stores"] {
            sqlx::query(&format!("DELETE FROM {table} WHERE id = ?1")).bind(id).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// The best rank anyone in the party has of a perk; 0 for none.
    pub async fn party_perk_rank(&self, party_id: &str, perk: i64) -> Result<i32, DbError> {
        Ok(sqlx::query_scalar::<_, Option<i32>>(
            "SELECT MAX(p.rank) FROM character_perks p JOIN characters c ON c.id = p.character_id WHERE c.party_id = ?1 AND p.perk_id = ?2",
        )
        .bind(party_id)
        .bind(perk)
        .fetch_one(self.pool())
        .await?
        .unwrap_or(0))
    }

    /// Food and drink that's irradiated.
    pub async fn irradiated(&self) -> Result<std::collections::HashSet<i64>, DbError> {
        Ok(sqlx::query_scalar::<_, i64>("SELECT id FROM consumables WHERE COALESCE(rads, 0) > 0").fetch_all(self.pool()).await?.into_iter().collect())
    }
}
