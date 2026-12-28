//! The game data by itself (8.0.0): the books' and the GM's own items, perks
//! and so on, as a database without anyone's characters or the GM's notes.
//! This is what goes to the web server, and from there to the players'
//! browsers.

use sqlx::Row;

use crate::{Db, DbError, NIL_ID};

/// What players may have. A table that is in neither list is a mistake that
/// `every_table_is_sorted` finds: a new one doesn't go out by itself.
pub const SENT: [&str; 64] = [
    "addiction_types", "ammo", "ammo_variants", "apparel", "apparel_covers", "apparel_mod_available", "apparel_mod_perks",
    "apparel_mods", "apparel_slot_available", "apparel_slots", "apparel_types", "armor_legendary", "background_ammo",
    "background_apparel", "background_consumables", "background_gear", "background_robot_modules", "background_weapons",
    "backgrounds", "body_locations", "character_types", "companion_perks", "consumable_types", "consumables",
    "creature_types", "dam_effects", "diseases", "gear", "house_rules", "loot_rows", "loot_tables", "origin_traits", "origins", "own_items", "page_refs", "perks",
    "publication_perks", "qualities", "recipe_ingredients", "recipe_materials", "recipe_perks", "recipes", "robot_module_perks", "robot_modules",
    "robot_parts", "skills", "sourcebooks", "special", "traits", "vehicle_mods", "vehicles", "weapon_effects",
    "weapon_legendary", "weapon_mod_available", "weapon_mod_perks", "weapon_mods", "weapon_quals", "weapon_slot_available",
    "weapon_slots", "weapons",
    // SQLite's and sqlx's own
    "_sqlx_migrations", "sqlite_sequence", "sqlite_stat1", "sqlite_stat4",
];

/// Characters, players and parties (which have their own way), and what only
/// the GM should see.
pub const KEPT: [&str; 76] = [
    "active_npc_character_skills", "active_npc_character_special", "active_npc_characters", "active_npc_creatures",
    "campaign_entries", "campaign_links", "campaign_log", "campaign_nodes", "campaigns", "character_addictions",
    "character_ammo", "character_apparel", "character_apparel_mods", "character_armor_legendary",
    "character_carried_apparel_mods", "character_carried_weapon_mods", "character_consumables", "character_diseases",
    "character_effects", "character_gear", "character_materials", "character_perk_choices", "character_perks",
    "character_powerarmor_frames", "character_powerarmor_piece_mods", "character_powerarmor_pieces",
    "character_reading", "character_recipes", "character_robot_modules", "character_skill_tags",
    "character_skilled_choices", "character_skills", "character_special", "character_special_boosts", "character_traits",
    "character_weapon_legendary", "character_weapon_mods", "character_weapons", "characters", "combat_combatants",
    "combat_encounters", "combat_ranges", "combat_zone_distances", "combat_zones", "encounter_decks", "encounter_rows",
    "encounter_tables", "encounters", "extended_test_attempts", "extended_test_characters", "extended_tests", "factions",
    "flagged_perks", "item_requests", "locations", "npc_character_skills", "npc_character_special",
    "npc_characters", "npc_creatures", "npc_reputation", "parties", "party_membership", "party_npcs", "party_sourcebooks",
    "party_vehicles", "players", "remote_links", "settlements", "store_stock", "stores", "travels",
    "web_ap", "web_companions", "web_fights", "web_places", "web_stores",
];

/// Rows of `SENT` that stay behind: the GM's own loot tables. (The books' are
/// needed to make a character.)
const NOT_THESE: [(&str, &str); 2] = [
    ("loot_rows", "table_id IN (SELECT id FROM loot_tables WHERE sourcebook_id = 2)"),
    ("loot_tables", "sourcebook_id = 2"),
];

/// What a GM's browser gets besides all of `SENT` (8.14.0): the codex, the
/// encounter tables and the books' places. The parties' own come by syncing.
const FOR_GM: [&str; 7] = ["encounter_rows", "encounter_tables", "locations", "npc_character_skills", "npc_character_special", "npc_characters", "npc_creatures"];
const NOT_FOR_GM: [(&str, &str); 1] = [("locations", "party_id IS NOT NULL")];

