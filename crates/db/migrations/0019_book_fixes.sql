-- 0019_book_fixes
-- Answers from the books for docs/data-gaps.md section B. Safe to run twice.

-- ===== 5. core power armor (book table): weight and cost were swapped or wrong
UPDATE apparel SET phys_dr = 6, enrg_dr = 4, rads_dr = 7, base_health = 7, wgt = 14, cost = 50, rarity = 2 WHERE name = 'Raider Power Armor Head' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 8, enrg_dr = 6, rads_dr = 9, base_health = 10, wgt = 22, cost = 100, rarity = 2 WHERE name = 'Raider Power Armor Torso' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 4, enrg_dr = 3, rads_dr = 7, base_health = 7, wgt = 16, cost = 75, rarity = 2 WHERE name = 'Raider Power Armor Left Arm' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 4, enrg_dr = 3, rads_dr = 7, base_health = 7, wgt = 16, cost = 75, rarity = 2 WHERE name = 'Raider Power Armor Right Arm' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 4, enrg_dr = 3, rads_dr = 7, base_health = 7, wgt = 17, cost = 75, rarity = 2 WHERE name = 'Raider Power Armor Left Leg' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 4, enrg_dr = 3, rads_dr = 7, base_health = 7, wgt = 17, cost = 75, rarity = 2 WHERE name = 'Raider Power Armor Right Leg' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 6, enrg_dr = 4, rads_dr = 7, base_health = 7, wgt = 12, cost = 60, rarity = 2 WHERE name = 'T-45 Head' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 8, enrg_dr = 7, rads_dr = 9, base_health = 14, wgt = 20, cost = 140, rarity = 2 WHERE name = 'T-45 Torso' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 4, enrg_dr = 3, rads_dr = 7, base_health = 7, wgt = 15, cost = 100, rarity = 2 WHERE name = 'T-45 Left Arm' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 4, enrg_dr = 3, rads_dr = 7, base_health = 7, wgt = 15, cost = 100, rarity = 2 WHERE name = 'T-45 Right Arm' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 4, enrg_dr = 3, rads_dr = 7, base_health = 7, wgt = 15, cost = 130, rarity = 2 WHERE name = 'T-45 Left Leg' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 4, enrg_dr = 3, rads_dr = 7, base_health = 7, wgt = 15, cost = 130, rarity = 2 WHERE name = 'T-45 Right Leg' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 6, enrg_dr = 5, rads_dr = 7, base_health = 9, wgt = 12, cost = 80, rarity = 3 WHERE name = 'T-51 Head' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 8, enrg_dr = 7, rads_dr = 9, base_health = 18, wgt = 20, cost = 180, rarity = 3 WHERE name = 'T-51 Torso' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 5, enrg_dr = 4, rads_dr = 7, base_health = 9, wgt = 15, cost = 130, rarity = 3 WHERE name = 'T-51 Left Arm' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 5, enrg_dr = 4, rads_dr = 7, base_health = 9, wgt = 15, cost = 130, rarity = 3 WHERE name = 'T-51 Right Arm' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 5, enrg_dr = 4, rads_dr = 7, base_health = 9, wgt = 15, cost = 130, rarity = 3 WHERE name = 'T-51 Left Leg' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 5, enrg_dr = 4, rads_dr = 7, base_health = 9, wgt = 15, cost = 130, rarity = 3 WHERE name = 'T-51 Right Leg' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 7, enrg_dr = 6, rads_dr = 7, base_health = 10, wgt = 12, cost = 130, rarity = 4 WHERE name = 'T-60 Head' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 9, enrg_dr = 8, rads_dr = 9, base_health = 21, wgt = 20, cost = 250, rarity = 4 WHERE name = 'T-60 Torso' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 6, enrg_dr = 5, rads_dr = 7, base_health = 10, wgt = 15, cost = 170, rarity = 4 WHERE name = 'T-60 Left Arm' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 6, enrg_dr = 5, rads_dr = 7, base_health = 10, wgt = 15, cost = 170, rarity = 4 WHERE name = 'T-60 Right Arm' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 6, enrg_dr = 5, rads_dr = 7, base_health = 10, wgt = 15, cost = 170, rarity = 4 WHERE name = 'T-60 Left Leg' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 6, enrg_dr = 5, rads_dr = 7, base_health = 10, wgt = 15, cost = 170, rarity = 4 WHERE name = 'T-60 Right Leg' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 8, enrg_dr = 7, rads_dr = 7, base_health = 12, wgt = 12, cost = 140, rarity = 5 WHERE name = 'X-01 Head' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 10, enrg_dr = 8, rads_dr = 9, base_health = 24, wgt = 20, cost = 280, rarity = 5 WHERE name = 'X-01 Torso' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 7, enrg_dr = 6, rads_dr = 7, base_health = 12, wgt = 15, cost = 200, rarity = 5 WHERE name = 'X-01 Left Arm' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 7, enrg_dr = 6, rads_dr = 7, base_health = 12, wgt = 15, cost = 200, rarity = 5 WHERE name = 'X-01 Right Arm' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 7, enrg_dr = 6, rads_dr = 7, base_health = 12, wgt = 15, cost = 200, rarity = 5 WHERE name = 'X-01 Left Leg' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET phys_dr = 7, enrg_dr = 6, rads_dr = 7, base_health = 12, wgt = 15, cost = 200, rarity = 5 WHERE name = 'X-01 Right Leg' AND sourcebook_id = 1 AND type = (SELECT id FROM apparel_types WHERE name = 'Power Armor');
UPDATE apparel SET wgt = 150, cost = 4500, rarity = 4 WHERE name = 'Power Armor Frame' AND sourcebook_id = 1;

