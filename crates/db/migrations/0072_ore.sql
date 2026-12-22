-- 6.4.0: mining (Wanderer's Guide p. 94). Ore is gear that can't be sold; it's
-- smelted at a chemistry station (fallout_core::mining). Coal is found as the
-- material.
INSERT INTO gear (name, eff, wgt, cost, rarity, sourcebook_id) VALUES
  ('Aluminum Ore', '["Smelts into aluminum at a chemistry station"]', 1, 0, NULL, 4),
  ('Copper Ore', '["Smelts into copper at a chemistry station"]', 1, 0, NULL, 4),
  ('Crystal Ore', '["Smelts into crystal at a chemistry station"]', 1, 0, NULL, 4),
  ('Gold Ore', '["Smelts into gold at a chemistry station"]', 1, 0, NULL, 4),
  ('Iron Ore', '["Smelts into 2CD iron at a chemistry station"]', 1, 0, NULL, 4),
  ('Silver Ore', '["Smelts into silver at a chemistry station"]', 1, 0, NULL, 4),
  ('Uranium Ore', '["Smelts into nuclear material at a chemistry station"]', 1, 0, NULL, 4);
INSERT INTO page_refs (kind, item_id, sourcebook_id, page)
  SELECT 'gear', id, 4, 94 FROM gear WHERE sourcebook_id = 4 AND name LIKE '% Ore';

INSERT INTO loot_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES
  ('wanderers_ore', 'Ore', 'loot', 4, 94, '1d20', 'In mines, caves and rocky ground; anywhere else there is none to roll for. Each arm of Excavator power armor adds 2 CD to what''s found. Smelt it under crafting.',
    (SELECT max(sort) + 1 FROM loot_tables WHERE category = 'loot'));
INSERT INTO loot_rows (table_id, low, high, kind, item_id, quantity, label) VALUES
  ('wanderers_ore', 1, 3, 'gear', (SELECT id FROM gear WHERE name = 'Aluminum Ore' AND sourcebook_id = 4), '2+3CD', ''),
  ('wanderers_ore', 4, 7, 'materials', NULL, '1+2CD', 'Coal'),
  ('wanderers_ore', 8, 10, 'gear', (SELECT id FROM gear WHERE name = 'Copper Ore' AND sourcebook_id = 4), '2+3CD', ''),
  ('wanderers_ore', 11, 11, 'gear', (SELECT id FROM gear WHERE name = 'Crystal Ore' AND sourcebook_id = 4), '2+3CD', ''),
  ('wanderers_ore', 12, 12, 'gear', (SELECT id FROM gear WHERE name = 'Gold Ore' AND sourcebook_id = 4), '1+2CD', ''),
  ('wanderers_ore', 13, 16, 'gear', (SELECT id FROM gear WHERE name = 'Iron Ore' AND sourcebook_id = 4), '3+4CD', ''),
  ('wanderers_ore', 17, 19, 'gear', (SELECT id FROM gear WHERE name = 'Silver Ore' AND sourcebook_id = 4), '1+2CD', ''),
  ('wanderers_ore', 20, 20, 'gear', (SELECT id FROM gear WHERE name = 'Uranium Ore' AND sourcebook_id = 4), '1+1CD', '');
