//! A party's action points in the desktop app and on the web (8.10.0), both
//! used at once: like companions, what was done on the web is added here.

use std::collections::HashMap;

use crate::{Db, DbError};

/// (the players' pool, the GM's)
pub type Ap = (i64, i64);

/// The players' action point pool holds at most this many (Inspirational
/// adds one).
pub const PARTY_AP_MAX: i64 = 6;

/// `here`, with what was done on the web between `was` and `there`.
pub fn with_ap(here: Ap, was: Ap, there: Ap, max: i64) -> Ap {
    // (never less than one side has: what's over the maximum is the GM's say)
    let most = max.max(here.0).max(there.0);
    ((here.0 + there.0 - was.0).clamp(0, most), (here.1 + there.1 - was.1).max(0))
}

impl Db {
    /// The most the party's pool may hold.
    pub async fn party_ap_max(&self, party: &str) -> Result<i64, DbError> {
        use fallout_core::ids::perk;
        let mut most = PARTY_AP_MAX;
        for id in [perk::INSPIRATIONAL, perk::BEWARE_THE_MAN_HANDLER] {
            most += i64::from(self.party_perk_rank(party, id).await? > 0);
        }
        Ok(most)
    }

    /// By party, as both sides had them last.
    pub async fn agreed_ap(&self, host: &str) -> Result<HashMap<String, Ap>, DbError> {
        let rows: Vec<(String, i64, i64)> = sqlx::query_as("SELECT party_id, players, gm FROM web_ap WHERE host = ?1").bind(host).fetch_all(self.pool()).await?;
        Ok(rows.into_iter().map(|(id, players, gm)| (id, (players, gm))).collect())
    }

    /// The party isn't online there any more.
    pub async fn forget_ap(&self, party: &str, host: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM web_ap WHERE party_id = ?1 AND host = ?2").bind(party).bind(host).execute(self.pool()).await?;
        Ok(())
    }

    /// Notes what they are at `host`, and saves them as they became here, if
    /// they're still as they were: both or neither.
    pub async fn agree_ap(&self, party: &str, host: &str, agreed: Ap, now: Option<(Ap, Ap)>) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        sqlx::query("INSERT INTO web_ap (party_id, host, players, gm) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (party_id, host) DO UPDATE SET players = ?3, gm = ?4")
            .bind(party)
            .bind(host)
            .bind(agreed.0)
            .bind(agreed.1)
            .execute(&mut *tx)
            .await?;
        if let Some((was, now)) = now {
            let done = sqlx::query("UPDATE parties SET ap_players = ?1, ap_gm = ?2 WHERE id = ?3 AND COALESCE(ap_players, 0) = ?4 AND COALESCE(ap_gm, 0) = ?5")
                .bind(now.0)
                .bind(now.1)
                .bind(party)
                .bind(was.0)
                .bind(was.1)
                .execute(&mut *tx)
                .await?;
            if done.rows_affected() == 0 {
                return Err(DbError::Conflict);
            }
        }
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_count() {
        // one spent here, two gained there; the gm's the other way round
        assert_eq!(with_ap((2, 5), (3, 3), (5, 2), 6), (4, 4));
        // not over the most, nor below nothing
        assert_eq!(with_ap((6, 0), (5, 2), (6, 1), 6), (6, 0));
        // unless the gm has it so
        assert_eq!(with_ap((8, 0), (8, 0), (8, 1), 6), (8, 1));
    }
}
