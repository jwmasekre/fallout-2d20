-- 4.3.0: settlements (Settler's Guide p. 34). The original schema's tables
-- had the headline numbers but nothing about what's built, and were never used.
DROP TABLE settlement_npc_characters;
DROP TABLE settlement_npc_creatures;
DROP TABLE settlements;

CREATE TABLE settlements (
  "id" TEXT PRIMARY KEY, -- uuid; its stockpile is the store with the same id
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "name" TEXT NOT NULL,
  "visible" INTEGER NOT NULL DEFAULT 1, -- players in a hosted game see it
  "state" TEXT NOT NULL, -- json: fallout_core::settlement::Settlement
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX idx_settlements_party ON settlements (party_id);
