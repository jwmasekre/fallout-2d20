-- 0021_fatigue
-- Hunger, thirst and sleep are states (0 = best: full / quenched / well
-- rested); each keeps the Fatigue it caused. `exposure` is Fatigue from
-- exposure. Characters that never had needs set start sated, hydrated and
-- rested. Safe to run twice.
ALTER TABLE characters ADD COLUMN hunger_fatigue INTEGER DEFAULT 0;
ALTER TABLE characters ADD COLUMN thirst_fatigue INTEGER DEFAULT 0;
ALTER TABLE characters ADD COLUMN sleep_fatigue INTEGER DEFAULT 0;
UPDATE characters SET hunger = 1, thirst = 1, sleep = 1, exposure = 0
WHERE COALESCE(hunger, 0) = 0 AND COALESCE(thirst, 0) = 0 AND COALESCE(sleep, 0) = 0 AND COALESCE(exposure, 0) = 0;
