-- 0017_carried_mods
-- Mods a character carries that are not on a weapon or piece of apparel.
-- `weapon_id` / `apparel_id` is the item the mod was picked for in the items
-- window, kept so the inventory can say what it is for; a mod goes on any
-- item that lists it in weapon_mod_available / apparel_mod_available.
-- Rows are merged by (mod, item); quantity is how many.

CREATE TABLE IF NOT EXISTS character_carried_weapon_mods (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "mod_id" INTEGER, -- smallint
  "weapon_id" INTEGER, -- smallint, may be NULL
  "quantity" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE,
FOREIGN KEY (mod_id) REFERENCES weapon_mods (id),
FOREIGN KEY (weapon_id) REFERENCES weapons (id)
);

CREATE TABLE IF NOT EXISTS character_carried_apparel_mods (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "mod_id" INTEGER, -- smallint
  "apparel_id" INTEGER, -- smallint, may be NULL
  "quantity" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE,
FOREIGN KEY (mod_id) REFERENCES apparel_mods (id),
FOREIGN KEY (apparel_id) REFERENCES apparel (id)
);
