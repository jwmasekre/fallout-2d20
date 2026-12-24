//! The part of sqlx that `fallout_db` uses, for browsers (8.0.0). sqlx needs
//! threads; this talks to SQLite directly, on one connection, so every future
//! is ready the first time it's polled and `block_on` never has to wait.
//!
//! Names and behavior follow sqlx 0.8, so `fallout_db` builds with either.
//! Different here:
//! * a "pool" is one connection: a read beside an open transaction sees what
//!   the transaction did, and a second transaction is refused
//! * `migrate!` does nothing: a browser gets a database that's up to date

#[cfg(not(target_arch = "wasm32"))]
use libsqlite3_sys as ffi;
#[cfg(target_arch = "wasm32")]
use sqlite_wasm_rs as ffi;

mod connection;
mod error;
pub mod migrate;
mod query;
mod value;

pub use connection::{Connection, Executor, SqliteConnection, SqlitePool, Transaction};
pub use error::Error;
pub use query::{query, query_as, query_scalar, FromRow, Query, QueryAs, QueryScalar};
pub use value::{ColumnIndex, Decode, Encode, Row, Value};

/// Stands where sqlx names the kind of database.
#[derive(Debug, Clone, Copy)]
pub struct Sqlite;

pub mod sqlite {
    pub use crate::connection::{SqliteConnectOptions, SqliteConnection, SqliteJournalMode, SqlitePool, SqlitePoolOptions};
    pub use crate::query::SqliteQueryResult;
    pub use crate::value::SqliteRow;
}
