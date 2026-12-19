-- 0016_laser_rifle_two_mods
-- Former Enclave Soldier's Laser Rifle is a Laser Gun with the Long barrel
-- and the Standard stock. A background gives a weapon several mods by
-- listing it once per mod (like the Marksman's Hunting Rifle); the
-- inventory merges the rows into one weapon with all the mods. Both Laser
-- Gun rows point at the Assault Rifle, which points back at the first, so
-- the choice is "Laser Rifle (both rows) or Assault Rifle". Safe to run twice.

INSERT INTO background_weapons (background_id, weapon_id, mod_id, alt_id)
SELECT b.id, w.id, m.id,
       (SELECT x.id FROM background_weapons x WHERE x.background_id = b.id
          AND x.weapon_id = (SELECT id FROM weapons WHERE name = 'Assault Rifle' AND sourcebook_id = 1))
FROM backgrounds b, weapons w, weapon_mods m
WHERE b.name = 'Former Enclave Soldier' AND b.sourcebook_id = 7
  AND w.name = 'Laser Gun' AND w.sourcebook_id = 1
  AND m.name = 'Standard'
  AND NOT EXISTS (SELECT 1 FROM background_weapons x WHERE x.background_id = b.id AND x.weapon_id = w.id AND x.mod_id = m.id);

UPDATE backgrounds SET misc = '[]'
WHERE name = 'Former Enclave Soldier' AND sourcebook_id = 7;
