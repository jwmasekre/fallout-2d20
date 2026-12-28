-- 8.16.0: what the app remembers about the GM's own items, besides the items
-- themselves. `kind` is the table the item is in. The items have negative ids,
-- so that they never take one that a later update gives to a book's.
CREATE TABLE own_items (
  kind TEXT NOT NULL,
  item_id INTEGER NOT NULL,
  secret INTEGER NOT NULL DEFAULT 0, -- only the GM hands it out
  PRIMARY KEY (kind, item_id)
) WITHOUT ROWID;
