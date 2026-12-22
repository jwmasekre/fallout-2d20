-- 4.4.0: reputation with factions and places. The original schema's table had
-- no name and was never used.
DROP TABLE factions;

CREATE TABLE factions (
  "id" TEXT PRIMARY KEY, -- uuid
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "name" TEXT NOT NULL,
  "visible" INTEGER NOT NULL DEFAULT 1, -- players in a hosted game see it
  "state" TEXT NOT NULL, -- json: fallout_core::faction::Faction
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX idx_factions_party ON factions (party_id);
