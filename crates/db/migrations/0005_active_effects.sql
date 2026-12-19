-- 0005_active_effects
-- Effects from consumables that stay on a character until ended.

CREATE TABLE IF NOT EXISTS character_effects (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT NOT NULL,
  "consumable_id" INTEGER,
  "name" TEXT NOT NULL DEFAULT '',
  "effects" TEXT NOT NULL DEFAULT '[]',
  "duration" TEXT NOT NULL DEFAULT '',
  FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS character_effects_character ON character_effects (character_id);
