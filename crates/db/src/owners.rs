//! Managing players and parties: rename, delete (characters move to the
//! default "no player" / "no party" row), and a party's sourcebooks.

use sqlx::Row;

use crate::catalog::NIL_ID;
use crate::{Db, DbError};

/// Why a name cannot be used, if it cannot.
pub fn name_problem(name: &str, taken: &[&str]) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some("the name cannot be empty".to_string());
    }
    if taken.iter().any(|t| t.trim().eq_ignore_ascii_case(name)) {
        return Some(format!("'{name}' is already used"));
    }
    None
}

impl Db {
    async fn names_in(&self, sql: &str, except: &str) -> Result<Vec<String>, DbError> {
        let rows = sqlx::query(sql).bind(except).fetch_all(&self.pool).await?;
        let mut names = Vec::new();
        for r in &rows {
            names.push(r.try_get::<Option<String>, _>("n")?.unwrap_or_default());
        }
        Ok(names)
    }

    async fn check_player_name(&self, name: &str, except: &str) -> Result<(), DbError> {
        let taken = self.names_in("SELECT username AS n FROM players WHERE id <> ?1", except).await?;
        let refs: Vec<&str> = taken.iter().map(String::as_str).collect();
        match name_problem(name, &refs) {
            Some(problem) => Err(DbError::Invalid(problem)),
            None => Ok(()),
        }
    }

    async fn check_party_name(&self, name: &str, except: &str) -> Result<(), DbError> {
        let taken = self.names_in("SELECT name AS n FROM parties WHERE id <> ?1", except).await?;
        let refs: Vec<&str> = taken.iter().map(String::as_str).collect();
        match name_problem(name, &refs) {
            Some(problem) => Err(DbError::Invalid(problem)),
            None => Ok(()),
        }
    }

    /// Adds a player after checking the name is not empty or taken.
    pub async fn add_player(&self, username: &str) -> Result<String, DbError> {
        self.check_player_name(username, "").await?;
        self.create_player(username).await
    }

    /// Adds a party after checking the name is not empty or taken.
    pub async fn add_party(&self, name: &str, sourcebook_ids: &[i64]) -> Result<String, DbError> {
        self.check_party_name(name, "").await?;
        self.create_party(name, sourcebook_ids).await
    }

    pub async fn rename_player(&self, id: &str, username: &str) -> Result<(), DbError> {
        if id == NIL_ID {
            return Err(DbError::Invalid("the default player cannot be renamed".to_string()));
        }
        self.check_player_name(username, id).await?;
        sqlx::query("UPDATE players SET username = ?1 WHERE id = ?2")
            .bind(username.trim())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn rename_party(&self, id: &str, name: &str) -> Result<(), DbError> {
        if id == NIL_ID {
            return Err(DbError::Invalid("the default party cannot be renamed".to_string()));
        }
        self.check_party_name(name, id).await?;
        sqlx::query("UPDATE parties SET name = ?1 WHERE id = ?2")
            .bind(name.trim())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Deletes a player; their characters move to "no player". Returns how
    /// many characters moved.
    pub async fn delete_player(&self, id: &str) -> Result<u64, DbError> {
        if id == NIL_ID {
            return Err(DbError::Invalid("the default player cannot be deleted".to_string()));
        }
        let mut tx = self.pool.begin().await?;
        let moved = sqlx::query("UPDATE characters SET player_id = ?1 WHERE player_id = ?2")
            .bind(NIL_ID)
            .bind(id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        let gone = sqlx::query("DELETE FROM players WHERE id = ?1").bind(id).execute(&mut *tx).await?;
        if gone.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("player {id}")));
        }
        tx.commit().await?;
        Ok(moved)
    }

    /// Deletes a party; its characters move to "no party". Returns how many
    /// characters moved.
    pub async fn delete_party(&self, id: &str) -> Result<u64, DbError> {
        if id == NIL_ID {
            return Err(DbError::Invalid("the default party cannot be deleted".to_string()));
        }
        let mut tx = self.pool.begin().await?;
        let moved = sqlx::query("UPDATE characters SET party_id = ?1 WHERE party_id = ?2")
            .bind(NIL_ID)
            .bind(id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        sqlx::query("UPDATE party_membership SET party_id = ?1 WHERE party_id = ?2")
            .bind(NIL_ID)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM party_sourcebooks WHERE party_id = ?1").bind(id).execute(&mut *tx).await?;
        let gone = sqlx::query("DELETE FROM parties WHERE id = ?1").bind(id).execute(&mut *tx).await?;
        if gone.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("party {id}")));
        }
        tx.commit().await?;
        Ok(moved)
    }

    /// The sourcebooks a party may use, in order.
    pub async fn party_sourcebooks(&self, id: &str) -> Result<Vec<i64>, DbError> {
        Ok(sqlx::query_scalar("SELECT sourcebook_id FROM party_sourcebooks WHERE party_id = ?1 ORDER BY sourcebook_id").bind(id).fetch_all(&self.pool).await?)
    }

    /// Replaces the sourcebooks a party may use.
    pub async fn set_party_sourcebooks(&self, id: &str, sourcebook_ids: &[i64]) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        let exists = sqlx::query("SELECT 1 AS one FROM parties WHERE id = ?1").bind(id).fetch_optional(&mut *tx).await?;
        if exists.is_none() {
            return Err(DbError::NotFound(format!("party {id}")));
        }
        sqlx::query("DELETE FROM party_sourcebooks WHERE party_id = ?1").bind(id).execute(&mut *tx).await?;
        for book in sourcebook_ids {
            sqlx::query("INSERT INTO party_sourcebooks (party_id, sourcebook_id) VALUES (?1, ?2)")
                .bind(id)
                .bind(*book)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

impl Db {
    /// The party's action point pools: (players' pool, GM's pool).
    pub async fn load_party_ap(&self, id: &str) -> Result<(i64, i64), DbError> {
        let row = sqlx::query("SELECT ap_players, ap_gm FROM parties WHERE id = ?1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| DbError::NotFound(format!("party {id}")))?;
        Ok((
            row.try_get::<Option<i64>, _>("ap_players")?.unwrap_or(0),
            row.try_get::<Option<i64>, _>("ap_gm")?.unwrap_or(0),
        ))
    }

    pub async fn set_party_ap(&self, id: &str, players: i64, gm: i64) -> Result<(), DbError> {
        let done = sqlx::query("UPDATE parties SET ap_players = ?1, ap_gm = ?2 WHERE id = ?3")
            .bind(players.max(0))
            .bind(gm.max(0))
            .bind(id)
            .execute(&self.pool)
            .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("party {id}")));
        }
        Ok(())
    }

    /// Adds (or with a negative amount, takes away) XP and caps for several
    /// characters at once, never going below zero. One transaction.
    pub async fn award(&self, character_ids: &[String], xp: i64, caps: i64) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        for id in character_ids {
            sqlx::query(
                "UPDATE characters SET xp = MAX(0, COALESCE(xp, 0) + ?1), \
                 caps = MAX(0, COALESCE(caps, 0) + ?2) WHERE id = ?3",
            )
            .bind(xp)
            .bind(caps)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_must_be_new_and_not_empty() {
        assert!(name_problem("  ", &[]).is_some());
        assert!(name_problem("Josh", &["josh"]).is_some());
        assert!(name_problem(" josh ", &["Josh "]).is_some());
        assert_eq!(name_problem("Wanda", &["josh"]), None);
    }
}
