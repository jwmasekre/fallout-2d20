-- 4.5.5: pulse rounds do more to robots and power armor only: an extra 4 (slug)
-- or 3 (grenade) combat dice, and the slug's damage is only then both kinds.
-- "Against X: <mod effect>" shows as an asterisk on the weapon's damage or type.
UPDATE ammo SET effects = '["+1CD Dam", "Lose Spread", "+1 Range", "Lose Inaccurate", "Against robots or power armor: +4CD Dam", "Against robots or power armor: Both Physical and Energy"]'
WHERE sourcebook_id = 2 AND name = 'Pulse Slug' AND effects = '["+1CD Dam", "Lose Spread", "+1 Range", "Lose Inaccurate", "Against robots or synths or power armor: +5CD instead of +1CD and Energy damage"]';
UPDATE ammo SET effects = '["Dam Type = Energy", "Against robots or power armor: +3CD Dam"]'
WHERE sourcebook_id = 2 AND name IN ('25mm Pulse Grenade', '40mm Pulse Grenade') AND effects = '["Dam Type = Energy", "Against robots or synths or power armor: +3CD"]';
