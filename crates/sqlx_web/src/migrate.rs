//! Only enough for `fallout_db` to build: see the crate's notes.

use crate::SqliteConnection;

#[derive(Debug)]
pub struct MigrateError;

impl std::fmt::Display for MigrateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a browser can't update a database")
    }
}

impl std::error::Error for MigrateError {}

pub struct Migration {
    pub version: i64,
    pub sql: &'static str,
}

pub struct Migrator {
    pub migrations: &'static [Migration],
}

impl Migrator {
    pub async fn run(&self, _: &mut SqliteConnection) -> Result<(), MigrateError> {
        Ok(())
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Migration> {
        self.migrations.iter()
    }
}

#[macro_export]
macro_rules! migrate {
    ($($path:literal)?) => {
        $crate::migrate::Migrator { migrations: &[] }
    };
}
