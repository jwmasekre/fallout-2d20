use std::path::{Path, PathBuf};

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

use crate::DbError;

/// Applies pending migrations to the database file.
///
/// The migration rebuilds tables, which SQLite only allows safely with
/// foreign key enforcement off, so this uses its own connection with
/// `foreign_keys = OFF` and then runs `PRAGMA foreign_key_check`.
/// Running it again on an up-to-date database does nothing.
pub async fn migrate(path: impl AsRef<Path>) -> Result<(), DbError> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .foreign_keys(false);
    let mut conn = SqliteConnection::connect_with(&options).await?;

    sqlx::migrate!("./migrations").run(&mut conn).await?;

    let violations = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&mut conn)
        .await?;
    conn.close().await?;
    if violations.is_empty() {
        Ok(())
    } else {
        Err(DbError::ForeignKeyViolations(violations.len()))
    }
}

/// True when the file lacks migrations this build knows about. Opens the
/// file read-only, so it is safe to call before asking the user.
pub async fn needs_migration(path: impl AsRef<Path>) -> Result<bool, DbError> {
    let options = SqliteConnectOptions::new().filename(path).read_only(true);
    let mut conn = SqliteConnection::connect_with(&options).await?;
    let table: Option<(String,)> = sqlx::query_as(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_optional(&mut conn)
    .await?;
    let wanted = sqlx::migrate!("./migrations").migrations.len() as i64;
    let applied: i64 = if table.is_some() {
        sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations WHERE success = 1")
            .fetch_one(&mut conn)
            .await?
    } else {
        0
    };
    conn.close().await?;
    Ok(applied < wanted)
}

#[cfg(not(target_arch = "wasm32"))]
/// The `Db::version` a database has once this build has updated it.
pub fn latest_version() -> i64 {
    sqlx::migrate!("./migrations").iter().map(|m| m.version).max().unwrap_or(0)
}

/// Copies the database next to itself as `<name>.bak-<unix seconds>` and
/// returns the new path. Call before [`migrate`] on a file nobody has open.
pub fn backup(path: impl AsRef<Path>) -> std::io::Result<PathBuf> {
    let path = path.as_ref();
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "database".into());
    name.push(format!(".bak-{seconds}"));
    let target = path.with_file_name(name);
    std::fs::copy(path, &target)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    /// Another computer's line endings change a migration's checksum, and
    /// databases that already have it would be refused (.gitattributes keeps
    /// them the same).
    #[test]
    fn migrations_have_unix_line_endings() {
        for m in sqlx::migrate!("./migrations").iter() {
            assert!(!m.sql.contains('\r'), "migration {} has Windows line endings", m.version);
        }
    }
}
