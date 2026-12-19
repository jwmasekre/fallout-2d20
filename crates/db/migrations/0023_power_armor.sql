-- 0023_power_armor
-- A power armor piece the character owns can sit on one of their frames:
-- character_apparel.frame_id points at the frame's own character_apparel
-- row (cleared if the frame goes). A frame's `equipped` flag means the
-- character is in it. apparel.is_frame marks frames.
-- (The older character_powerarmor_* tables stay unused.)
ALTER TABLE character_apparel ADD COLUMN frame_id INTEGER REFERENCES character_apparel (id) ON DELETE SET NULL;
ALTER TABLE apparel ADD COLUMN is_frame INTEGER DEFAULT 0;
UPDATE apparel SET is_frame = 1 WHERE name = 'Power Armor Frame';
