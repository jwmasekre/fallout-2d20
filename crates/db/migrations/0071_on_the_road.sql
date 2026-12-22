-- 6.3.0: on the road.
-- journeys and camps, each as json (fallout_core::journey, ::camp)
CREATE TABLE travels (
  "id" TEXT PRIMARY KEY,
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "kind" TEXT NOT NULL CHECK (kind IN ('journey', 'camp')),
  "state" TEXT NOT NULL,
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX idx_travels_party ON travels (party_id);
-- the optional thirst rules (Royal Flush p. 42), and what dehydration does to
-- someone under them (a bit for each row of fallout_core::needs::DEHYDRATION)
ALTER TABLE parties ADD COLUMN parched INTEGER NOT NULL DEFAULT 0;
ALTER TABLE characters ADD COLUMN dehydration INTEGER NOT NULL DEFAULT 0;

-- camping gear, Royal Flush p. 21
INSERT INTO gear (name, eff, wgt, cost, rarity, sourcebook_id) VALUES
  ('Camping Tent', '["Gives a camp the Shelter trait, for two"]', 10, 30, 2, 7),
  ('Bedroll', '["Gives a camp the Comfortable Bedding trait, for one"]', 5, 15, 1, 7),
  ('Portable Stove', '["Gives a camp the Cooking Station trait","Fuel for 3CD uses"]', 5, 50, 4, 7),
  ('Camouflage Kit', '["Gives a camp the Concealed Site trait, for up to four","Made for one kind of ground (ruins, plains...)"]', 20, 80, 3, 7),
  ('Drip Purifier', '["Gives a camp the Water Source trait once"]', 3, 70, 3, 7),
  ('Critter Traps', '["Gives a camp the Hunting Traps trait once"]', 5, 35, 1, 7),
  ('Camping Kit', '["1 AP when setting up camp, for its tests or for more traits"]', 10, 40, 2, 7);
INSERT INTO consumables (name, type, heals, eff, rads, wgt, cost, rarity, duration, addiction, sourcebook_id) VALUES
  ('Critter Meat', 2, 4, '[]', 1, 0, 8, 1, '0', 0, 7);
INSERT INTO page_refs (kind, item_id, sourcebook_id, page)
  SELECT 'gear', id, 7, 21 FROM gear WHERE sourcebook_id = 7 AND name IN ('Camping Tent', 'Bedroll', 'Portable Stove', 'Camouflage Kit', 'Drip Purifier', 'Critter Traps', 'Camping Kit');
INSERT INTO page_refs (kind, item_id, sourcebook_id, page)
  SELECT 'consumables', id, 7, 21 FROM consumables WHERE sourcebook_id = 7 AND name = 'Critter Meat';

-- who turns up at a camp in the desert, Royal Flush p. 22
INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES
  ('rf_visitors', 'Desert camp visitors', 'camp', 7, 22, '1d20', 'For every eight hours in a camp: 1 combat die, and one more for each odd level it has. On an Effect, roll here.', 13);
INSERT INTO encounter_rows (table_id, low, high, title, text, who) VALUES
  ('rf_visitors', 1, 10, 'Nobody', 'It feels wrong, but the night stays quiet. Rest while you can.', '[]'),
  ('rf_visitors', 11, 12, 'A glint of glass', 'Someone or something watches the camp from a way off, and doesn''t care to come nearer.', '[]'),
  ('rf_visitors', 13, 13, 'Hungry dog', 'Whimpering at the edge of the light. Half starved, but healthy.', '[{"npcs":[["creature","6"]],"count":"1","friendly":true}]'),
  ('rf_visitors', 14, 14, 'Trader', 'Wants shelter, and may trade the party something they need.', '[{"npcs":[["character","34870dd4-ed5b-5435-b382-3fb42de3d1fa"]],"count":"1","friendly":true}]'),
  ('rf_visitors', 15, 15, 'Smiling strangers', 'A few people who are far too cheerful for this place. They ask who the party is and where it''s going, and seem to know already.', '[{"npcs":[["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"~3","friendly":true}]'),
  ('rf_visitors', 16, 16, 'Raiders with a white flag', 'Leather, machetes and a flag of truce. They''re very nervous about something.', '[{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"]],"count":"~3","friendly":true}]'),
  ('rf_visitors', 17, 17, 'A glow in the distance', 'A Glowing One crosses the land with a horde of ferals behind it. They haven''t seen the camp, yet.', '[{"npcs":[["creature","18"]],"count":"1","friendly":false},{"npcs":[["creature","17"]],"count":"~fit","friendly":false}]'),
  ('rf_visitors', 18, 18, 'Father and son', 'A man in leather armor with a big axe, dragging a dead radstag. His son offers to share it for a place at the fire.', '[{"npcs":[["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"2","friendly":true}]'),
  ('rf_visitors', 19, 20, 'Something falls from the sky', 'A shriek, a flash, and an explosion that shakes the ground. Whatever it was came down close by.', '[]');
