-- 0003_skilled_choices
-- One row per rank of the Skilled perk: +2 in one skill, or +1 in each of
-- two. Kept as separate rows (not summed per skill) because dropping a rank
-- undoes one particular earlier selection.

CREATE TABLE character_skilled_choices (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  character_id TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  first_skill INTEGER NOT NULL REFERENCES skills (id),
  first_amount INTEGER NOT NULL CHECK (first_amount IN (1, 2)),
  second_skill INTEGER REFERENCES skills (id),
  second_amount INTEGER CHECK (second_amount IS NULL OR second_amount = 1)
);
CREATE INDEX idx_character_skilled_choices_character_id
  ON character_skilled_choices (character_id);
