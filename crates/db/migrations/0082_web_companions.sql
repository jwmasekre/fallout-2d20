-- 8.8.0: companions and allies on the web. What one was when this database and
-- the web server last agreed on it: what differs there since then, its player
-- did on the web.
CREATE TABLE web_companions (
  "npc_id" TEXT NOT NULL REFERENCES party_npcs (id) ON DELETE CASCADE,
  "host" TEXT NOT NULL, -- web:<address>, as in remote_links
  "agreed" TEXT NOT NULL, -- `companion_text`
  PRIMARY KEY (npc_id, host)
);
