//! The game data by itself, from a copy of the real database:
//! `FALLOUT_DB=path cargo test -p fallout_db -- --ignored`.

use fallout_db::{migrate, Db, SENT};

async fn copy(name: &str) -> (std::path::PathBuf, Db) {
    let dir = std::env::temp_dir().join(format!("fallout_game_data_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("game.db");
    std::fs::copy(std::env::var("FALLOUT_DB").expect("set FALLOUT_DB to the path of fallout_2d20.db"), &path).unwrap();
    migrate(&path).await.unwrap();
    (dir, Db::open(&path).await.unwrap())
}

#[tokio::test]
#[ignore]
async fn nobody_s_characters_and_no_notes_are_in_it() {
    let (dir, db) = copy("strip").await;
    let c = db.list_characters().await.unwrap().remove(0);
    let secret = "the overseer is a synth";
    db.set_notes(&c.id, secret).await.unwrap();
    sqlx::query("INSERT INTO campaigns (id, name) VALUES ('c1', ?1)").bind(secret).execute(db.pool()).await.unwrap();
    // a loot table of the GM's own
    sqlx::query("INSERT INTO loot_tables (id, name, category, sourcebook_id) VALUES ('own', ?1, 'loot', 2)").bind(secret).execute(db.pool()).await.unwrap();
    sqlx::query("INSERT INTO loot_rows (table_id, low, high, kind, label) VALUES ('own', 1, 20, 'text', ?1)").bind(secret).execute(db.pool()).await.unwrap();
    db.add_player("Someone Real").await.unwrap();

    let bytes = db.game_data(&dir.join("scratch")).await.unwrap();
    assert!(!dir.join("scratch").exists());
    let has = |text: &str| bytes.windows(text.len()).any(|w| w == text.as_bytes());
    // not even in a corner of the file that's no longer used
    assert!(!has(secret) && !has("Someone Real") && !has(&c.id));

    std::fs::write(dir.join("sent.db"), &bytes).unwrap();
    let sent = Db::open(dir.join("sent.db")).await.unwrap();
    for table in sent.tables().await.unwrap() {
        let rows = |db: &Db| {
            let (pool, sql) = (db.pool().clone(), format!("SELECT COUNT(*) FROM \"{table}\""));
            async move { sqlx::query_scalar::<_, i64>(&sql).fetch_one(&pool).await.unwrap() }
        };
        let n = rows(&sent).await;
        if table == "players" || table == "parties" {
            assert_eq!(n, 1, "{table}");
        } else if !SENT.contains(&table.as_str()) {
            assert_eq!(n, 0, "{table}");
        } else if table == "loot_tables" || table == "loot_rows" {
            assert!(n > 0 && n < rows(&db).await, "{table}");
        } else if table != "sqlite_sequence" {
            assert_eq!(n, rows(&db).await, "{table}");
        }
    }
    assert_eq!(sent.game_data_rev().await.unwrap(), db.game_data_rev().await.unwrap());
    assert_eq!(sent.version().await.unwrap(), db.version().await.unwrap());
}

#[tokio::test]
#[ignore]
async fn new_game_data_leaves_the_characters_alone() {
    let (dir, gm) = copy("gm").await;
    let (_, server) = copy("server").await;
    let before = server.list_characters().await.unwrap();
    sqlx::query("INSERT INTO gear (id, name) VALUES (900001, 'Snow globe')").execute(gm.pool()).await.unwrap();
    assert_ne!(gm.game_data_rev().await.unwrap(), server.game_data_rev().await.unwrap());
    let send = || async {
        std::fs::write(dir.join("sent.db"), gm.game_data(&dir.join("scratch")).await.unwrap()).unwrap();
        server.take_game_data(&dir.join("sent.db")).await
    };
    send().await.unwrap();
    assert_eq!(gm.game_data_rev().await.unwrap(), server.game_data_rev().await.unwrap());
    assert_eq!(server.list_characters().await.unwrap(), before);

    // someone has it: it can't go
    server.set_stack(&before[0].id, fallout_db::StackKind::Gear, 900001, 1).await.unwrap();
    sqlx::query("DELETE FROM gear WHERE id = 900001").execute(gm.pool()).await.unwrap();
    let rev = server.game_data_rev().await.unwrap();
    assert!(send().await.unwrap_err().to_string().contains("character_gear"));
    assert_eq!(server.game_data_rev().await.unwrap(), rev);
    server.set_stack(&before[0].id, fallout_db::StackKind::Gear, 900001, 0).await.unwrap();
    send().await.unwrap();
    assert_eq!(gm.game_data_rev().await.unwrap(), server.game_data_rev().await.unwrap());
}

#[tokio::test]
#[ignore]
async fn a_gm_gets_the_codex_and_the_books_places_too() {
    let (dir, db) = copy("for_gm").await;
    let secret = "the overseer is a synth";
    let c = db.list_characters().await.unwrap().remove(0);
    db.set_notes(&c.id, secret).await.unwrap();
    let party = db.load_parties().await.unwrap().into_iter().find(|p| p.id != fallout_db::NIL_ID).unwrap().id;
    let before = db.gm_data_rev().await.unwrap();
    db.save_location(&fallout_db::Location::new(&party, secret)).await.unwrap();
    // (that comes by syncing, so it's no other version)
    assert_eq!(db.gm_data_rev().await.unwrap(), before);
    sqlx::query("INSERT INTO loot_tables (id, name, category, sourcebook_id) VALUES ('own', 'my table', 'loot', 2)").execute(db.pool()).await.unwrap();
    assert_ne!(db.gm_data_rev().await.unwrap(), before);

    let bytes = db.gm_data(&dir.join("scratch")).await.unwrap();
    let has = |text: &str| bytes.windows(text.len()).any(|w| w == text.as_bytes());
    assert!(!has(secret) && !has(&c.id) && has("my table"));
    std::fs::write(dir.join("sent.db"), &bytes).unwrap();
    let sent = Db::open(dir.join("sent.db")).await.unwrap();
    assert_eq!(sent.list_npcs().await.unwrap(), db.list_npcs().await.unwrap());
    assert_eq!(sent.encounter_tables().await.unwrap().len(), db.encounter_tables().await.unwrap().len());
    assert_eq!(sent.book_locations().await.unwrap().len(), db.book_locations().await.unwrap().len());
    assert!(sent.list_characters().await.unwrap().is_empty() && !sent.book_locations().await.unwrap().is_empty());
    assert_eq!(sent.gm_data_rev().await.unwrap(), db.gm_data_rev().await.unwrap());
    let broken = sqlx::query("PRAGMA foreign_key_check").fetch_all(sent.pool()).await.unwrap();
    assert!(broken.is_empty());
}
