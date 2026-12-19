-- 0013_new_vegas_pack_items
-- Fills the gaps left in the New Vegas packs by 0012:
-- * Insured Delivery: the "Grenade Rifle" is the Pump-action Grenade
--   Launcher; the choice is now a real one (it with 4+2CD 40mm grenades, or
--   a 9mm SMG with 24+4CD 9mm rounds).
-- * Dusters: a New Vegas copy of the core Knuckles (same stats, quality and
--   mods); Omerta chooses a Combat Knife or Dusters.
-- * White Glove Society Mask: a New Vegas copy of the core Formal Hat (same
--   stats, coverage and mods), given by the White Glove Society pack.
-- Binoculars and the package stay as notes. Safe to run twice.

-- ---- Dusters
INSERT INTO weapons (name, type, dam, dtype, rate, range, wgt, cost, rarity, ammo, sourcebook_id)
SELECT 'Dusters', type, dam, dtype, rate, range, wgt, cost, rarity, ammo, 6 FROM weapons
WHERE name = 'Knuckles' AND sourcebook_id = 1
  AND NOT EXISTS (SELECT 1 FROM weapons WHERE name = 'Dusters');
INSERT INTO weapon_quals (weapon_id, qual_id, qual_val)
SELECT (SELECT id FROM weapons WHERE name = 'Dusters'), q.qual_id, q.qual_val FROM weapon_quals q
WHERE q.weapon_id = (SELECT id FROM weapons WHERE name = 'Knuckles' AND sourcebook_id = 1)
  AND NOT EXISTS (SELECT 1 FROM weapon_quals x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Dusters') AND x.qual_id = q.qual_id);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val)
SELECT (SELECT id FROM weapons WHERE name = 'Dusters'), e.effect_id, e.effect_val FROM weapon_effects e
WHERE e.weapon_id = (SELECT id FROM weapons WHERE name = 'Knuckles' AND sourcebook_id = 1)
  AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Dusters') AND x.effect_id = e.effect_id);
INSERT INTO weapon_slot_available (weapon_id, slot_id)
SELECT (SELECT id FROM weapons WHERE name = 'Dusters'), s.slot_id FROM weapon_slot_available s
WHERE s.weapon_id = (SELECT id FROM weapons WHERE name = 'Knuckles' AND sourcebook_id = 1)
  AND NOT EXISTS (SELECT 1 FROM weapon_slot_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Dusters') AND x.slot_id = s.slot_id);
INSERT INTO weapon_mod_available (weapon_id, mod_id)
SELECT (SELECT id FROM weapons WHERE name = 'Dusters'), m.mod_id FROM weapon_mod_available m
WHERE m.weapon_id = (SELECT id FROM weapons WHERE name = 'Knuckles' AND sourcebook_id = 1)
  AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Dusters') AND x.mod_id = m.mod_id);

-- ---- White Glove Society Mask
INSERT INTO apparel (name, type, dog, phys_dr, enrg_dr, rads_dr, eff, wgt, cost, rarity, base_health, sourcebook_id)
SELECT 'White Glove Society Mask', type, dog, phys_dr, enrg_dr, rads_dr, eff, wgt, cost, rarity, base_health, 6 FROM apparel
WHERE name = 'Formal Hat' AND sourcebook_id = 1
  AND NOT EXISTS (SELECT 1 FROM apparel WHERE name = 'White Glove Society Mask');
INSERT INTO apparel_covers (apparel_id, location_id)
SELECT (SELECT id FROM apparel WHERE name = 'White Glove Society Mask'), c.location_id FROM apparel_covers c
WHERE c.apparel_id = (SELECT id FROM apparel WHERE name = 'Formal Hat' AND sourcebook_id = 1)
  AND NOT EXISTS (SELECT 1 FROM apparel_covers x WHERE x.apparel_id = (SELECT id FROM apparel WHERE name = 'White Glove Society Mask') AND x.location_id = c.location_id);
INSERT INTO apparel_slot_available (apparel_id, slot_id)
SELECT (SELECT id FROM apparel WHERE name = 'White Glove Society Mask'), s.slot_id FROM apparel_slot_available s
WHERE s.apparel_id = (SELECT id FROM apparel WHERE name = 'Formal Hat' AND sourcebook_id = 1)
  AND NOT EXISTS (SELECT 1 FROM apparel_slot_available x WHERE x.apparel_id = (SELECT id FROM apparel WHERE name = 'White Glove Society Mask') AND x.slot_id = s.slot_id);
INSERT INTO apparel_mod_available (apparel_id, mod_id)
SELECT (SELECT id FROM apparel WHERE name = 'White Glove Society Mask'), m.mod_id FROM apparel_mod_available m
WHERE m.apparel_id = (SELECT id FROM apparel WHERE name = 'Formal Hat' AND sourcebook_id = 1)
  AND NOT EXISTS (SELECT 1 FROM apparel_mod_available x WHERE x.apparel_id = (SELECT id FROM apparel WHERE name = 'White Glove Society Mask') AND x.mod_id = m.mod_id);

INSERT INTO background_apparel (background_id, apparel_id, alt_id)
SELECT b.id, a.id, NULL FROM backgrounds b, apparel a
WHERE b.name = 'White Glove Society' AND b.sourcebook_id = 6 AND a.name = 'White Glove Society Mask'
  AND NOT EXISTS (SELECT 1 FROM background_apparel x WHERE x.background_id = b.id AND x.apparel_id = a.id);
UPDATE backgrounds SET misc = '["Food rolls: you may re-roll any non-meat items"]'
WHERE name = 'White Glove Society' AND sourcebook_id = 6;

-- ---- Omerta: Combat Knife or Dusters
INSERT INTO background_weapons (background_id, weapon_id, mod_id, alt_id)
SELECT b.id, w.id, NULL, NULL FROM backgrounds b, weapons w
WHERE b.name = 'Omerta' AND b.sourcebook_id = 6 AND w.name IN ('Combat Knife', 'Dusters')
  AND NOT EXISTS (SELECT 1 FROM background_weapons x WHERE x.background_id = b.id AND x.weapon_id = w.id);
UPDATE background_weapons
SET alt_id = (SELECT x.id FROM background_weapons x JOIN weapons w ON w.id = x.weapon_id
              WHERE x.background_id = background_weapons.background_id
                AND w.name = CASE (SELECT name FROM weapons WHERE id = background_weapons.weapon_id)
                             WHEN 'Combat Knife' THEN 'Dusters' ELSE 'Combat Knife' END)
WHERE background_id = (SELECT id FROM backgrounds WHERE name = 'Omerta' AND sourcebook_id = 6)
  AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Combat Knife', 'Dusters'));
UPDATE backgrounds SET misc = '["50 caps worth of chips for the Gomorrah","Beverage roll: re-roll any non-alcoholic drinks"]'
WHERE name = 'Omerta' AND sourcebook_id = 6;

-- ---- Insured Delivery: Pump-action Grenade Launcher or 9mm SMG
INSERT INTO background_weapons (background_id, weapon_id, mod_id, alt_id)
SELECT b.id, w.id, NULL, NULL FROM backgrounds b, weapons w
WHERE b.name = 'Insured Delivery' AND b.sourcebook_id = 6 AND w.name IN ('Pump-action Grenade Launcher', '9mm SMG')
  AND NOT EXISTS (SELECT 1 FROM background_weapons x WHERE x.background_id = b.id AND x.weapon_id = w.id);
UPDATE background_weapons
SET alt_id = (SELECT x.id FROM background_weapons x JOIN weapons w ON w.id = x.weapon_id
              WHERE x.background_id = background_weapons.background_id
                AND w.name = CASE (SELECT name FROM weapons WHERE id = background_weapons.weapon_id)
                             WHEN '9mm SMG' THEN 'Pump-action Grenade Launcher' ELSE '9mm SMG' END)
WHERE background_id = (SELECT id FROM backgrounds WHERE name = 'Insured Delivery' AND sourcebook_id = 6)
  AND weapon_id IN (SELECT id FROM weapons WHERE name IN ('Pump-action Grenade Launcher', '9mm SMG'));
INSERT INTO background_ammo (ammo_id, quantity, bg_weapon_id)
SELECT (SELECT id FROM ammo WHERE name = '40mm Grenade'), '4+2CD', x.id FROM background_weapons x JOIN weapons w ON w.id = x.weapon_id
WHERE x.background_id = (SELECT id FROM backgrounds WHERE name = 'Insured Delivery' AND sourcebook_id = 6)
  AND w.name = 'Pump-action Grenade Launcher'
  AND NOT EXISTS (SELECT 1 FROM background_ammo a WHERE a.bg_weapon_id = x.id);
INSERT INTO background_ammo (ammo_id, quantity, bg_weapon_id)
SELECT (SELECT id FROM ammo WHERE name = '9mm'), '24+4CD', x.id FROM background_weapons x JOIN weapons w ON w.id = x.weapon_id
WHERE x.background_id = (SELECT id FROM backgrounds WHERE name = 'Insured Delivery' AND sourcebook_id = 6)
  AND w.name = '9mm SMG'
  AND NOT EXISTS (SELECT 1 FROM background_ammo a WHERE a.bg_weapon_id = x.id);
UPDATE backgrounds SET misc = '["A Package"]'
WHERE name = 'Insured Delivery' AND sourcebook_id = 6;
