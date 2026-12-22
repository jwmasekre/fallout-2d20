-- 4.5.3: a thrown weapon is its own ammunition; the backgrounds that start
-- with one (Molotov Cocktail) gave the weapon but none to throw
INSERT INTO background_ammo (bg_weapon_id, ammo_id, quantity)
SELECT b.id, a.id, '1' FROM background_weapons b
JOIN weapons w ON w.id = b.weapon_id
JOIN ammo a ON a.id = w.ammo AND a.name = w.name
WHERE NOT EXISTS (SELECT 1 FROM background_ammo x WHERE x.bg_weapon_id = b.id);
