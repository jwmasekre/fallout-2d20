-- 0025_armor_health
-- Damage a piece of apparel has taken (power armor pieces have health);
-- its current health is its maximum (with mods) minus this. And custom
-- addictive chems whose addiction text isn't known say to ask the GM.
ALTER TABLE character_apparel ADD COLUMN health_lost INTEGER DEFAULT 0;
UPDATE addiction_types SET eff = 'Ask the GM' WHERE eff IS NULL OR trim(eff) = '';
