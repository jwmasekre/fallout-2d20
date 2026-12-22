-- 4.5.0: what each kind of ammunition changes about the weapon it's loaded
-- in, in the words weapon mods use ("+1CD Dam", "Gain Stun"; anything else is
-- a note), and which kind each weapon has loaded (none: its own).
ALTER TABLE ammo ADD COLUMN effects TEXT NOT NULL DEFAULT '[]';
ALTER TABLE character_weapons ADD COLUMN ammo_id INTEGER REFERENCES ammo (id);

-- Core Rulebook p. 93; notes in our words
UPDATE ammo SET effects = '["On an Effect: frenzied, attacks the nearest creature for the rest of the scene"]' WHERE name = 'Berserk' AND sourcebook_id = 1;
UPDATE ammo SET effects = '["Gain Persistent"]' WHERE name = 'Bleed-Out' AND sourcebook_id = 1;
UPDATE ammo SET effects = '["On an Effect: a Bloatfly bursts out when the target dies"]' WHERE name = 'Bloatfly Larva' AND sourcebook_id = 1;
UPDATE ammo SET effects = '["On an Effect: Physical DR -2 for the rest of the scene"]' WHERE name = 'Endangerol' AND sourcebook_id = 1;
UPDATE ammo SET effects = '["Gain Stun"]' WHERE name = 'Lock Joint' AND sourcebook_id = 1;
UPDATE ammo SET effects = '["On an Effect: PER tests are 2 harder, a round per Effect"]' WHERE name = 'Mind Cloud' AND sourcebook_id = 1;
UPDATE ammo SET effects = '["On an Effect: can''t do anything hostile, a round per Effect"]' WHERE name = 'Pax' AND sourcebook_id = 1;
UPDATE ammo SET effects = '["+1CD Dam", "Gain Persistent (Poison)"]' WHERE name = 'Radscorpion Venom' AND sourcebook_id = 1;
UPDATE ammo SET effects = '["On an Effect: must use an action each turn to flee its enemies, a round per Effect"]' WHERE name = 'Yellow Belly' AND sourcebook_id = 1;
-- Wanderer's Guide p. 59
UPDATE ammo SET effects = '["+2CD Dam", "Gain Persistent (Poison)"]' WHERE name = 'Cazadores Sting' AND sourcebook_id = 4;
UPDATE ammo SET effects = '["Gain Freeze"]' WHERE name IN ('Cryo Arrow', 'Cryo Bolt') AND sourcebook_id = 4;
UPDATE ammo SET effects = '["Lose Suppressed", "Gain Blast"]' WHERE name IN ('Explosive Arrow', 'Explosive Bolt') AND sourcebook_id = 4;
UPDATE ammo SET effects = '["Gain Persistent (Energy)"]' WHERE name IN ('Flaming Arrow', 'Flaming Bolt') AND sourcebook_id = 4;
UPDATE ammo SET effects = '["Gain Persistent (Physical)", "Gain Piercing 1"]' WHERE name IN ('Serrated Arrow', 'Serrated Bolt') AND sourcebook_id = 4;
UPDATE ammo SET effects = '["+2CD Dam", "Both Physical and Energy", "Uses the lower of the target''s Physical and Energy DR"]' WHERE name IN ('Plasma Arrow', 'Plasma Bolt') AND sourcebook_id = 4;
UPDATE ammo SET effects = '["Gain Persistent (Poison)"]' WHERE name IN ('Poison Arrow', 'Poison Bolt') AND sourcebook_id = 4;
-- Royal Flush p. 14
UPDATE ammo SET effects = '["+1CD Dam", "Gain Stun", "At 0 HP the target is unconscious, not dead"]' WHERE name = 'Tranquilizer' AND sourcebook_id = 7;

-- Wanderer's Guide p. 74: the crossbow shoots bolts, not arrows
UPDATE weapons SET ammo = (SELECT id FROM ammo WHERE name = 'Crossbow Bolt' AND sourcebook_id = 4)
WHERE name = 'Crossbow' AND sourcebook_id = 4 AND ammo = (SELECT id FROM ammo WHERE name = 'Arrow' AND sourcebook_id = 4);

-- Wanderer's Guide p. 59: plasma cores are for the Gatling Plasma, and no
-- kind of crossbow bolt
DELETE FROM ammo_variants WHERE variant = (SELECT id FROM ammo WHERE name = 'Plasma Core' AND sourcebook_id = 4)
  AND base = (SELECT id FROM ammo WHERE name = 'Crossbow Bolt' AND sourcebook_id = 4);
UPDATE weapons SET ammo = (SELECT id FROM ammo WHERE name = 'Plasma Core' AND sourcebook_id = 4)
WHERE name = 'Gatling Plasma' AND sourcebook_id = 4 AND ammo = (SELECT id FROM ammo WHERE name = 'Plasma Cartridge' AND sourcebook_id = 1);
