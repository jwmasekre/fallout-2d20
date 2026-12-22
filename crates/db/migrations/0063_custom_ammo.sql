-- 4.5.4: what the Custom kinds of ammunition do, from the player's own table.
-- Only fills in kinds with nothing written yet, so edits made in the app stay.
UPDATE ammo SET effects = '["-1CD Dam", "Gain Piercing 2"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('10mm AP', '.308 AP', '.45 AP', '.50 AP', '5.56mm AP', '5mm AP', '14mm AP', '9mm AP', '12.7mm AP');
UPDATE ammo SET effects = '["Gain Piercing 1"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('.38 SWC', '.44 SWC', '.45-70 SWC', '.357 SWC');
UPDATE ammo SET effects = '["Lose Piercing 1", "Gain Vicious", "Gain Debilitating"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('10mm JSP', '.308 JSP', '.45 JSP', '.50 JSP', '5.56mm JSP', '5mm JSP', '14mm JSP', '9mm JSP', '12.7mm JSP');
UPDATE ammo SET effects = '["+1CD Dam", "Lose Piercing 1", "Gain Vicious"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('10mm HP', '.308 HP', '.45 HP', '.50 HP', '5.56mm HP', '5mm HP', '14mm HP', '9mm HP', '12.7mm HP');
UPDATE ammo SET effects = '["+1CD Dam", "Gain Vicious", "Gain Unreliable"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('10mm P+', '.45 P+', '14mm P+', '9mm P+');
UPDATE ammo SET effects = '["Gain Breaking", "Gain Blast"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('.50 Explosive');
UPDATE ammo SET effects = '["Dam Type = Energy", "Gain Persistent"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('.50 Incendiary');
UPDATE ammo SET effects = '["Gain Unreliable"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('10mm Surplus', '.308 Surplus', '.45 Surplus', '.50 Surplus', '5.56mm Surplus', '5mm Surplus', '14mm Surplus', '9mm Surplus', '12.7mm Surplus');
UPDATE ammo SET effects = '["-1CD Dam", "Gain Unreliable 2"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('10mm Junk', '.308 Junk', '.45 Junk', '.50 Junk', '5.56mm Junk', '5mm Junk', '14mm Junk', '9mm Junk', '12.7mm Junk');
UPDATE ammo SET effects = '["-2CD Dam", "Gain Stun"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('Bean Bag');
UPDATE ammo SET effects = '["+1CD Dam", "Gain Vicious"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('Coin shot');
UPDATE ammo SET effects = '["+1CD Dam", "Lose Spread", "+1 Range", "Lose Inaccurate"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('Slug');
UPDATE ammo SET effects = '["-1CD Dam", "Gain Piercing 2"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('Flechette');
UPDATE ammo SET effects = '["+1CD Dam", "Lose Spread", "+1 Range", "Lose Inaccurate", "Against robots or synths or power armor: +5CD instead of +1CD and Energy damage"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('Pulse Slug');
UPDATE ammo SET effects = '["-1CD Dam", "Dam Type = Energy", "Gain Persistent"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('Dragon’s Breath');
UPDATE ammo SET effects = '["+1CD Dam"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('25mm HE Grenade', '40mm HE Grenade', 'HE Missile');
UPDATE ammo SET effects = '["+3CD Dam", "Dam Type = Energy"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('25mm Plasma Grenade', '40mm Plasma Grenade');
UPDATE ammo SET effects = '["Dam Type = Energy", "Against robots or synths or power armor: +3CD"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('25mm Pulse Grenade', '40mm Pulse Grenade');
UPDATE ammo SET effects = '["-1CD Dam", "Dam Type = Energy", "Gain Persistent"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('25mm Incendiary Grenade', '40mm Incendiary Grenade');
UPDATE ammo SET effects = '["Gain Unreliable"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('Homemade Fuel');
UPDATE ammo SET effects = '["+2CD Dam", "Gain Unreliable"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('Overcharged Cell');
UPDATE ammo SET effects = '["-1CD Dam", "Gain Reliable"]'
WHERE sourcebook_id = 2 AND effects = '[]' AND name IN ('.223');

-- .38 fits a .357 with less behind it, but is a pipe gun's usual round: that
-- belongs to the pair, not the round. Added to what the round itself does.
ALTER TABLE ammo_variants ADD COLUMN effects TEXT NOT NULL DEFAULT '[]';
UPDATE ammo_variants SET effects = '["-1CD Dam", "Gain Reliable"]'
WHERE base IN (SELECT id FROM ammo WHERE name = '.357 Magnum')
  AND variant IN (SELECT id FROM ammo WHERE name IN ('.38', '.38 SWC'));
