-- Settlements and factions (8.12.0) are in the game database. The ones deleted
-- here, until the GM's app knows.
CREATE TABLE deleted_places (
  id TEXT PRIMARY KEY,
  party_id TEXT NOT NULL,
  kind TEXT NOT NULL
);
