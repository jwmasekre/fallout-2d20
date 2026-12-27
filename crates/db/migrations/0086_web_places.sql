-- 8.12.0: settlements and factions run on the web too. Each as it was when this
-- database and the web server last agreed on it (`web_places.rs`), as in
-- `web_fights`. (Kept when it's deleted here, until it's gone there.)
CREATE TABLE web_places (
  "place_id" TEXT NOT NULL,
  "host" TEXT NOT NULL, -- web:<address>, as in remote_links
  "kind" TEXT NOT NULL, -- settlement / faction
  "agreed" TEXT NOT NULL,
  PRIMARY KEY (place_id, host)
);
