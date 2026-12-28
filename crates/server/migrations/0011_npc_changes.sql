-- 8.20.0: custom NPCs the GM changed in a browser, step by step, until the
-- desktop app has them: `fallout_db::NpcChange` as json.
CREATE TABLE npc_changes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  change TEXT NOT NULL
);
