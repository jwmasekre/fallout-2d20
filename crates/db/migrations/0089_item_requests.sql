-- 8.17.0: an own item can be for one campaign only. (No reference: the server
-- and players' copies may not have the party.)
ALTER TABLE own_items ADD COLUMN party_id TEXT;

-- Items players made, for the GM to approve: on the computer that hosts, and on
-- the web server for what's asked there. `draft` is an `ItemDraft`.
CREATE TABLE item_requests (
  id TEXT PRIMARY KEY,
  party_id TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  player_id TEXT NOT NULL REFERENCES players (id) ON DELETE CASCADE,
  draft TEXT NOT NULL,
  note TEXT NOT NULL DEFAULT '',
  state TEXT NOT NULL DEFAULT 'waiting', -- approved, declined
  answer TEXT NOT NULL DEFAULT '',
  created INTEGER NOT NULL,
  decided INTEGER
);
CREATE INDEX idx_item_requests_player ON item_requests (player_id);
