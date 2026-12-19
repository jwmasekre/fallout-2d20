-- 0022_addictions
-- Addiction effects from the core book: each addictive chem points at its
-- kind of addiction (Berry, Grape and Orange Mentats are all Mentat
-- Addiction). Chems from other books whose addiction text isn't entered
-- yet get a kind of their own with no effect text.
CREATE TABLE IF NOT EXISTS addiction_types (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "eff" TEXT,
  "permanent" INTEGER DEFAULT 0, -- bool: cannot be cured
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
ALTER TABLE consumables ADD COLUMN addiction_type INTEGER REFERENCES addiction_types (id);

INSERT INTO addiction_types (name, eff, permanent, sourcebook_id) SELECT 'Mentat Addiction', 'Increase the difficulty of all CHA tests by +1 whenever you are not under the effects of a type of Mentat (ordinary Mentats, or the Berry, Grape, or Orange versions).', 0, 1 WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'Mentat Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types WHERE name = 'Mentat Addiction') WHERE name IN ('Mentats', 'Berry Mentats', 'Grape Mentats', 'Orange Mentats') AND sourcebook_id = 1;
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id) SELECT 'Buffout Addiction', 'Increase the difficulty of all STR and END tests by +1 whenever you are not under the effects of a type of Buffout (Buffout, Buffjet, or Bufftats).', 0, 1 WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'Buffout Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types WHERE name = 'Buffout Addiction') WHERE name IN ('Buffout', 'Buffjet', 'Bufftats') AND sourcebook_id = 1;
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id) SELECT 'Calmex Addiction', 'Suffer complications on AGI tests on all rolls of 18 or higher whenever you are not under the effects of Calmex.', 0, 1 WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'Calmex Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types WHERE name = 'Calmex Addiction') WHERE name IN ('Calmex') AND sourcebook_id = 1;
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id) SELECT 'Daddy-O Addiction', 'Increase the difficulty of all PER and INT tests by +1 whenever you are not under the effects of Daddy-O.', 0, 1 WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'Daddy-O Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types WHERE name = 'Daddy-O Addiction') WHERE name IN ('Daddy-O') AND sourcebook_id = 1;
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id) SELECT 'Day Tripper Addiction', 'Increase the difficulty of all CHA and LCK tests by +1 whenever you are not under the effects of Day Tripper.', 0, 1 WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'Day Tripper Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types WHERE name = 'Day Tripper Addiction') WHERE name IN ('Day Tripper') AND sourcebook_id = 1;
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id) SELECT 'Fury Addiction', 'Increase the difficulty of all STR and PER tests by +1 whenever you are not under the effects of Fury.', 0, 1 WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'Fury Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types WHERE name = 'Fury Addiction') WHERE name IN ('Fury') AND sourcebook_id = 1;
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id) SELECT 'Jet Addiction', 'Increase the difficulty of all AGI tests by +1 whenever you are not under the effects of a type of Jet (Jet, or Jet Fuel; Ultra Jet has a different addiction effect).', 0, 1 WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'Jet Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types WHERE name = 'Jet Addiction') WHERE name IN ('Jet', 'Jet Fuel') AND sourcebook_id = 1;
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id) SELECT 'Med-X Addiction', 'Increase the difficulty of all AGI tests by +1, and suffer +1 CD additional damage from all physical attacks whenever you are not under the effects of Med-X.', 0, 1 WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'Med-X Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types WHERE name = 'Med-X Addiction') WHERE name IN ('Med-X') AND sourcebook_id = 1;
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id) SELECT 'Overdrive Addiction', 'Increase the difficulty of all STR and AGI tests by +1 whenever you are not under the effects of Overdrive.', 0, 1 WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'Overdrive Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types WHERE name = 'Overdrive Addiction') WHERE name IN ('Overdrive') AND sourcebook_id = 1;
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id) SELECT 'Psycho Addiction', 'Increase the difficulty of all STR tests by +1 and suffer +1 CD damage from all physical attacks whenever you are not under the effects of a type of Psycho (ordinary Psycho, Psycho Jet, Psychobuff, or Psychotats).', 0, 1 WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'Psycho Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types WHERE name = 'Psycho Addiction') WHERE name IN ('Psycho', 'Psycho Jet', 'Psychobuff', 'Psychotats') AND sourcebook_id = 1;
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id) SELECT 'Ultra Jet Addiction', 'Increase the difficulty of all AGI tests by +1, and generate one fewer AP whenever you succeed at a skill test (minimum 0) whenever you are not under the effects of Ultra Jet. This addiction is permanent and cannot be cured by any known means.', 1, 1 WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'Ultra Jet Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types WHERE name = 'Ultra Jet Addiction') WHERE name IN ('Ultra Jet') AND sourcebook_id = 1;
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id) SELECT 'X-Cell Addiction', 'Increase the difficulty of all tests by +1 whenever you are not under the effects of X-Cell.', 0, 1 WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'X-Cell Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types WHERE name = 'X-Cell Addiction') WHERE name IN ('X-Cell') AND sourcebook_id = 1;

-- every other addictive consumable: a kind of its own, effect to be entered
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id)
SELECT c.name || ' Addiction', NULL, 0, c.sourcebook_id FROM consumables c
WHERE COALESCE(c.addiction, 0) > 0 AND c.addiction_type IS NULL
  AND NOT EXISTS (SELECT 1 FROM addiction_types t WHERE t.name = c.name || ' Addiction');
UPDATE consumables SET addiction_type = (SELECT id FROM addiction_types t WHERE t.name = consumables.name || ' Addiction')
WHERE COALESCE(addiction, 0) > 0 AND addiction_type IS NULL;
