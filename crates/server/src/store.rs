//! Opening the databases, and their nightly copies.

use std::path::{Path, PathBuf};
use std::time::Duration;

use fallout_db::Db;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::SqlitePool;

use crate::{App, Shared};

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Nobody else on the server gets to read the accounts.
fn private(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if path.is_dir() { 0o700 } else { 0o600 };
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    }
    #[cfg(not(unix))]
    let _ = path;
}

pub async fn open_accounts(data: &Path) -> Result<SqlitePool, String> {
    std::fs::create_dir_all(data).map_err(|e| format!("{}: {e}", data.display()))?;
    let path = data.join("accounts.db");
    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(10));
    let pool = SqlitePoolOptions::new().max_connections(5).connect_with(options).await.map_err(|e| format!("{}: {e}", path.display()))?;
    private(&path);
    sqlx::migrate!("./migrations").run(&pool).await.map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(pool)
}

pub fn game_path(data: &Path) -> PathBuf {
    data.join("game.db")
}

/// The game's database, brought up to date (after a copy) if it's older.
pub async fn open_game(data: &Path) -> Result<Option<Db>, String> {
    let path = game_path(data);
    if !path.exists() {
        return Ok(None);
    }
    let say = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    if fallout_db::needs_migration(&path).await.map_err(|e| say(&e))? {
        fallout_db::backup(&path).map_err(|e| say(&e))?;
        fallout_db::migrate(&path).await.map_err(|e| say(&e))?;
    }
    Db::open(&path).await.map(Some).map_err(|e| say(&e))
}

const BACKUPS_KEPT: usize = 14;

/// A copy of both databases for today, unless there is one.
pub async fn back_up(app: &App) -> Result<(), String> {
    let dir = app.config.data.join("backups");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    private(&dir);
    let today: String = sqlx::query_scalar("SELECT date('now')").fetch_one(&app.accounts).await.map_err(|e| e.to_string())?;
    let game = app.game.read().await.clone();
    for (name, pool) in [("accounts", Some(&app.accounts)), ("game", game.as_ref().map(Db::pool))] {
        let Some(pool) = pool else { continue };
        let target = dir.join(format!("{name}-{today}.db"));
        if !target.exists() {
            // half a copy never has the real name
            let part = dir.join(format!("{name}.part"));
            let _ = std::fs::remove_file(&part);
            sqlx::query("VACUUM INTO ?1").bind(part.to_string_lossy().into_owned()).execute(pool).await.map_err(|e| e.to_string())?;
            private(&part);
            std::fs::rename(&part, &target).map_err(|e| e.to_string())?;
        }
        let start = format!("{name}-");
        let mut all: Vec<String> = std::fs::read_dir(&dir)
            .map_err(|e| e.to_string())?
            .filter_map(|f| f.ok()?.file_name().into_string().ok())
            .filter(|f| f.strip_prefix(&start).and_then(|f| f.strip_suffix(".db")).is_some_and(|d| d.len() == 10))
            .collect();
        all.sort();
        for old in &all[..all.len().saturating_sub(BACKUPS_KEPT)] {
            std::fs::remove_file(dir.join(old)).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub async fn keep_backing_up(app: Shared) {
    loop {
        if let Err(e) = back_up(&app).await {
            eprintln!("error: the backup failed: {e}");
        }
        tokio::time::sleep(Duration::from_secs(60 * 60)).await;
    }
}

/// Puts the backups of `day` in place, with the server stopped. What was there
/// is kept as `accounts.db.replaced` and `game.db.replaced`.
pub async fn restore(data: &Path, day: &str) -> Result<(), String> {
    let dir = data.join("backups");
    let days = |name: &str| -> Vec<String> {
        let files = std::fs::read_dir(&dir).into_iter().flatten().filter_map(|f| f.ok()?.file_name().into_string().ok());
        let mut all: Vec<String> = files.filter_map(|f| Some(f.strip_prefix(name)?.strip_prefix('-')?.strip_suffix(".db")?.to_string())).collect();
        all.sort();
        all
    };
    let accounts = days("accounts");
    if !accounts.iter().any(|d| d == day) {
        return Err(format!("there's no backup of {day:?}. There are: {}", accounts.join(", ")));
    }
    let names: Vec<&str> = ["accounts", "game"].into_iter().filter(|n| days(n).iter().any(|d| d == day)).collect();
    // all of them before the first is replaced
    for name in &names {
        let path = data.join(format!("{name}.db"));
        if path.exists() {
            settle(&path).await.map_err(|e| format!("{}: {e}. Is the server still running? Stop it first", path.display()))?;
        }
    }
    for name in &names {
        let path = data.join(format!("{name}.db"));
        let part = data.join(format!("{name}.part"));
        let say = |e: std::io::Error| format!("{}: {e}", path.display());
        std::fs::copy(dir.join(format!("{name}-{day}.db")), &part).map_err(say)?;
        private(&part);
        if path.exists() {
            std::fs::rename(&path, data.join(format!("{name}.db.replaced"))).map_err(say)?;
        }
        std::fs::rename(&part, &path).map_err(say)?;
    }
    Ok(())
}

/// Writes the log beside a database into it, so that it's one file. SQLite
/// refuses while anyone else has it open.
async fn settle(path: &Path) -> Result<(), sqlx::Error> {
    use sqlx::Connection;
    let options = SqliteConnectOptions::new().filename(path).busy_timeout(Duration::from_secs(1));
    let mut conn = sqlx::SqliteConnection::connect_with(&options).await?;
    let done = sqlx::query("PRAGMA journal_mode = DELETE").execute(&mut conn).await;
    conn.close().await?;
    done.map(|_| ())
}
