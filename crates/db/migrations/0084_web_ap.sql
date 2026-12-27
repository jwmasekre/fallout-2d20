-- 8.10.0: a party's action points on the web. What they were when this database
-- and the web server last agreed: what differs there since then was changed on
-- the web.
CREATE TABLE web_ap (
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "host" TEXT NOT NULL, -- web:<address>, as in remote_links
  "players" INTEGER NOT NULL,
  "gm" INTEGER NOT NULL,
  PRIMARY KEY (party_id, host)
);
