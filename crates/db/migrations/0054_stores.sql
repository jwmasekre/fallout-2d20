-- 3.6.0: storefronts. The original schema's storefronts / store_inventory were
-- never used: one stock row per store, and no name, type or prices.
DROP TABLE storefronts;
DROP TABLE store_inventory;

CREATE TABLE stores (
  "id" TEXT PRIMARY KEY, -- uuid
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "name" TEXT NOT NULL,
  "keeper" TEXT NOT NULL DEFAULT '',
  "kind" TEXT NOT NULL, -- general / armor / weapons / food / clothing / medical
  "size" INTEGER NOT NULL, -- 0 traveling merchant, 1 stand, 2 shop, 3 emporium
  "office" INTEGER NOT NULL DEFAULT 0, -- Settler's Guide p. 49: counts as one Income higher
  "max_rarity" INTEGER NOT NULL,
  "caps" INTEGER NOT NULL DEFAULT 0,
  "price_percent" INTEGER NOT NULL DEFAULT 100,
  "notes" TEXT NOT NULL DEFAULT '',
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX idx_stores_party ON stores (party_id);

CREATE TABLE store_stock (
  "id" INTEGER PRIMARY KEY,
  "store_id" TEXT NOT NULL REFERENCES stores (id) ON DELETE CASCADE,
  "kind" TEXT NOT NULL, -- the table item_id is in, or materials (item_id 0-2), text
  "item_id" INTEGER,
  "label" TEXT NOT NULL DEFAULT '', -- text: what it is
  "mods" TEXT NOT NULL DEFAULT '[]', -- weapon_mods ids on it
  "for_item" INTEGER, -- a loose mod: what it's made for
  "quantity" INTEGER NOT NULL,
  "price" INTEGER, -- each; none: the book's, with the store's percentage
  "special" INTEGER NOT NULL DEFAULT 0 -- from an availability roll
);
CREATE INDEX idx_store_stock_store ON store_stock (store_id);

-- Core p. 172: every book and magazine costs 100 and has rarity 3.
UPDATE consumables SET cost = 100, rarity = 3 WHERE type = 5 AND sourcebook_id = 1 AND cost = 0;

-- Prices and rarities that differed from the core rulebook's tables.
UPDATE weapons SET cost = 144, rarity = 2 WHERE name = 'Assault Rifle' AND sourcebook_id = 1;
UPDATE weapons SET cost = 15 WHERE name = 'Baton' AND sourcebook_id = 1;
UPDATE weapons SET cost = 10, rarity = 0 WHERE name = 'Walking Cane' AND sourcebook_id = 1;
UPDATE weapons SET cost = 135 WHERE name = 'Plasma Grenade' AND sourcebook_id = 1;
UPDATE ammo SET cost = 135 WHERE name = 'Plasma Grenade' AND sourcebook_id = 1;
UPDATE consumables SET cost = 8 WHERE name = 'Mutfruit Juice' AND sourcebook_id = 1;
UPDATE consumables SET cost = 200 WHERE name = 'Stimpak Diffuser' AND sourcebook_id = 1;
UPDATE apparel SET cost = 145 WHERE name IN ('Combat, Heavy Left Arm', 'Combat, Heavy Right Arm') AND sourcebook_id = 1;
-- The Wanderer's Guide leaves this one's rarity out; the same as hermit crab meat.
UPDATE consumables SET rarity = 3 WHERE name = 'Mega Sloth Meat' AND sourcebook_id = 4;
