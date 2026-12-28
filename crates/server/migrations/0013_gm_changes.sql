-- 8.22.0: vehicle models, mods and parties' rules the GM changed in a browser,
-- step by step, until the desktop app has them: `fallout_db::GmStep` as json.
CREATE TABLE gm_changes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  change TEXT NOT NULL
);
