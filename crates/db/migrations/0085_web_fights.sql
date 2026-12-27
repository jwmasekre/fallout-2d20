-- 8.11.0: fights on the web. Each as it was when this database and the web
-- server last agreed on it (`web_fights.rs`): what differs there since then was
-- done on the web. (Kept when the fight is deleted here, until it's gone there.)
CREATE TABLE web_fights (
  "encounter_id" TEXT NOT NULL,
  "host" TEXT NOT NULL, -- web:<address>, as in remote_links
  "agreed" TEXT NOT NULL,
  PRIMARY KEY (encounter_id, host)
);
