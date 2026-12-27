-- The GM's fights (8.11.0), as `fallout_db::fight_text` writes them. One that
-- was deleted here stays without its text until the GM's app knows.
CREATE TABLE fights (
  id TEXT PRIMARY KEY,
  party_id TEXT NOT NULL,
  fight TEXT NOT NULL
);
-- The NPCs of the codex from the GM's app, to add to fights. Only the GM's
-- pages read them; they aren't in the game database, which players get.
CREATE TABLE codex (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  rev TEXT NOT NULL,
  npcs TEXT NOT NULL
);
