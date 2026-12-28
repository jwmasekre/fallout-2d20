-- 8.21.0: loot and encounter tables the GM changed in a browser, step by step,
-- until the desktop app has them: `fallout_db::TableChange` as json.
CREATE TABLE table_changes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  change TEXT NOT NULL
);
