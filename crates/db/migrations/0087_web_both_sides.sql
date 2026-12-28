-- 8.15.0: either side can delete stores and party NPCs. What was last agreed
-- stays when one is deleted here, until it's gone there, as in `web_fights`.
-- (With the reference it went along, and the one on the web looked like a new
-- one.)
CREATE TABLE web_stores_new (
  "store_id" TEXT NOT NULL,
  "host" TEXT NOT NULL, -- web:<address>, as in remote_links
  "agreed" TEXT NOT NULL, -- `store_text`
  PRIMARY KEY (store_id, host)
);
INSERT INTO web_stores_new (store_id, host, agreed) SELECT store_id, host, agreed FROM web_stores;
DROP TABLE web_stores;
ALTER TABLE web_stores_new RENAME TO web_stores;

CREATE TABLE web_companions_new (
  "npc_id" TEXT NOT NULL,
  "host" TEXT NOT NULL, -- web:<address>, as in remote_links
  "agreed" TEXT NOT NULL, -- `companion_text`
  PRIMARY KEY (npc_id, host)
);
INSERT INTO web_companions_new (npc_id, host, agreed) SELECT npc_id, host, agreed FROM web_companions;
DROP TABLE web_companions;
ALTER TABLE web_companions_new RENAME TO web_companions;
