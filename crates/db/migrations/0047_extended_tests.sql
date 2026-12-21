-- 2.5.0: extended test tracking (GM's toolkit), and variable initiative in
-- combat. The original schema's empty extended_tests and
-- extended_test_characters tables are built on: `breakthroughs` is the
-- number required.

ALTER TABLE extended_tests ADD COLUMN effort INTEGER NOT NULL DEFAULT 10; -- 5-20
ALTER TABLE extended_tests ADD COLUMN effort_left INTEGER NOT NULL DEFAULT 10;
ALTER TABLE extended_tests ADD COLUMN achieved INTEGER NOT NULL DEFAULT 0; -- breakthroughs so far
ALTER TABLE extended_tests ADD COLUMN resistance INTEGER NOT NULL DEFAULT 0;
ALTER TABLE extended_tests ADD COLUMN difficulty INTEGER NOT NULL DEFAULT 2; -- base test difficulty
-- optional benefits chosen at breakthroughs
ALTER TABLE extended_tests ADD COLUMN difficulty_reduction INTEGER NOT NULL DEFAULT 0;
ALTER TABLE extended_tests ADD COLUMN resistance_reduction INTEGER NOT NULL DEFAULT 0;
ALTER TABLE extended_tests ADD COLUMN extra_dice INTEGER NOT NULL DEFAULT 0;
-- timed tests, in minutes (0: no limit)
ALTER TABLE extended_tests ADD COLUMN time_limit INTEGER NOT NULL DEFAULT 0;
ALTER TABLE extended_tests ADD COLUMN minutes_per_test INTEGER NOT NULL DEFAULT 0;
ALTER TABLE extended_tests ADD COLUMN minutes_used INTEGER NOT NULL DEFAULT 0;
ALTER TABLE extended_tests ADD COLUMN extra_test_used INTEGER NOT NULL DEFAULT 0;
ALTER TABLE extended_tests ADD COLUMN skills TEXT; -- JSON list of {attribute, skill, note}
ALTER TABLE extended_tests ADD COLUMN notes TEXT;
ALTER TABLE extended_tests ADD COLUMN ended INTEGER NOT NULL DEFAULT 0;
ALTER TABLE extended_tests ADD COLUMN created TEXT;

CREATE TABLE extended_test_attempts (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "test_id" INTEGER NOT NULL REFERENCES extended_tests (id) ON DELETE CASCADE,
  "character_id" TEXT REFERENCES characters (id) ON DELETE SET NULL,
  "who" TEXT NOT NULL,
  "test" TEXT NOT NULL, -- e.g. "PER + Survival"
  "success" INTEGER NOT NULL,
  "dice" INTEGER NOT NULL DEFAULT 0,
  "rolled" INTEGER NOT NULL DEFAULT 0,
  "damage" INTEGER NOT NULL DEFAULT 0, -- after resistance
  "breakthroughs" INTEGER NOT NULL DEFAULT 0,
  "effort_left" INTEGER NOT NULL,
  "ap_spent" INTEGER NOT NULL DEFAULT 0,
  "minutes" INTEGER NOT NULL DEFAULT 0,
  "note" TEXT,
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);

ALTER TABLE combat_encounters ADD COLUMN variable_initiative INTEGER NOT NULL DEFAULT 0;
ALTER TABLE combat_encounters ADD COLUMN advantage TEXT; -- party / enemies: +1 per Effect
ALTER TABLE combat_combatants ADD COLUMN roll INTEGER; -- variable initiative total
