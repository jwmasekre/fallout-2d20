//! Random encounter tables (4.1.0) and each party's encounter deck.

use fallout_core::encounter_tables::{EncounterRow, EncounterTable, Group};
use fallout_core::custom_tables::{CATEGORY, CUSTOM, SORT};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{Db, DbError};

#[derive(Serialize, Deserialize)]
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
                d20s: r.try_get::<String, _>("dice")?.trim_end_matches("d20").parse().unwrap_or(1),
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

    /// Saves one of the GM's own tables, new or changed; never a book's.
    pub async fn save_encounter_table(&self, t: &EncounterTable) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        let done = sqlx::query(
            "INSERT INTO encounter_tables (id, name, category, sourcebook_id, dice, note, sort) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT (id) DO UPDATE SET name = ?2, dice = ?5, note = ?6 WHERE sourcebook_id = ?4",
        )
        .bind(&t.id)
        .bind(t.name.trim())
        .bind(CATEGORY)
        .bind(CUSTOM)
        .bind(format!("{}d20", t.d20s.max(1)))
        .bind(t.note.trim())
        .bind(SORT)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::Invalid("a book's table can't be changed: copy it first".into()));
        }
        sqlx::query("DELETE FROM encounter_rows WHERE table_id = ?1").bind(&t.id).execute(&mut *tx).await?;
        for r in &t.rows {
            let who: Vec<GroupJson> = r.who.iter().map(|g| GroupJson { npcs: g.npcs.clone(), count: g.count.clone(), friendly: g.friendly }).collect();
            sqlx::query("INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)")
                .bind(&t.id)
                .bind(r.low)
                .bind(r.high)
                .bind(r.title.trim())
                .bind(r.text.trim())
                .bind(serde_json::to_string(&who).map_err(|e| DbError::Invalid(e.to_string()))?)
                .bind(&r.target)
                .bind(r.times.max(1))
                .bind(r.repeats)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Deletes one of the GM's own, unless another table still leads to it.
    pub async fn delete_encounter_table(&self, id: &str) -> Result<(), DbError> {
        let used: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT t.name FROM encounter_rows r JOIN encounter_tables t ON t.id = r.table_id WHERE r.target = ?1 AND r.table_id <> ?1",
        )
        .bind(id)
        .fetch_all(self.pool())
        .await?;
        if !used.is_empty() {
            return Err(DbError::Invalid(format!("not deleted: {} leads to it", used.join(", "))));
        }
        self.drop_encounter_table(id).await
    }

    pub(crate) async fn drop_encounter_table(&self, id: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM encounter_rows WHERE table_id = (SELECT id FROM encounter_tables WHERE id = ?1 AND sourcebook_id = ?2)").bind(id).bind(CUSTOM).execute(self.pool()).await?;
        sqlx::query("DELETE FROM encounter_tables WHERE id = ?1 AND sourcebook_id = ?2").bind(id).bind(CUSTOM).execute(self.pool()).await?;
        Ok(())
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
