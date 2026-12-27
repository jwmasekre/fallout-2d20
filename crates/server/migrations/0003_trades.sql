-- What players asked for in a store (8.7.0). Goods are (Stock::key, how many)
-- as JSON; the names are as they were then.
CREATE TABLE trades (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  once TEXT NOT NULL UNIQUE, -- the page's own name for it: sent again, it's the same one
  store_id TEXT NOT NULL,
  store TEXT NOT NULL,
  character_id TEXT NOT NULL,
  character TEXT NOT NULL,
  buy TEXT NOT NULL,
  sell TEXT NOT NULL,
  note TEXT NOT NULL,
  summary TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('pending', 'approved', 'declined')),
  caps INTEGER NOT NULL DEFAULT 0, -- what they paid; below 0, what they got
  message TEXT NOT NULL DEFAULT '', -- from the GM
  created INTEGER NOT NULL,
  decided INTEGER
);
CREATE INDEX idx_trades_character ON trades (character_id);
