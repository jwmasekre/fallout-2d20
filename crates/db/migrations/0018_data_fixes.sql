-- 0018_data_fixes
-- Fixes from docs/data-gaps.md sections A and C (things the data itself
-- shows; nothing here needs the books). Safe to run twice.

-- ===== A1. mods that share a name across slots: point each weapon at the right one
-- energy weapons take the Automatic barrel (Science), not the small-guns receiver
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT a.weapon_id, (SELECT id FROM weapon_mods WHERE name = 'Automatic' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) FROM weapon_mod_available a WHERE a.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Automatic' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Receiver')) AND a.weapon_id IN (SELECT id FROM weapons WHERE name IN ('Laser Gun', 'Institute Laser', 'Plasma Gun', 'LAER')) AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = a.weapon_id AND x.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Automatic' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')));
DELETE FROM weapon_mod_available WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Automatic' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Receiver')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Laser Gun', 'Institute Laser', 'Plasma Gun', 'LAER'));
UPDATE character_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Automatic' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Automatic' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Receiver')) AND character_weapon_id IN (SELECT id FROM character_weapons WHERE weapon_id IN (SELECT id FROM weapons WHERE name IN ('Laser Gun', 'Institute Laser', 'Plasma Gun', 'LAER')));
UPDATE character_carried_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Automatic' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Automatic' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Receiver')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Laser Gun', 'Institute Laser', 'Plasma Gun', 'LAER'));
UPDATE background_weapons SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Automatic' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Automatic' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Receiver')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Laser Gun', 'Institute Laser', 'Plasma Gun', 'LAER'));
UPDATE core_ranged_loot SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Automatic' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Automatic' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Receiver')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Laser Gun', 'Institute Laser', 'Plasma Gun', 'LAER'));

-- Plasma Caster: Calibrated capacitors
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT a.weapon_id, (SELECT id FROM weapon_mods WHERE name = 'Calibrated' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Capacitors')) FROM weapon_mod_available a WHERE a.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Calibrated' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Receiver')) AND a.weapon_id IN (SELECT id FROM weapons WHERE name IN ('Plasma Caster')) AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = a.weapon_id AND x.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Calibrated' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Capacitors')));
DELETE FROM weapon_mod_available WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Calibrated' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Receiver')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Plasma Caster'));
UPDATE character_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Calibrated' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Capacitors')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Calibrated' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Receiver')) AND character_weapon_id IN (SELECT id FROM character_weapons WHERE weapon_id IN (SELECT id FROM weapons WHERE name IN ('Plasma Caster')));
UPDATE character_carried_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Calibrated' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Capacitors')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Calibrated' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Receiver')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Plasma Caster'));
UPDATE background_weapons SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Calibrated' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Capacitors')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Calibrated' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Receiver')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Plasma Caster'));
UPDATE core_ranged_loot SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Calibrated' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Capacitors')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Calibrated' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Receiver')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Plasma Caster'));

-- Baton (blunt only): the blunt Electrified
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT a.weapon_id, (SELECT id FROM weapon_mods WHERE name = 'Electrified' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blunt')) FROM weapon_mod_available a WHERE a.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Electrified' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blade')) AND a.weapon_id IN (SELECT id FROM weapons WHERE name IN ('Baton')) AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = a.weapon_id AND x.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Electrified' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blunt')));
DELETE FROM weapon_mod_available WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Electrified' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blade')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Baton'));
UPDATE character_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Electrified' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blunt')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Electrified' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blade')) AND character_weapon_id IN (SELECT id FROM character_weapons WHERE weapon_id IN (SELECT id FROM weapons WHERE name IN ('Baton')));
UPDATE character_carried_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Electrified' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blunt')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Electrified' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blade')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Baton'));
UPDATE background_weapons SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Electrified' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blunt')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Electrified' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blade')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Baton'));
UPDATE core_ranged_loot SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Electrified' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blunt')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Electrified' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blade')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Baton'));

