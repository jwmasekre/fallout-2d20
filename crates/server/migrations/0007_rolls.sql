-- What the GM's pages roll on (8.13.0): `fallout_db::GmTables`, from the GM's
-- app. Only the GM's pages get any of it.
CREATE TABLE gm_tables (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  rev TEXT NOT NULL,
  tables TEXT NOT NULL
);
-- What was rolled for a party on the web, until it's handed out or a fight:
-- json, `rolls.rs`.
CREATE TABLE rolls (
  party_id TEXT PRIMARY KEY,
  rolls TEXT NOT NULL
);
