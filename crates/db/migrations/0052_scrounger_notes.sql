-- The ammunition table's remarks name the Scrounger perk as the perk list does.
UPDATE loot_rows SET note = replace(note, 'Scavenger adds', 'Scrounger adds') WHERE table_id = 'core_ammo';