-- Tear Gas Launcher: the Extended barrel, not the Ripper's blade
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT a.weapon_id, (SELECT id FROM weapon_mods WHERE name = 'Extended' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) FROM weapon_mod_available a WHERE a.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Extended' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blade')) AND a.weapon_id IN (SELECT id FROM weapons WHERE name IN ('Tear Gas Launcher')) AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = a.weapon_id AND x.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Extended' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')));
DELETE FROM weapon_mod_available WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Extended' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blade')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Tear Gas Launcher'));
UPDATE character_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Extended' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Extended' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blade')) AND character_weapon_id IN (SELECT id FROM character_weapons WHERE weapon_id IN (SELECT id FROM weapons WHERE name IN ('Tear Gas Launcher')));
UPDATE character_carried_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Extended' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Extended' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blade')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Tear Gas Launcher'));
UPDATE background_weapons SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Extended' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Extended' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blade')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Tear Gas Launcher'));
UPDATE core_ranged_loot SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Extended' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Extended' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Blade')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Tear Gas Launcher'));

-- Chainsaw: its own Flamer (Blacksmith), not the plasma barrel
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT a.weapon_id, (SELECT id FROM weapon_mods WHERE name = 'Flamer' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Nozzle')) FROM weapon_mod_available a WHERE a.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Flamer' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) AND a.weapon_id IN (SELECT id FROM weapons WHERE name IN ('Chainsaw')) AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = a.weapon_id AND x.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Flamer' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Nozzle')));
DELETE FROM weapon_mod_available WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Flamer' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Chainsaw'));
UPDATE character_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Flamer' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Nozzle')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Flamer' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) AND character_weapon_id IN (SELECT id FROM character_weapons WHERE weapon_id IN (SELECT id FROM weapons WHERE name IN ('Chainsaw')));
UPDATE character_carried_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Flamer' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Nozzle')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Flamer' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Chainsaw'));
UPDATE background_weapons SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Flamer' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Nozzle')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Flamer' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Chainsaw'));
UPDATE core_ranged_loot SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Flamer' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Nozzle')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Flamer' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Chainsaw'));

-- Crossbow: the Heavy frame, not the .50 cal barrel
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT a.weapon_id, (SELECT id FROM weapon_mods WHERE name = 'Heavy' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Frame')) FROM weapon_mod_available a WHERE a.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Heavy' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) AND a.weapon_id IN (SELECT id FROM weapons WHERE name IN ('Crossbow')) AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = a.weapon_id AND x.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Heavy' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Frame')));
DELETE FROM weapon_mod_available WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Heavy' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Crossbow'));
UPDATE character_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Heavy' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Frame')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Heavy' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) AND character_weapon_id IN (SELECT id FROM character_weapons WHERE weapon_id IN (SELECT id FROM weapons WHERE name IN ('Crossbow')));
UPDATE character_carried_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Heavy' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Frame')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Heavy' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Crossbow'));
UPDATE background_weapons SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Heavy' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Frame')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Heavy' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Crossbow'));
UPDATE core_ranged_loot SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Heavy' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Frame')) WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Heavy' AND slot = (SELECT id FROM weapon_slots WHERE name = 'Barrel')) AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Crossbow'));

-- Gatling Laser: its own Beam Focuser
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT a.weapon_id, (SELECT id FROM weapon_mods WHERE name = 'Beam Focuser (Gatling Laser)') FROM weapon_mod_available a WHERE a.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Beam Focuser (Energy Weapons)') AND a.weapon_id IN (SELECT id FROM weapons WHERE name IN ('Gatling Laser')) AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = a.weapon_id AND x.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Beam Focuser (Gatling Laser)'));
DELETE FROM weapon_mod_available WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Beam Focuser (Energy Weapons)') AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Gatling Laser'));
UPDATE character_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Beam Focuser (Gatling Laser)') WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Beam Focuser (Energy Weapons)') AND character_weapon_id IN (SELECT id FROM character_weapons WHERE weapon_id IN (SELECT id FROM weapons WHERE name IN ('Gatling Laser')));
UPDATE character_carried_weapon_mods SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Beam Focuser (Gatling Laser)') WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Beam Focuser (Energy Weapons)') AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Gatling Laser'));
UPDATE background_weapons SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Beam Focuser (Gatling Laser)') WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Beam Focuser (Energy Weapons)') AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Gatling Laser'));
UPDATE core_ranged_loot SET mod_id = (SELECT id FROM weapon_mods WHERE name = 'Beam Focuser (Gatling Laser)') WHERE mod_id = (SELECT id FROM weapon_mods WHERE name = 'Beam Focuser (Energy Weapons)') AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Gatling Laser'));

