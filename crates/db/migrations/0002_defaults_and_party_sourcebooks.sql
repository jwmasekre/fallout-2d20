-- 0002_defaults_and_party_sourcebooks
-- * default "no player" row (the default "no party" row already exists)
-- * party_sourcebooks: which sourcebooks a party may use
-- * deleting a player or party hands its characters to the default one

INSERT OR IGNORE INTO players (id, username, auth)
VALUES ('00000000-0000-0000-0000-000000000000', 'no player', NULL);
UPDATE parties SET name = 'no party' WHERE id = '00000000-0000-0000-0000-000000000000';

CREATE TABLE party_sourcebooks (
  party_id TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  sourcebook_id INTEGER NOT NULL REFERENCES sourcebooks (id),
  PRIMARY KEY (party_id, sourcebook_id)
) WITHOUT ROWID;
-- existing parties keep everything available
INSERT INTO party_sourcebooks (party_id, sourcebook_id)
  SELECT p.id, s.id FROM parties p CROSS JOIN sourcebooks s;

CREATE TRIGGER players_keep_default BEFORE DELETE ON players
WHEN OLD.id = '00000000-0000-0000-0000-000000000000'
BEGIN SELECT RAISE(ABORT, 'the default player cannot be deleted'); END;

CREATE TRIGGER players_hand_over_characters BEFORE DELETE ON players
BEGIN
  UPDATE characters SET player_id = '00000000-0000-0000-0000-000000000000'
  WHERE player_id = OLD.id;
END;

CREATE TRIGGER parties_keep_default BEFORE DELETE ON parties
WHEN OLD.id = '00000000-0000-0000-0000-000000000000'
BEGIN SELECT RAISE(ABORT, 'the default party cannot be deleted'); END;

CREATE TRIGGER parties_hand_over_characters BEFORE DELETE ON parties
BEGIN
  UPDATE characters SET party_id = '00000000-0000-0000-0000-000000000000'
  WHERE party_id = OLD.id;
  DELETE FROM party_membership WHERE party_id = OLD.id;
END;
