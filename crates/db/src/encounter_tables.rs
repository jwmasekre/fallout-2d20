//! Random encounter tables (4.1.0) and each party's encounter deck.

use fallout_core::encounter_tables::{EncounterRow, EncounterTable, Group};
use serde::Deserialize;
use sqlx::Row;

use crate::{Db, DbError};

#[derive(Deserialize)]
struct GroupJson {
    npcs: Vec<(String, String)>,
    count: String,
    friendly: bool,
}

impl Db {
    /// Every table with its rows, in the order they're listed.
    pub async fn encounter_tables(&self) -> Result<Vec<EncounterTable>, DbError> {
        let mut tables: Vec<EncounterTable> = Vec::new();
        for r in &sqlx::query("SELECT * FROM encounter_tables ORDER BY sort, name").fetch_all(self.pool()).await? {
            tables.push(EncounterTable {
                id: r.try_get("id")?,
                name: r.try_get("name")?,
                category: r.try_get("category")?,
                sourcebook_id: r.try_get("sourcebook_id")?,
                page: r.try_get("page")?,
                deck: r.try_get::<String, _>("dice")? == "deck",
                note: r.try_get("note")?,
                rows: Vec::new(),
            });
        }
        for r in &sqlx::query("SELECT * FROM encounter_rows ORDER BY low, id").fetch_all(self.pool()).await? {
            let id: String = r.try_get("table_id")?;
            let Some(t) = tables.iter_mut().find(|t| t.id == id) else { continue };
            let who: Vec<GroupJson> = serde_json::from_str(&r.try_get::<String, _>("who")?)
                .map_err(|e| DbError::Invalid(format!("an encounter in {id} can't be read: {e}")))?;
            t.rows.push(EncounterRow {
                low: r.try_get::<i64, _>("low")?.max(0) as u32,
                high: r.try_get::<i64, _>("high")?.max(0) as u32,
                title: r.try_get("title")?,
                text: r.try_get("text")?,
                who: who.into_iter().map(|g| Group { npcs: g.npcs, count: g.count, friendly: g.friendly }).collect(),
                target: r.try_get("target")?,
                times: r.try_get::<i64, _>("times")?.max(1) as u32,
                repeats: r.try_get::<i64, _>("repeats")? != 0,
            });
        }
        Ok(tables)
    }

    /// The cards out of a party's encounter deck, in the order they went.
    pub async fn deck_out(&self, party_id: &str) -> Result<Vec<u32>, DbError> {
        let text: Option<String> =
            sqlx::query_scalar("SELECT \"out\" FROM encounter_decks WHERE party_id = ?1").bind(party_id).fetch_optional(self.pool()).await?;
        Ok(text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
    }

    pub async fn set_deck_out(&self, party_id: &str, out: &[u32]) -> Result<(), DbError> {
        let text = serde_json::to_string(out).unwrap_or_else(|_| "[]".into());
        sqlx::query(
            "INSERT INTO encounter_decks (party_id, \"out\") VALUES (?1, ?2) ON CONFLICT (party_id) DO UPDATE SET \"out\" = excluded.\"out\"",
        )
        .bind(party_id)
        .bind(text)
        .execute(self.pool())
        .await?;
        Ok(())
    }
}