-- ===== A2. mods linked to no weapon
-- Knuckles mods
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT w.id, (SELECT id FROM weapon_mods WHERE name = 'Sharp (Knuckles)') FROM weapons w WHERE w.name IN ('Knuckles', 'Dusters') AND (SELECT id FROM weapon_mods WHERE name = 'Sharp (Knuckles)') IS NOT NULL AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = w.id AND x.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Sharp (Knuckles)'));
-- Knuckles mods
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT w.id, (SELECT id FROM weapon_mods WHERE name = 'Bladed (Knuckles)') FROM weapons w WHERE w.name IN ('Knuckles', 'Dusters') AND (SELECT id FROM weapon_mods WHERE name = 'Bladed (Knuckles)') IS NOT NULL AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = w.id AND x.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Bladed (Knuckles)'));
-- (.45-70 Receiver is left unlinked: which weapon it belongs to is a question for the book)

-- ===== A3. mods that backgrounds and loot give but the weapon did not list
-- Ex-knight and Nightkin give a Laser Gun with a Full stock
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT w.id, (SELECT id FROM weapon_mods WHERE name = 'Full (Energy Weapons)') FROM weapons w WHERE w.name IN ('Laser Gun') AND (SELECT id FROM weapon_mods WHERE name = 'Full (Energy Weapons)') IS NOT NULL AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = w.id AND x.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Full (Energy Weapons)'));
-- ranged loot roll 34 gives a Plasma Gun with a Long barrel
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT w.id, (SELECT id FROM weapon_mods WHERE name = 'Long (Energy Weapons)') FROM weapons w WHERE w.name IN ('Plasma Gun') AND (SELECT id FROM weapon_mods WHERE name = 'Long (Energy Weapons)') IS NOT NULL AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = w.id AND x.mod_id = (SELECT id FROM weapon_mods WHERE name = 'Long (Energy Weapons)'));

-- ===== A4. Tranquilizer is Syringer ammo
INSERT INTO ammo_variants (variant, base) SELECT (SELECT id FROM ammo WHERE name = 'Tranquilizer'), (SELECT id FROM ammo WHERE name = 'Syringe') WHERE (SELECT id FROM ammo WHERE name = 'Tranquilizer') IS NOT NULL AND NOT EXISTS (SELECT 1 FROM ammo_variants WHERE variant = (SELECT id FROM ammo WHERE name = 'Tranquilizer') AND base = (SELECT id FROM ammo WHERE name = 'Syringe'));

-- ===== C14. magazine names split at their commas on import
UPDATE consumables SET name = replace(name, '","', ', ') WHERE name LIKE '%","%';

-- ===== C15. robot armor Optics copies that cover Head, not Optics: say so
UPDATE apparel SET name = name || ' (Head)'
WHERE type = (SELECT id FROM apparel_types WHERE name = 'Robot Armor')
  AND name LIKE '% Optics'
  AND id IN (SELECT apparel_id FROM apparel_covers WHERE location_id = (SELECT id FROM body_locations WHERE name = 'Head'))
  AND id NOT IN (SELECT apparel_id FROM apparel_covers WHERE location_id = (SELECT id FROM body_locations WHERE name = 'Optics'));

