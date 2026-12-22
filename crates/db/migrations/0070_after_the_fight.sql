-- 6.2.0: groups of NPCs sharing a turn, and what's left after a fight.
-- in a group with the one it follows: they act as one
ALTER TABLE combat_combatants ADD COLUMN grouped INTEGER NOT NULL DEFAULT 0;
-- the body has been searched
ALTER TABLE combat_combatants ADD COLUMN searched INTEGER NOT NULL DEFAULT 0;
-- its XP has been given out
ALTER TABLE combat_combatants ADD COLUMN rewarded INTEGER NOT NULL DEFAULT 0;
-- what was found, as json
ALTER TABLE combat_encounters ADD COLUMN haul TEXT;
