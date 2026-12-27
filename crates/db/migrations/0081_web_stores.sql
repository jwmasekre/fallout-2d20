-- 8.7.0: stores that players visit on the web. What the store was when this
-- database and the web server last agreed on it: what differs there since then
-- was traded on the web.
CREATE TABLE web_stores (
  "store_id" TEXT NOT NULL REFERENCES stores (id) ON DELETE CASCADE,
  "host" TEXT NOT NULL, -- web:<address>, as in remote_links
  "agreed" TEXT NOT NULL, -- `store_text`
  PRIMARY KEY (store_id, host)
);
