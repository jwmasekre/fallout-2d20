use fallout_sqlx_web as sqlx;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Error, Row, SqlitePool};

async fn empty() -> SqlitePool {
    let pool = SqlitePoolOptions::new().connect_with(SqliteConnectOptions::new()).await.unwrap();
    sqlx::query("CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT, n INTEGER); CREATE TABLE u (t INTEGER REFERENCES t (id)) -- end")
        .execute(&pool)
        .await
        .unwrap();
    pool
}

#[tokio::test]
async fn values_go_in_and_come_out() {
    let pool = empty().await;
    let done = sqlx::query("INSERT INTO t (name, n) VALUES (?1, ?2)").bind("it's ☢").bind(None::<i64>).execute(&pool).await.unwrap();
    assert_eq!((done.rows_affected(), done.last_insert_rowid()), (1, 1));
    let row = sqlx::query("SELECT * FROM t").fetch_one(&pool).await.unwrap();
    assert_eq!(row.get::<String, _>("name"), "it's ☢");
    assert_eq!(row.try_get::<Option<i64>, _>("n").unwrap(), None);
    // as strict as sqlx
    assert!(matches!(row.try_get::<i64, _>("n"), Err(Error::ColumnDecode { .. })));
    assert!(matches!(row.try_get::<i64, _>("name"), Err(Error::ColumnDecode { .. })));
    assert!(matches!(row.try_get::<i64, _>("nope"), Err(Error::ColumnNotFound(_))));
    let none = sqlx::query_scalar::<_, i64>("SELECT id FROM t WHERE id = ?1").bind(9).fetch_one(&pool).await;
    assert!(matches!(none, Err(Error::RowNotFound)));
    let both: Vec<(i64, String)> = sqlx::query_as("SELECT id, name FROM t").fetch_all(&pool).await.unwrap();
    assert_eq!(both, [(1, "it's ☢".to_string())]);
}

#[tokio::test]
async fn a_dropped_transaction_is_undone() {
    let pool = empty().await;
    let count = || async { sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM t").fetch_one(&pool).await.unwrap() };
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO t (n) VALUES (1)").execute(&mut *tx).await.unwrap();
    drop(tx);
    assert_eq!(count().await, 0);
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO t (n) VALUES (1)").execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(count().await, 1);
    // references are checked
    let bad = sqlx::query("INSERT INTO u VALUES (7)").execute(&pool).await.unwrap_err();
    assert!(bad.to_string().contains("FOREIGN KEY constraint failed"), "{bad}");
}

#[tokio::test]
async fn a_file_opens_from_memory_and_can_grow() {
    let path = std::env::temp_dir().join(format!("sqlx_web_{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let options = SqliteConnectOptions::new().filename(&path).create_if_missing(true).journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
    let file = SqlitePoolOptions::new().connect_with(options).await.unwrap();
    sqlx::query("CREATE TABLE t (name TEXT); INSERT INTO t VALUES ('kept')").execute(&file).await.unwrap();
    file.close().await;
    assert!(matches!(sqlx::query("SELECT 1").fetch_one(&file).await, Err(Error::PoolClosed)));
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(bytes[18], 2, "the file is in WAL mode");

    let pool = SqlitePool::from_bytes(&bytes).unwrap();
    let before = pool.total_changes();
    for _ in 0..2000 {
        sqlx::query("INSERT INTO t VALUES (?1)").bind("x".repeat(100)).execute(&pool).await.unwrap();
    }
    assert_eq!(pool.total_changes() - before, 2000);
    assert_eq!(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM t").fetch_one(&pool).await.unwrap(), 2001);
    assert!(SqlitePool::from_bytes(b"not one").is_err());
}
