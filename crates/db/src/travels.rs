//! Journeys and camps (6.3.0), and which thirst rules a party plays with.

use fallout_core::camp::Camp;
use fallout_core::journey::Journey;
use serde::{de::DeserializeOwned, Serialize};
use sqlx::Row;

use crate::{Db, DbError};

/// One of the two, kept as json.
pub trait Travel: Serialize + DeserializeOwned {
    const KIND: &'static str;
}

impl Travel for Journey {
    const KIND: &'static str = "journey";
}

impl Travel for Camp {
    const KIND: &'static str = "camp";
}

impl Db {
    /// (id, journey or camp), the newest first.
    pub async fn travels<T: Travel>(&self, party_id: &str) -> Result<Vec<(String, T)>, DbError> {
        let rows = sqlx::query("SELECT id, state FROM travels WHERE party_id = ?1 AND kind = ?2 ORDER BY created DESC, id DESC").bind(party_id).bind(T::KIND).fetch_all(self.pool()).await?;
        rows.iter()
            .map(|r| {
                let state = serde_json::from_str(&r.try_get::<String, _>("state")?).map_err(|e| DbError::Invalid(format!("a {} can't be read: {e}", T::KIND)))?;
                Ok((r.try_get("id")?, state))
            })
            .collect()
    }

    pub async fn create_travel<T: Travel>(&self, party_id: &str, state: &T) -> Result<String, DbError> {
        let id = uuid::Uuid::now_v7().to_string();
        sqlx::query("INSERT INTO travels (id, party_id, kind, state) VALUES (?1, ?2, ?3, ?4)").bind(&id).bind(party_id).bind(T::KIND).bind(json(state)?).execute(self.pool()).await?;
        Ok(id)
    }

    pub async fn save_travel<T: Travel>(&self, id: &str, state: &T) -> Result<(), DbError> {
        sqlx::query("UPDATE travels SET state = ?2 WHERE id = ?1").bind(id).bind(json(state)?).execute(self.pool()).await?;
        Ok(())
    }

    pub async fn delete_travel(&self, id: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM travels WHERE id = ?1").bind(id).execute(self.pool()).await?;
        Ok(())
    }

    /// Whether a party plays with the optional thirst rules.
    pub async fn parched(&self, party_id: &str) -> Result<bool, DbError> {
        let on: Option<i64> = sqlx::query_scalar("SELECT parched FROM parties WHERE id = ?1").bind(party_id).fetch_optional(self.pool()).await?;
        Ok(on.unwrap_or(0) != 0)
    }

    pub async fn set_parched(&self, party_id: &str, on: bool) -> Result<(), DbError> {
        sqlx::query("UPDATE parties SET parched = ?1 WHERE id = ?2").bind(on).bind(party_id).execute(self.pool()).await?;
        Ok(())
    }
}

fn json<T: Serialize>(state: &T) -> Result<String, DbError> {
    serde_json::to_string(state).map_err(|e| DbError::Invalid(e.to_string()))
}
