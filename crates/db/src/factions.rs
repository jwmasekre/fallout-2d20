//! A party's standing with factions and places (4.4.0).

use fallout_core::faction::Faction;
use sqlx::Row;

use crate::{Db, DbError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactionRecord {
    pub id: String,
    pub party_id: String,
    pub name: String,
    pub visible: bool,
    pub state: Faction,
}

impl FactionRecord {
    pub fn new(party_id: &str, name: &str, state: Faction) -> FactionRecord {
        FactionRecord { id: uuid::Uuid::now_v7().to_string(), party_id: party_id.into(), name: name.into(), visible: true, state }
    }
}

impl Db {
    pub async fn factions(&self, party_id: &str) -> Result<Vec<FactionRecord>, DbError> {
        let rows = sqlx::query("SELECT * FROM factions WHERE party_id = ?1 ORDER BY name COLLATE NOCASE, created").bind(party_id).fetch_all(self.pool()).await?;
        rows.iter()
            .map(|r| {
                let name: String = r.try_get("name")?;
                Ok(FactionRecord {
                    id: r.try_get("id")?,
                    party_id: r.try_get("party_id")?,
                    visible: r.try_get::<i64, _>("visible")? != 0,
                    state: serde_json::from_str(&r.try_get::<String, _>("state")?).map_err(|e| DbError::Invalid(format!("{name} can't be read: {e}")))?,
                    name,
                })
            })
            .collect()
    }

    pub async fn save_faction(&self, f: &FactionRecord) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_faction_in(&mut tx, f).await?;
        tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn save_faction_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, f: &FactionRecord) -> Result<(), DbError> {
        let state = serde_json::to_string(&f.state).map_err(|e| DbError::Invalid(e.to_string()))?;
        sqlx::query(
            "INSERT INTO factions (id, party_id, name, visible, state) VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (id) DO UPDATE SET name = ?3, visible = ?4, state = ?5",
        )
        .bind(&f.id)
        .bind(&f.party_id)
        .bind(&f.name)
        .bind(f.visible)
        .bind(state)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    pub async fn delete_faction(&self, id: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM factions WHERE id = ?1").bind(id).execute(self.pool()).await?;
        Ok(())
    }
}
