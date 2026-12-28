//! What the web version's GM pages roll on (8.13.0) that players' browsers never
//! get: the GM's own loot tables, the encounter tables, and the books' places to
//! scavenge. It goes up by itself, as the codex does.

use fallout_core::custom_tables::CUSTOM;
use fallout_core::encounter_tables::EncounterTable;
use fallout_core::loot::LootTable;
use serde::{Deserialize, Serialize};

use crate::{Db, DbError, Location};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GmTables {
    /// The GM's own.
    pub loot: Vec<LootTable>,
    pub encounters: Vec<EncounterTable>,
    pub places: Vec<Location>,
}

impl Db {
    pub async fn gm_tables(&self) -> Result<GmTables, DbError> {
        let mut loot = self.loot_tables().await?;
        loot.retain(|t| t.sourcebook_id == CUSTOM);
        Ok(GmTables { loot, encounters: self.encounter_tables().await?, places: self.book_locations().await? })
    }
}
