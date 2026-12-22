//! Vehicles (5.1.0): the books' and the player's own.

use fallout_core::vehicle::Vehicle;
use sqlx::Row;

use crate::{Db, DbError, CUSTOM_BOOK};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VehicleRecord {
    pub id: String,
    pub sourcebook_id: i64,
    pub sourcebook: String,
    pub page: Option<i64>,
    pub vehicle: Vehicle,
}

impl VehicleRecord {
    /// A new one of the player's own.
    pub fn custom(vehicle: Vehicle) -> VehicleRecord {
        VehicleRecord { id: uuid::Uuid::now_v7().to_string(), sourcebook_id: CUSTOM_BOOK, sourcebook: "Custom".into(), page: None, vehicle }
    }

    pub fn is_custom(&self) -> bool {
        self.sourcebook_id == CUSTOM_BOOK
    }
}

impl Db {
    pub async fn vehicles(&self) -> Result<Vec<VehicleRecord>, DbError> {
        let rows = sqlx::query(
            "SELECT v.*, s.name AS book FROM vehicles v JOIN sourcebooks s ON s.id = v.sourcebook_id \
             ORDER BY v.sourcebook_id = 2, v.sort, v.name COLLATE NOCASE",
        )
        .fetch_all(self.pool())
        .await?;
        rows.iter()
            .map(|r| {
                let name: String = r.try_get("name")?;
                Ok(VehicleRecord {
                    id: r.try_get("id")?,
                    sourcebook_id: r.try_get("sourcebook_id")?,
                    sourcebook: r.try_get("book")?,
                    page: r.try_get("page")?,
                    vehicle: serde_json::from_str(&r.try_get::<String, _>("data")?).map_err(|e| DbError::Invalid(format!("{name} can't be read: {e}")))?,
                })
            })
            .collect()
    }

    /// Saves one of the player's own; the books' stay as they are.
    pub async fn save_vehicle(&self, v: &VehicleRecord) -> Result<(), DbError> {
        if let Some(why) = v.vehicle.problem() {
            return Err(DbError::Invalid(why));
        }
        let data = serde_json::to_string(&v.vehicle).map_err(|e| DbError::Invalid(e.to_string()))?;
        let done = sqlx::query(
            "INSERT INTO vehicles (id, sourcebook_id, name, data) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (id) DO UPDATE SET name = ?3, data = ?4 WHERE sourcebook_id = ?2",
        )
        .bind(&v.id)
        .bind(CUSTOM_BOOK)
        .bind(v.vehicle.name.trim())
        .bind(data)
        .execute(self.pool())
        .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::Invalid("a book's vehicle can't be changed: copy it".into()));
        }
        Ok(())
    }

    pub async fn delete_vehicle(&self, id: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM vehicles WHERE id = ?1 AND sourcebook_id = ?2").bind(id).bind(CUSTOM_BOOK).execute(self.pool()).await?;
        Ok(())
    }
}
