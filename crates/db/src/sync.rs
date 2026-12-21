//! Syncing characters with a hosted game (2.6.0): whole-character copies in
//! the character file format, fingerprints to notice changes, and the
//! client's links from a local copy to the host's.

use sqlx::Row;

use crate::{export_character, import_character, name_problem, Db, DbError};
use fallout_core::CharacterRecord;

/// The character as sent over the network: the character file format,
/// without player or party (each side keeps its own).
pub fn sync_text(r: &CharacterRecord) -> String {
    export_character(r, "", "")
}

/// A character received over the network, given the id and owners it has
/// on this side.
pub fn record_from_sync(text: &str, id: &str, player_id: &str, party_id: &str) -> Result<CharacterRecord, DbError> {
    let mut r = import_character(text)?;
    r.id = id.to_string();
    r.player_id = player_id.to_string();
    r.party_id = party_id.to_string();
    Ok(r)
}

/// A fingerprint of everything the character file holds (FNV-1a, as hex):
/// equal fingerprints, same character.
pub fn fingerprint(r: &CharacterRecord) -> String {
    fingerprint_text(&sync_text(r))
}

pub fn fingerprint_text(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteLink {
    pub character_id: String,
    pub host: String,
    pub remote_party_id: String,
    pub remote_party: String,
    pub remote_player_id: String,
    pub remote_rev: String,
    pub synced_hash: String,
    pub offer_pending: bool,
}

impl Db {
    pub async fn remote_links(&self) -> Result<Vec<RemoteLink>, DbError> {
        let rows = sqlx::query("SELECT * FROM remote_links ORDER BY host, remote_party").fetch_all(self.pool()).await?;
        let mut out = Vec::new();
        for r in rows {
            out.push(RemoteLink {
                character_id: r.try_get("character_id")?,
                host: r.try_get("host")?,
                remote_party_id: r.try_get("remote_party_id")?,
                remote_party: r.try_get("remote_party")?,
                remote_player_id: r.try_get("remote_player_id")?,
                remote_rev: r.try_get("remote_rev")?,
                synced_hash: r.try_get("synced_hash")?,
                offer_pending: r.try_get::<i64, _>("offer_pending")? != 0,
            });
        }
        Ok(out)
    }

    pub async fn remote_link(&self, character_id: &str) -> Result<Option<RemoteLink>, DbError> {
        Ok(self.remote_links().await?.into_iter().find(|l| l.character_id == character_id))
    }

    pub async fn save_remote_link(&self, l: &RemoteLink) -> Result<(), DbError> {
        sqlx::query(
            "INSERT INTO remote_links (character_id, host, remote_party_id, remote_party, remote_player_id, remote_rev, \
             synced_hash, offer_pending) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
             ON CONFLICT (character_id) DO UPDATE SET host = ?2, remote_party_id = ?3, remote_party = ?4, \
             remote_player_id = ?5, remote_rev = ?6, synced_hash = ?7, offer_pending = ?8",
        )
        .bind(&l.character_id)
        .bind(&l.host)
        .bind(&l.remote_party_id)
        .bind(&l.remote_party)
        .bind(&l.remote_player_id)
        .bind(&l.remote_rev)
        .bind(&l.synced_hash)
        .bind(l.offer_pending as i64)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn remove_remote_link(&self, character_id: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM remote_links WHERE character_id = ?1").bind(character_id).execute(self.pool()).await?;
        Ok(())
    }

    /// A local player and party to file mirrored characters under, by name
    /// (made when missing). Returns (player id, party id).
    pub async fn local_owner(&self, player: &str, party: &str) -> Result<(String, String), DbError> {
        let player_id: Option<String> = sqlx::query_scalar("SELECT id FROM players WHERE username = ?1 COLLATE NOCASE")
            .bind(player.trim())
            .fetch_optional(self.pool())
            .await?;
        let player_id = match player_id {
            Some(id) => id,
            None => {
                let name = if name_problem(player, &[]).is_some() { "remote player" } else { player };
                self.add_player(name).await?
            }
        };
        let party_id: Option<String> = sqlx::query_scalar("SELECT id FROM parties WHERE name = ?1 COLLATE NOCASE")
            .bind(party.trim())
            .fetch_optional(self.pool())
            .await?;
        let party_id = match party_id {
            Some(id) => id,
            None => {
                let books: Vec<i64> = sqlx::query_scalar("SELECT id FROM sourcebooks").fetch_all(self.pool()).await?;
                let name = if name_problem(party, &[]).is_some() { "remote party" } else { party };
                self.add_party(name, &books).await?
            }
        };
        Ok((player_id, party_id))
    }
}
