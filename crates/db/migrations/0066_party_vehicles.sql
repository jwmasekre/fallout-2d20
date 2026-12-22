-- 5.2.0: vehicles a party or one of its characters owns, and what can be done
-- to them. The five mods are Royal Flush's; sourcebook 2 is the player's own.
CREATE TABLE vehicle_mods (
  "id" TEXT PRIMARY KEY, -- uuid; a short name for the books'
  "sourcebook_id" INTEGER NOT NULL REFERENCES sourcebooks (id),
  "page" INTEGER,
  "sort" INTEGER NOT NULL DEFAULT 0,
  "name" TEXT NOT NULL,
  "data" TEXT NOT NULL -- json: fallout_core::vehicle::Mod
);
CREATE TABLE party_vehicles (
  "id" TEXT PRIMARY KEY, -- uuid; its trunk is the store with the same id
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "owner_id" TEXT REFERENCES characters (id) ON DELETE SET NULL, -- none: the party's
  "name" TEXT NOT NULL,
  "visible" INTEGER NOT NULL DEFAULT 1, -- players in a hosted game see it
  "state" TEXT NOT NULL, -- json: fallout_core::vehicle::Owned
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT INTO vehicle_mods (id, sourcebook_id, page, sort, name, data) VALUES ('cargo_capacity', 7, 141, 0, 'Cargo Capacity', '{"name": "Cargo Capacity", "about": "A reinforced trunk and roof bars. In Markleeville it gives a vehicle without cargo space Cargo 100 (p. 163).", "effects": ["+100 Cargo"], "weapon": null, "cost": 100}');
INSERT INTO vehicle_mods (id, sourcebook_id, page, sort, name, data) VALUES ('regulator', 7, 141, 1, 'Fusion Core Regulator', '{"name": "Fusion Core Regulator", "about": "A power regulator out of a derelict Vertibird.", "effects": ["Gain High-Quality Engine"], "weapon": null, "cost": 100}');
INSERT INTO vehicle_mods (id, sourcebook_id, page, sort, name, data) VALUES ('tune_up', 7, 141, 2, 'Tune-Up', '{"name": "Tune-Up", "about": "General improvements.", "effects": ["Ignores the first complication rolled each scene"], "weapon": null, "cost": 100}');
INSERT INTO vehicle_mods (id, sourcebook_id, page, sort, name, data) VALUES ('high_performance', 7, 163, 3, 'High-Performance', '{"name": "High-Performance", "about": "A tweaked engine.", "effects": ["Gain High-Performance"], "weapon": null, "cost": 100}');
INSERT INTO vehicle_mods (id, sourcebook_id, page, sort, name, data) VALUES ('risky', 7, 163, 4, 'Risky Alteration', '{"name": "Risky Alteration", "about": "Motorbikes only. Faster, but not to be trusted.", "effects": ["3 Speed", "90 mph", "Gain Unreliable"], "weapon": null, "cost": 100}');
