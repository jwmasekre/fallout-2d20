-- 2.4.0: encounter tracking. An encounter belongs to a party; its
-- combatants are party characters (their HP, Luck, injuries and ammo stay on
-- the character), party NPCs (theirs stay on the party NPC) or NPCs added
-- for the fight (their own copy, here). The old, empty `encounters` and
-- `encounter_tables` tables (random encounters) are left alone. Range is either zones (each
-- combatant in a zone, a distance between zones) or set pair by pair.

CREATE TABLE combat_encounters (
  "id" TEXT PRIMARY KEY, -- uuid
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "name" TEXT NOT NULL,
  "round" INTEGER NOT NULL DEFAULT 0, -- 0: not started, or the initiator's turn
  "current" TEXT, -- the combatant whose turn it is
  "initiator" TEXT, -- the combatant who started the fight
  "range_mode" TEXT NOT NULL DEFAULT 'zones', -- zones / pairs
  "ended" INTEGER NOT NULL DEFAULT 0,
  "notes" TEXT,
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX encounters_party ON combat_encounters (party_id);

CREATE TABLE combat_zones (
  "id" TEXT PRIMARY KEY,
  "encounter_id" TEXT NOT NULL REFERENCES combat_encounters (id) ON DELETE CASCADE,
  "name" TEXT NOT NULL,
  "sort" INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE combat_combatants (
  "id" TEXT PRIMARY KEY,
  "encounter_id" TEXT NOT NULL REFERENCES combat_encounters (id) ON DELETE CASCADE,
  "kind" TEXT NOT NULL, -- character / party_npc / npc
  "character_id" TEXT REFERENCES characters (id) ON DELETE CASCADE,
  "party_npc_id" TEXT REFERENCES party_npcs (id) ON DELETE CASCADE,
  "draft" TEXT, -- npc: the fight's copy (NpcDraft JSON)
  "name" TEXT NOT NULL,
  "initiative" INTEGER NOT NULL DEFAULT 0,
  "tiebreak" INTEGER NOT NULL DEFAULT 0, -- lower goes first among equal initiative
  "follows" TEXT, -- acts on this combatant's turn (companions, allies)
  "zone_id" TEXT REFERENCES combat_zones (id) ON DELETE SET NULL,
  "hit_table" TEXT, -- humanoid / quadruped / flying insect / Mister Handy
  "current_health" INTEGER, -- npc only
  "max_health" INTEGER, -- npc only
  "luck_points" INTEGER, -- npc only
  "injuries" TEXT, -- npc only: JSON list of locations
  "dying" INTEGER NOT NULL DEFAULT 0,
  "dead" INTEGER NOT NULL DEFAULT 0,
  "notes" TEXT,
  "sort" INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX combat_combatants_encounter ON combat_combatants (encounter_id);

CREATE TABLE combat_zone_distances (
  "encounter_id" TEXT NOT NULL REFERENCES combat_encounters (id) ON DELETE CASCADE,
  "zone_a" TEXT NOT NULL REFERENCES combat_zones (id) ON DELETE CASCADE,
  "zone_b" TEXT NOT NULL REFERENCES combat_zones (id) ON DELETE CASCADE,
  "distance" INTEGER NOT NULL, -- zones apart: 1 adjacent, 2, 3+
  PRIMARY KEY (encounter_id, zone_a, zone_b)
);

CREATE TABLE combat_ranges (
  "encounter_id" TEXT NOT NULL REFERENCES combat_encounters (id) ON DELETE CASCADE,
  "a" TEXT NOT NULL REFERENCES combat_combatants (id) ON DELETE CASCADE,
  "b" TEXT NOT NULL REFERENCES combat_combatants (id) ON DELETE CASCADE,
  "band" INTEGER NOT NULL, -- 0 close, 1 medium, 2 long, 3 extreme
  PRIMARY KEY (encounter_id, a, b)
);