-- ===== 6. slots that should not be there
DELETE FROM weapon_slot_available WHERE weapon_id IN (SELECT id FROM weapons WHERE name = 'Gauss Rifle') AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Magazine');
DELETE FROM weapon_slot_available WHERE weapon_id IN (SELECT id FROM weapons WHERE name = 'Gamma Gun') AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Barrel');
DELETE FROM weapon_slot_available WHERE weapon_id IN (SELECT id FROM weapons WHERE name = 'Fat Man') AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Barrel');
DELETE FROM weapon_slot_available WHERE weapon_id IN (SELECT id FROM weapons WHERE name = 'Fat Man') AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Sights');
DELETE FROM weapon_slot_available WHERE weapon_id IN (SELECT id FROM weapons WHERE name = 'Fat Man') AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Muzzle');
DELETE FROM weapon_slot_available WHERE weapon_id IN (SELECT id FROM weapons WHERE name = 'Flamer') AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Sights');
DELETE FROM weapon_slot_available WHERE weapon_id IN (SELECT id FROM weapons WHERE name = 'Flamer') AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Muzzle');
DELETE FROM weapon_slot_available WHERE weapon_id IN (SELECT id FROM weapons WHERE name = 'Heavy Incinerator') AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Barrel');
DELETE FROM weapon_slot_available WHERE weapon_id IN (SELECT id FROM weapons WHERE name = 'Heavy Incinerator') AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Sights');
DELETE FROM weapon_slot_available WHERE weapon_id IN (SELECT id FROM weapons WHERE name = 'Heavy Incinerator') AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Muzzle');
DELETE FROM weapon_slot_available WHERE weapon_id IN (SELECT id FROM weapons WHERE name = '12.7mm SMG') AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Grip');
DELETE FROM weapon_slot_available WHERE weapon_id IN (SELECT id FROM weapons WHERE name = 'Tear Gas Launcher') AND slot_id = (SELECT id FROM weapon_slots WHERE name = 'Receiver');
-- the Plasma Gun takes the Laser Gun's grip
INSERT INTO weapon_mod_available (weapon_id, mod_id)
SELECT p.id, a.mod_id FROM weapons p, weapon_mod_available a JOIN weapon_mods m ON m.id = a.mod_id
WHERE p.name = 'Plasma Gun' AND a.weapon_id = (SELECT id FROM weapons WHERE name = 'Laser Gun')
  AND m.slot = (SELECT id FROM weapon_slots WHERE name = 'Grip')
  AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = p.id AND x.mod_id = a.mod_id);
INSERT INTO weapon_slot_available (weapon_id, slot_id)
SELECT id, (SELECT id FROM weapon_slots WHERE name = 'Grip') FROM weapons w WHERE name = 'Plasma Gun'
  AND NOT EXISTS (SELECT 1 FROM weapon_slot_available x WHERE x.weapon_id = w.id AND x.slot_id = (SELECT id FROM weapon_slots WHERE name = 'Grip'));

-- ===== 10. the Mesmetron uses Fusion Cells
UPDATE weapons SET ammo = (SELECT id FROM ammo WHERE name = 'Fusion Cell') WHERE name = 'Mesmetron';

-- ===== 11. BBs for the Red Ryder BB Gun (Custom)
INSERT INTO ammo (name, roll_quantity, wgt, cost, rarity, sourcebook_id)
SELECT 'BB', '14+7CD', 0, 1, 0, 2 WHERE NOT EXISTS (SELECT 1 FROM ammo WHERE name = 'BB');
UPDATE weapons SET ammo = (SELECT id FROM ammo WHERE name = 'BB') WHERE name = 'Red Ryder BB Gun' AND ammo IS NULL;

-- ===== 9. a background gun with no ammo comes with one roll of its ammo
INSERT INTO background_ammo (ammo_id, quantity, bg_weapon_id)
SELECT w.ammo, a.roll_quantity, b.id
FROM background_weapons b
JOIN weapons w ON w.id = b.weapon_id
JOIN ammo a ON a.id = w.ammo
JOIN skills s ON s.id = w.type
WHERE s.name IN ('Small Guns', 'Energy Weapons', 'Big Guns')
  AND b.id = (SELECT MIN(b2.id) FROM background_weapons b2 WHERE b2.background_id = b.background_id AND b2.weapon_id = b.weapon_id)
  AND NOT EXISTS (SELECT 1 FROM background_ammo x JOIN background_weapons b3 ON b3.id = x.bg_weapon_id
                  WHERE b3.background_id = b.background_id AND b3.weapon_id = b.weapon_id);

-- ===== 12. armor loot roll 16: Vault-Tec Head
INSERT INTO core_armor_loot (roll_value, apparel_id)
SELECT 16, (SELECT id FROM apparel WHERE name = 'Vault-Tec Head')
WHERE NOT EXISTS (SELECT 1 FROM core_armor_loot WHERE roll_value = 16);

-- ===== 13. Inaccurate
UPDATE qualities SET description = 'The character cannot Aim before attacking with this weapon' WHERE name = 'Inaccurate';
