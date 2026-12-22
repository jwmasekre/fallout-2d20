-- 4.5.1: the npc behind the counter, if the GM picked one: "party:<uuid>",
-- "creature:<id>" or "character:<uuid>". The name stays in "keeper".
ALTER TABLE stores ADD COLUMN "keeper_npc" TEXT;
