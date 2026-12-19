//! `fallout_db` - SQLite access for the character creator.
//!
//! * [`migrate`] brings an existing `fallout_2d20.db` up to the current schema
//! * [`Db`] opens a connection pool (foreign keys on) and loads data as
//!   `fallout_core` types
//!
//! Queries are runtime-checked (`sqlx::query`, not `query!`), so the crate
//! builds without a `DATABASE_URL`.

mod catalog;
mod content;
mod effects;
mod owners;
mod error;
mod migrate;
mod records;
mod transfer;
mod repo;

pub use catalog::{
    new_id, AcceptStep, ApparelModDetail, BackgroundExtras, BackgroundRow, BackgroundStep, ItemDetails, ItemNames, ModDetail, OriginRow, OriginStep, PartyRow, PerkStep, PlayerRow, SkillRow, SkillStep, SourcebookRow,
    SpecialRow, SpecialStep, TraitRow, WeaponDetail, NIL_ID,
};
pub use content::{input_to_cell, parse_csv, Cell, ColumnInfo, ColumnKind, ForeignKey, TableData};
pub use effects::ActiveEffect;
pub use error::DbError;
pub use owners::name_problem;
pub use records::{CharacterSummary, ModKind, StackKind, WeaponModChange};
pub use transfer::{export_character, import_character, FORMAT_NAME};
pub use migrate::{backup, migrate, needs_migration};
pub use repo::BackgroundItems;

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

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }
}