fn goes(table: &str, gm: bool) -> bool {
    SENT.contains(&table) || (gm && FOR_GM.contains(&table))
}

fn stays(gm: bool) -> &'static [(&'static str, &'static str)] {
    if gm { &NOT_FOR_GM } else { &NOT_THESE }
}

/// The rows nobody owns: "no player" and "no party".
const NOBODY: [&str; 2] = ["players", "parties"];

impl Db {
    /// The database's tables.
    pub async fn tables(&self) -> Result<Vec<String>, DbError> {
        Ok(sqlx::query_scalar("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name").fetch_all(self.pool()).await?)
    }

    /// Goes up with every row that's written. (Of one connection: only a browser
    /// has no more than that.)
    #[cfg(target_arch = "wasm32")]
    pub async fn total_changes(&self) -> Result<i64, DbError> {
        Ok(sqlx::query_scalar("SELECT total_changes()").fetch_one(self.pool()).await?)
    }

    /// How many updates it has had. Two programs have to agree on it before
    /// they exchange data.
    pub async fn version(&self) -> Result<i64, DbError> {
        Ok(sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations").fetch_one(self.pool()).await?)
    }

    /// Changes when the game data does: a fingerprint of the rows.
    pub async fn game_data_rev(&self) -> Result<String, DbError> {
        self.data_rev(false).await
    }

    /// The same for `gm_data`.
    pub async fn gm_data_rev(&self) -> Result<String, DbError> {
        self.data_rev(true).await
    }

    async fn data_rev(&self, gm: bool) -> Result<String, DbError> {
        let mut tables = self.tables().await?;
        tables.retain(|t| goes(t, gm) && !t.starts_with("sqlite_"));
        let mut all = String::new();
        for table in &tables {
            let columns: Vec<String> = sqlx::query(&format!("PRAGMA table_info(\"{table}\")"))
                .fetch_all(self.pool())
                .await?
                .iter()
                .map(|r| r.try_get::<String, _>("name"))
                .collect::<Result<_, _>>()?;
            // sqlx notes when and how long an update took
            let columns: Vec<String> = columns
                .into_iter()
                .filter(|c| table != "_sqlx_migrations" || c == "version" || c == "checksum")
                .map(|c| format!("quote(\"{c}\")"))
                .collect();
            let but = stays(gm).iter().find(|(t, _)| t == table).map(|(_, rows)| format!(" WHERE NOT ({rows})")).unwrap_or_default();
            let rows: Vec<String> = sqlx::query_scalar(&format!("SELECT {} AS line FROM \"{table}\"{but} ORDER BY line", columns.join(" || ',' || ")))
                .fetch_all(self.pool())
                .await?;
            all.push_str(&format!("\n{table}\n{}", rows.join("\n")));
        }
        Ok(crate::fingerprint_text(&all))
    }

    /// A player as another database has them (8.0.0).
    pub async fn put_player(&self, id: &str, name: &str) -> Result<(), DbError> {
        sqlx::query("INSERT INTO players (id, username) VALUES (?1, ?2) ON CONFLICT (id) DO UPDATE SET username = ?2")
            .bind(id)
            .bind(name)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// A party as another database has it. Its action points stay as they are.
    pub async fn put_party(&self, id: &str, name: &str, sourcebooks: &[i64], specific_junk: bool, parched: bool) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        sqlx::query(
            "INSERT INTO parties (id, name, specific_junk, parched) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (id) DO UPDATE SET name = ?2, specific_junk = ?3, parched = ?4",
        )
        .bind(id)
        .bind(name)
        .bind(specific_junk)
        .bind(parched)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM party_sourcebooks WHERE party_id = ?1").bind(id).execute(&mut *tx).await?;
        for book in sourcebooks {
            sqlx::query("INSERT INTO party_sourcebooks (party_id, sourcebook_id) SELECT ?1, id FROM sourcebooks WHERE id = ?2")
                .bind(id)
                .bind(*book)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// The game data as a database file. `scratch` is where to make it: a file
    /// that doesn't exist, and won't afterwards.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn game_data(&self, scratch: &std::path::Path) -> Result<Vec<u8>, DbError> {
        self.data(scratch, false).await
    }

    /// The same for a GM's browser (8.14.0): with the codex, the tables to roll
    /// on and the books' places. Never for players.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn gm_data(&self, scratch: &std::path::Path) -> Result<Vec<u8>, DbError> {
        self.data(scratch, true).await
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn data(&self, scratch: &std::path::Path, gm: bool) -> Result<Vec<u8>, DbError> {
        let made = async {
            self.copy_to(scratch).await?;
            strip(scratch, gm).await?;
            std::fs::read(scratch).map_err(|e| DbError::Invalid(format!("{}: {e}", scratch.display())))
        }
        .await;
        let _ = std::fs::remove_file(scratch);
        made
    }

    /// Takes over the game data in `file` (made by `game_data`), leaving
    /// everything else. All or nothing: refused when a character here has
    /// something the new data doesn't.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn take_game_data(&self, file: &std::path::Path) -> Result<(), DbError> {
        let mut tables = self.tables().await?;
        tables.retain(|t| SENT.contains(&t.as_str()) && !t.starts_with("sqlite_") && !t.starts_with('_'));
        // a connection of its own: these settings aren't for the others
        let own = sqlx::query("PRAGMA database_list").fetch_all(self.pool()).await?;
        let own: String = own.first().ok_or(DbError::Invalid("no database is open".into()))?.try_get("file")?;
        let options = sqlx::sqlite::SqliteConnectOptions::new().filename(own).foreign_keys(false);
        let mut conn = <sqlx::SqliteConnection as sqlx::Connection>::connect_with(&options).await?;
        let done = async {
            sqlx::query("ATTACH ?1 AS incoming").bind(file.to_string_lossy().into_owned()).execute(&mut conn).await?;
            sqlx::query("BEGIN IMMEDIATE").execute(&mut conn).await?;
            for table in &tables {
                sqlx::query(&format!("DELETE FROM main.\"{table}\"")).execute(&mut conn).await?;
                sqlx::query(&format!("INSERT INTO main.\"{table}\" SELECT * FROM incoming.\"{table}\"")).execute(&mut conn).await?;
            }
            let broken = sqlx::query("PRAGMA main.foreign_key_check").fetch_all(&mut conn).await?;
            if let Some(first) = broken.first() {
                let table: String = first.try_get("table")?;
                return Err(DbError::Invalid(format!(
                    "a character on the server has something your game no longer has ({table}): bring it back, or take it off the character first"
                )));
            }
            sqlx::query("COMMIT").execute(&mut conn).await?;
            Ok(())
        }
        .await;
        // closing it undoes what wasn't committed
        sqlx::Connection::close(conn).await?;
        done
    }
}

/// Empties every table that isn't on the list, and what's left in the file of
/// what they held.
#[cfg(not(target_arch = "wasm32"))]
async fn strip(file: &std::path::Path, gm: bool) -> Result<(), DbError> {
    use sqlx::Connection;
    let options = sqlx::sqlite::SqliteConnectOptions::new().filename(file).foreign_keys(false);
    let mut conn = sqlx::SqliteConnection::connect_with(&options).await?;
    let tables: Vec<String> =
        sqlx::query_scalar("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'").fetch_all(&mut conn).await?;
    for table in tables.iter().filter(|t| !goes(t, gm)) {
        let but = if NOBODY.contains(&table.as_str()) { format!(" WHERE id <> '{NIL_ID}'") } else { String::new() };
        sqlx::query(&format!("DELETE FROM \"{table}\"{but}")).execute(&mut conn).await?;
    }
    for (table, rows) in stays(gm) {
        sqlx::query(&format!("DELETE FROM \"{table}\" WHERE {rows}")).execute(&mut conn).await?;
    }
    sqlx::query("VACUUM").execute(&mut conn).await?;
    conn.close().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_both_sent_and_kept() {
        assert!(SENT.iter().all(|t| !KEPT.contains(t)));
        assert!(FOR_GM.iter().all(|t| KEPT.contains(t)));
    }
}