-- ===== C16. Raider power armor shares names with Raider armor
UPDATE apparel SET name = 'Raider Power Armor ' || substr(name, length('Raider ') + 1)
WHERE type = (SELECT id FROM apparel_types WHERE name = 'Power Armor')
  AND name LIKE 'Raider %' AND name NOT LIKE 'Raider Power Armor %';

-- ===== C17. typos and casing
UPDATE apparel SET name = replace(name, '  ', ' ') WHERE name LIKE '%  %';
UPDATE weapons SET name = 'Aluminum Baseball Bat' WHERE name = 'AluminumBaseball Bat';
UPDATE weapons SET name = 'Pool Cue' WHERE name = 'Pool cue';
UPDATE apparel_mods SET name = 'BioCommMesh' WHERE name = 'Biocommmesh';
UPDATE weapon_mods SET name = 'Boosted Photon Agitator (Gatling Laser)' WHERE name = 'Boosted Photon Agitator (Gatling Gun)';
UPDATE backgrounds SET name = 'Miss Nanny' WHERE name = 'Miss nanny';
UPDATE backgrounds SET name = 'Mister Farmhand' WHERE name = 'Mister farmhand';
UPDATE backgrounds SET name = 'Mister Gutsy' WHERE name = 'Mister gutsy';
UPDATE backgrounds SET name = 'Mister Handy' WHERE name = 'Mister handy';
UPDATE backgrounds SET name = 'Nurse Handy' WHERE name = 'Nurse handy';
UPDATE backgrounds SET name = 'Crimson Caravaneer' WHERE name = 'Crimson caravaneer';
UPDATE backgrounds SET name = 'Fire Brigadier' WHERE name = 'Fire brigadier';
UPDATE backgrounds SET name = 'Protectron X' WHERE name = 'Protectron x';
UPDATE backgrounds SET name = 'US Army Model' WHERE name = 'Us army model';
UPDATE backgrounds SET name = 'Errant Personality' WHERE name = 'Errant personality';
UPDATE backgrounds SET name = 'US Military Model' WHERE name = 'Us military model';
UPDATE backgrounds SET name = 'Caravan Guard' WHERE name = 'Caravan guard';
UPDATE backgrounds SET name = 'Ex-Knight' WHERE name = 'Ex-knight';
UPDATE backgrounds SET name = 'Ex-Scribe' WHERE name = 'Ex-scribe';

-- ===== C18. slot lists: every slot a weapon's or apparel's mods use is one of its slots
INSERT INTO weapon_slot_available (weapon_id, slot_id)
SELECT DISTINCT a.weapon_id, m.slot FROM weapon_mod_available a JOIN weapon_mods m ON m.id = a.mod_id
WHERE m.slot IS NOT NULL
  AND NOT EXISTS (SELECT 1 FROM weapon_slot_available x WHERE x.weapon_id = a.weapon_id AND x.slot_id = m.slot);
INSERT INTO apparel_slot_available (apparel_id, slot_id)
SELECT DISTINCT a.apparel_id, m.slot FROM apparel_mod_available a JOIN apparel_mods m ON m.id = a.mod_id
WHERE m.slot IS NOT NULL
  AND NOT EXISTS (SELECT 1 FROM apparel_slot_available x WHERE x.apparel_id = a.apparel_id AND x.slot_id = m.slot);
-- the Gatling Laser's Muzzle slot only held the generic Beam Focuser, now its own Nozzle mod
DELETE FROM weapon_slot_available
WHERE weapon_id IN (SELECT id FROM weapons WHERE name = 'Gatling Laser')
  AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Muzzle')
  AND NOT EXISTS (SELECT 1 FROM weapon_mod_available a JOIN weapon_mods m ON m.id = a.mod_id
                  WHERE a.weapon_id = weapon_slot_available.weapon_id AND m.slot = weapon_slot_available.slot_id);
-- other slot rows a relinked mod used to account for and nothing uses now (Baton Blade, Chainsaw Barrel, ...) stay:
-- a listed slot with no mods is item 6 of data-gaps.md, for the book.
