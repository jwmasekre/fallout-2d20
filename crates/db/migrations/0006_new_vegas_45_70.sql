-- 0006_new_vegas_45_70
-- New Vegas makes .45-70 official. The custom .45-70 Gov't and .45-70 SWC
-- become variants of it, and weapons that fired .45-70 Gov't fire .45-70.
-- Matched by name, so a database without these rows is left unchanged.

-- SWC: was a variant of Gov't, now of .45-70
UPDATE ammo_variants
SET base = (SELECT id FROM ammo WHERE name = '.45-70' AND sourcebook_id = 6)
WHERE variant = (SELECT id FROM ammo WHERE name = '.45-70 SWC')
  AND base = (SELECT id FROM ammo WHERE name LIKE '.45-70 Gov%')
  AND EXISTS (SELECT 1 FROM ammo WHERE name = '.45-70' AND sourcebook_id = 6);

-- Gov't: now a variant of .45-70
INSERT INTO ammo_variants (variant, base)
SELECT g.id, n.id
FROM ammo g, ammo n
WHERE g.name LIKE '.45-70 Gov%' AND n.name = '.45-70' AND n.sourcebook_id = 6
  AND NOT EXISTS (SELECT 1 FROM ammo_variants v WHERE v.variant = g.id AND v.base = n.id);

-- weapons
UPDATE weapons
SET ammo = (SELECT id FROM ammo WHERE name = '.45-70' AND sourcebook_id = 6)
WHERE ammo = (SELECT id FROM ammo WHERE name LIKE '.45-70 Gov%')
  AND EXISTS (SELECT 1 FROM ammo WHERE name = '.45-70' AND sourcebook_id = 6);
