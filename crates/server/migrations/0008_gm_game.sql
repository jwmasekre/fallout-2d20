-- The game data for a GM's browser (8.14.0): which version of `Db::gm_data` is in
-- gm_game.db, and the database version it was made with. Only a GM gets it.
CREATE TABLE gm_game (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  rev TEXT NOT NULL,
  db_version INTEGER NOT NULL
);
