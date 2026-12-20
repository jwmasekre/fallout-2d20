-- Templates and conversions applied to custom NPCs (2.2.1 builder):
-- a JSON list of ids such as ["alpha"] or ["super_mutant"].
ALTER TABLE npc_creatures ADD COLUMN templates TEXT;
ALTER TABLE npc_characters ADD COLUMN templates TEXT;
