//! `fallout_db` - SQLite access for the character creator.
//!
//! * [`migrate`] brings an existing `fallout_2d20.db` up to the current schema
//! * [`Db`] opens a connection pool (foreign keys on) and loads data as
//!   `fallout_core` types
//!
//! Queries are runtime-checked (`sqlx::query`, not `query!`), so the crate
//! builds without a `DATABASE_URL`.

// the character export is one large `json!` literal
#![recursion_limit = "256"]

// sqlx itself doesn't run in a browser
#[cfg(target_arch = "wasm32")]
extern crate fallout_sqlx_web as sqlx;

mod campaigns;
mod compare;
pub mod background;
pub mod company;
pub mod casting;
mod catalog;
mod clinic;
mod conditions;
mod effects;
mod encounter_tables;
mod encounters;
mod extended_tests;
pub mod fight;
pub mod finds;
mod owners;
mod own_items;
mod npc_changes;
mod table_changes;
mod gm_changes;
mod item_changes;
mod item_requests;
mod error;
mod crafting;
mod game_data;
mod gifts;
mod stores;
mod pieces;
pub mod settle;
mod web_ap;
mod web_companions;
mod web_fights;
mod web_owners;
mod web_places;
mod web_campaigns;
mod web_road;
mod web_stores;
mod web_tables;
mod house_rules;
mod page_refs;
mod locations;
mod factions;
mod settlements;
mod materials;
mod migrate;
mod npc_edit;
mod npc_templates;
mod npcs;
mod party_npcs;
pub mod items;
pub mod level;
pub mod making;
pub mod play;
mod robots;
pub mod scavenge;
pub mod rows;
mod records;
mod transfer;
mod travels;
mod repo;
mod sync;
mod vehicles;

pub use compare::Change;
pub use factions::FactionRecord;
pub use vehicles::{PartyVehicle, VehicleMod, VehicleRecord};
pub use settlements::SettlementRecord;
pub use locations::{copy_location, outer_first, Location, LootLine, Lying, Problem, Resident};
pub use catalog::{
    new_id, AcceptStep, AmmoDetail, ApparelModDetail, BackgroundExtras, BackgroundRow, BackgroundStep, ItemDetails, ItemNames, Legendary, ModDetail, OriginRow, OriginStep, PartyRow, PerkStep, PlayerRow, SkillRow, SkillStep, SourcebookRow,
    SpecialRow, SpecialStep, TraitRow, WeaponAmmo, WeaponDetail, NIL_ID,
};
pub use conditions::{addictions_by_type, AddictionType, Conditions, Disease};
pub use robots::{parse_perks, RobotPart, RobotPlating};
pub use party_npcs::{DogArmor, NpcRole, PartyMember, PartyNpc, Reputation, DEFAULT_REPUTATION, REPUTATION_RANKS};
pub use npc_templates::{ability_text, legendary_text, LegendaryAbility, Promotion, Template};
pub use npc_edit::{export_npcs, parse_npc_file, skill_attribute, Budgets, Derived, NpcDraft, CUSTOM_BOOK, SPECIAL_NAMES};
pub use npcs::{damage_type_name, dr_cell, dr_text, LocationDr, NamedText, NpcAttack, NpcBlock, NpcKind, NpcStats, NpcSummary, IMMUNE, SKILL_COLUMNS};
pub use effects::ActiveEffect;
pub use error::DbError;
pub use page_refs::PageRefs;
pub use game_data::{KEPT, SENT};
pub use gifts::Gift;
pub use stores::{keeper_ref, quote, Deal, Store};
pub use web_ap::{with_ap, Ap, PARTY_AP_MAX};
pub use web_companions::{companion_from_text, companion_text, with_play, Fellow};
pub use web_campaigns::{campaign_from_text, campaign_text, with_pages};
pub use web_road::{car_from_text, car_text, trial_from_text, trial_text, trip_from_text, trip_text, with_attempts, with_effort, with_miles, with_repairs, with_rides, Car, OnTheRoad, Trial, Trip};
pub use web_places::{deck_from_text, deck_text, faction_from_text, faction_text, location_from_text, location_text, town_from_text, town_text, with_days, with_deeds, with_draws, with_news, with_searches, Deck, PlaceKind, Town};
pub use web_fights::{fight_from_text, fight_text, with_moves, CodexNpc, Fight};
pub use web_tables::GmTables;
pub use web_stores::{store_from_text, store_rev, store_text, with_trades};
pub use house_rules::{ExtraRule, HouseRule};
pub use web_owners::PartyCard;
pub use owners::name_problem;
pub use table_changes::{OwnTable, TableChange};
pub use gm_changes::{GmChange, GmStep, OwnModel, PartyRule};
pub use npc_changes::{npc_over, NpcChange};
pub use item_changes::{item_over, ItemChange};
pub use item_requests::{AskState, ItemAsk, ItemRequest};
pub use own_items::{AmmoDraft, ApparelDraft, ConsumableDraft, ItemDraft, ItemKind, ItemLine, ItemParts, ModDraft, ModPart, Shots, WeaponDraft, What};
pub use extended_tests::{Attempt, ExtendedTest, TestSkill};
pub use clinic::Treatment;
pub use encounters::{ties, group_of, turn_order, Combatant, Encounter, RangeMode, Ranges, Source, Zone};
pub use records::{titled, INJURY_COLUMNS, CharacterSummary, ModKind, StackKind, ModChange};
pub use transfer::{export_character, import_character, FORMAT_NAME};
#[cfg(not(target_arch = "wasm32"))]
pub use migrate::latest_version;
pub use migrate::{backup, migrate, needs_migration};
pub use repo::BackgroundItems;
pub use sync::{fingerprint, fingerprint_text, record_from_sync, sync_text, RemoteLink};

use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::SqlitePool;

/// A pool of connections to the game database.
#[derive(Clone)]
pub struct Db {
    pub(crate) pool: SqlitePool,
}

impl Db {
    /// Opens an existing database. Does not migrate; see [`Db::open_and_migrate`].
    pub async fn open(path: impl AsRef<Path>) -> Result<Db, DbError> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal);
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;
        Ok(Db { pool })
    }

    /// Applies any pending migrations, then opens the database.
    pub async fn open_and_migrate(path: impl AsRef<Path>) -> Result<Db, DbError> {
        migrate(path.as_ref()).await?;
        Db::open(path).await
    }

    /// Finishes everything and lets go of the file.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    /// Writes everything to a new file, which must not exist.
    pub async fn copy_to(&self, path: impl AsRef<Path>) -> Result<(), DbError> {
        sqlx::query("VACUUM INTO ?1").bind(path.as_ref().to_string_lossy().into_owned()).execute(&self.pool).await?;
        Ok(())
    }

    /// A browser's database: the bytes of an up-to-date file, kept in memory.
    #[cfg(target_arch = "wasm32")]
    pub fn from_bytes(bytes: &[u8]) -> Result<Db, DbError> {
        Ok(Db { pool: SqlitePool::from_bytes(bytes)? })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }
}
