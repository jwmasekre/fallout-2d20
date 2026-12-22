-- 4.1.0: random encounter tables from the core book, the GM's Toolkit, Winter
-- of Atom and Royal Flush. Results are in our own words. The original schema's
-- encounter_tables was never used.
DROP TABLE encounter_tables;

CREATE TABLE encounter_tables (
  "id" TEXT PRIMARY KEY,
  "name" TEXT NOT NULL,
  "category" TEXT NOT NULL, -- travel / camp / places / complications
  "sourcebook_id" INTEGER NOT NULL, -- 100: the GM's Toolkit, which has no items of its own
  "page" INTEGER,
  "dice" TEXT NOT NULL, -- 1d20, or deck: 52 cards, ace to king of clubs, hearts, spades, diamonds
  "note" TEXT NOT NULL DEFAULT '',
  "sort" INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE encounter_rows (
  "id" INTEGER PRIMARY KEY,
  "table_id" TEXT NOT NULL REFERENCES encounter_tables (id) ON DELETE CASCADE,
  "low" INTEGER NOT NULL,
  "high" INTEGER NOT NULL,
  "title" TEXT NOT NULL,
  "text" TEXT NOT NULL DEFAULT '',
  -- json: [{"npcs": [[kind, id], ...], "count", "friendly"}], the first NPC unless
  -- another is picked. count: dice, "pcs" / "pcs+1" / "3xpcs", or with a ~ our own
  -- number where the book gives none ("~fit": enough for an average fight)
  "who" TEXT NOT NULL DEFAULT '[]',
  "target" TEXT, -- roll on this table next
  "times" INTEGER NOT NULL DEFAULT 1, -- how often
  "repeats" INTEGER NOT NULL DEFAULT 0 -- the same result twice stands (animosity)
);
CREATE INDEX idx_encounter_rows_table ON encounter_rows (table_id);

-- the encounter deck: cards drawn or set aside, per party
CREATE TABLE encounter_decks (
  "party_id" TEXT PRIMARY KEY REFERENCES parties (id) ON DELETE CASCADE,
  "out" TEXT NOT NULL DEFAULT '[]' -- json: card numbers
);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('core_commonwealth', 'The Commonwealth', 'travel', 1, 308, '1d20', 'When the party rests or travels.', 0);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('core_commonwealth', 1, 2, 'Raiders in the shanties', 'Raiders hold a few huts and shout their demands at whoever passes.', '[{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"],["character","7762ff9b-2193-5639-acee-9fd926e33eed"],["character","c056a8d5-a4b2-5f27-85f1-344f72992e0a"],["character","932338a6-d964-57b5-be4a-116f520c2ad3"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('core_commonwealth', 3, 4, 'Merchant on the run', 'A wandering merchant is fleeing bloatflies. Save them for a small discount or one item.', '[{"npcs":[["creature","2"]],"count":"~fit","friendly":false},{"npcs":[["character","34870dd4-ed5b-5435-b382-3fb42de3d1fa"]],"count":"~1","friendly":true}]', NULL, 1, 0),
  ('core_commonwealth', 5, 6, 'Eyebot', 'It drifts by with advertisements, and maybe word of a job.', '[{"npcs":[["creature","20"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('core_commonwealth', 7, 8, 'Hungry dogs', 'Feral dogs looking for a meal.', '[{"npcs":[["creature","6"],["creature","5"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('core_commonwealth', 9, 10, 'Yao guai', 'The group has walked into its territory, and it strikes from ambush.', '[{"npcs":[["creature","16"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('core_commonwealth', 11, 12, 'Ghoul pack', 'Feral ghouls rush the party, a glowing one in their midst.', '[{"npcs":[["creature","18"]],"count":"1","friendly":false},{"npcs":[["creature","17"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('core_commonwealth', 13, 14, 'Vertibird', 'A Brotherhood Vertibird buzzes the group; what follows depends on the party''s reputation with them.', '[{"npcs":[["character","c160d6ca-e388-5aad-af2e-7f1092994272"],["character","847959e1-0643-5b99-ac01-345189113be0"],["character","add9179f-859f-5410-b0d7-c193c52e4d2e"],["character","b20377b2-d45d-596b-b902-76dee24aa8b4"]],"count":"~3","friendly":true}]', NULL, 1, 0),
  ('core_commonwealth', 15, 16, 'Behemoth', 'A super mutant behemoth guards this very place.', '[{"npcs":[["creature","23"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('core_commonwealth', 17, 18, 'Mirelurk brood', 'A mirelurk queen and her brood protect a small spawning pool.', '[{"npcs":[["creature","10"]],"count":"1","friendly":false},{"npcs":[["creature","7"],["creature","8"]],"count":"~3","friendly":false}]', NULL, 1, 0),
  ('core_commonwealth', 19, 19, 'Deathclaw, victorious', 'It stands over another it has just killed.', '[{"npcs":[["creature","4"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('core_commonwealth', 20, 20, 'Weird wasteland', 'Roll on the weird wasteland table.', '[]', 'core_weird', 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('core_weird', 'Weird wasteland', 'travel', 1, 308, '1d20', 'For the stranger side of the wasteland; the Commonwealth table leads here on a 20.', 1);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('core_weird', 1, 3, 'War games', 'Mister Gutsy robots on a training exercise want the party in it, as friends or as enemies.', '[{"npcs":[["character","4e9934ea-9281-5363-af82-441505fafc00"]],"count":"~2","friendly":true}]', NULL, 1, 0),
  ('core_weird', 4, 7, 'Pillars of the Community', 'Followers of the cult would like a word about joining.', '[{"npcs":[["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"~2","friendly":true}]', NULL, 1, 0),
  ('core_weird', 8, 10, 'The convention', 'Fans of all sorts of pre-War things are planning a get-together.', '[{"npcs":[["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"~4","friendly":true}]', NULL, 1, 0),
  ('core_weird', 11, 14, 'Super mutant mechanics', 'Super mutants puzzle over something advanced (an airplane, a robot, a tank) and try to make it run.', '[{"npcs":[["character","59621b14-4b4b-5553-b44a-cdeb2211b0da"],["character","40c75fef-2c9b-55bb-acb2-0bb3996245fd"]],"count":"~3","friendly":true}]', NULL, 1, 0),
  ('core_weird', 15, 17, 'Rickshaw taxis', 'Settlers run makeshift taxis and offer a ride for caps.', '[{"npcs":[["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"~2","friendly":true}]', NULL, 1, 0),
  ('core_weird', 18, 20, 'A vault nobody knew', 'A dweller from an unknown vault asks for parts to keep it running.', '[{"npcs":[["character","683e5eff-a4c0-5bcb-9f8e-9f1d1bd0b9ce"]],"count":"~1","friendly":true}]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('tk_type', 'Something out there', 'travel', 100, 20, '1d20', 'Away from anywhere safe, roll 1 combat die now and then (once a day, once a watch, every few hours of travel). On an Effect, something happens nearby: this table says what kind.', 2);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('tk_type', 1, 7, 'Ordinary', 'Something met along the way.', '[]', 'tk_ordinary', 1, 0),
  ('tk_type', 8, 12, 'Object', 'A strange object, a container, a thing in the wasteland.', '[]', 'tk_object', 1, 0),
  ('tk_type', 13, 16, 'Campsite', 'People at a campfire, seldom hostile. The fire works as a cooking station.', '[]', 'tk_campsite', 1, 0),
  ('tk_type', 17, 19, 'Choke point', 'Someone waits where there''s no easy way around: a bridge, a pass. It can turn into a fight, but doesn''t have to.', '[]', 'tk_choke', 1, 0),
  ('tk_type', 20, 20, 'Animosity', 'Two sides are clashing; the party can join in or leave them to it.', '[]', 'tk_animosity', 2, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('tk_ordinary', 'Ordinary encounters', 'travel', 100, 21, '1d20', 'Something met along the way.', 3);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('tk_ordinary', 1, 3, 'Dead wastelander', 'A fresh body, a settler or a scavenger: a couple of junk items, maybe a weapon, 2d20 caps, and a note that can lead to a scavenging location or a new quest.', '[]', NULL, 1, 0),
  ('tk_ordinary', 4, 4, 'Raiders against settlers', 'Gunfire: raiders attack a small group of farmers or traders. Whether the party steps in, and for whom, is up to them.', '[{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"],["character","7762ff9b-2193-5639-acee-9fd926e33eed"],["character","c056a8d5-a4b2-5f27-85f1-344f72992e0a"],["character","932338a6-d964-57b5-be4a-116f520c2ad3"]],"count":"~fit","friendly":false},{"npcs":[["character","5d524fb6-4e13-5aac-becd-e78cbda93e27"],["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"~3","friendly":true}]', NULL, 1, 0),
  ('tk_ordinary', 5, 5, 'Wounded dog', 'A hurt mongrel, wary: it fights or runs if it feels threatened. Treated well and healed, it may turn up to help in a later fight; the Dogmeat perk makes it a companion.', '[{"npcs":[["creature","6"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('tk_ordinary', 6, 6, 'Mole rat ambush', 'They burst out of the ground, unusually aggressive.', '[{"npcs":[["creature","@MOLERAT"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('tk_ordinary', 7, 7, 'Dead meat', 'A large carcass (brahmin, radstag, yao guai) nobody has butchered yet.', '[]', NULL, 1, 0),
  ('tk_ordinary', 8, 8, 'Wild dogs', 'A hungry pack.', '[{"npcs":[["creature","6"],["creature","5"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('tk_ordinary', 9, 9, 'Super mutants with a captive', 'They''ve stopped to rest and can be ambushed. The captive may return the favor.', '[{"npcs":[["character","59621b14-4b4b-5553-b44a-cdeb2211b0da"],["character","40c75fef-2c9b-55bb-acb2-0bb3996245fd"]],"count":"~fit","friendly":false},{"npcs":[["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('tk_ordinary', 10, 10, 'Dueling deathclaws', 'Two of them fight and don''t notice the party while it lasts; the loser may flee when badly hurt. Better to be gone by then.', '[{"npcs":[["creature","4"]],"count":"2","friendly":false}]', NULL, 1, 0),
  ('tk_ordinary', 11, 11, 'Dogs against a farmer', 'Wild dogs have a farmer cornered, who can''t hold them off alone and rewards a rescue.', '[{"npcs":[["creature","6"]],"count":"~fit","friendly":false},{"npcs":[["character","5d524fb6-4e13-5aac-becd-e78cbda93e27"],["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('tk_ordinary', 12, 12, 'Traveling merchant', 'A merchant and a guard on the way to a trading post, a settlement, even a vault. They may have things to sell, and will say where they''re headed.', '[{"npcs":[["character","34870dd4-ed5b-5435-b382-3fb42de3d1fa"]],"count":"1","friendly":true},{"npcs":[["character","6a6b8531-206c-5c0f-a0ee-3d8f7ad9d784"],["character","e9059054-4275-529c-9bf9-192de00b708a"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('tk_ordinary', 13, 13, 'Combative critters', 'Two groups of animals fight over prey or territory: small against small, big against big, or one big one against a swarm. Pick both sides.', '[{"npcs":[["creature","16"],["creature","13"],["creature","6"],["creature","8"],["creature","11"]],"count":"~1","friendly":false},{"npcs":[["creature","15"],["creature","2"],["creature","1"],["creature","@MOLERAT"],["creature","6"]],"count":"~4","friendly":false}]', NULL, 1, 0),
  ('tk_ordinary', 14, 14, 'Vertibird deployment', 'A Brotherhood aircraft sets down nearby and lets off soldiers, or a couple of them with some scribes. They''re here on business.', '[{"npcs":[["character","c160d6ca-e388-5aad-af2e-7f1092994272"]],"count":"~2","friendly":true},{"npcs":[["character","847959e1-0643-5b99-ac01-345189113be0"]],"count":"~2","friendly":true}]', NULL, 1, 0),
  ('tk_ordinary', 15, 15, 'Feral ghoul ambush', 'Ghouls hide by a dead farmer and his brahmin, and pounce on whoever comes close.', '[{"npcs":[["creature","17"],["creature","69"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('tk_ordinary', 16, 16, 'Wandering eyebot', 'It floats about advertising pre-War companies, or whoever has reprogrammed it since.', '[{"npcs":[["creature","20"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('tk_ordinary', 17, 17, 'Dead meat and friends', 'A large carcass, unbutchered, with a swarm of insects feeding on it.', '[{"npcs":[["creature","12"],["creature","2"],["creature","1"],["creature","15"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('tk_ordinary', 18, 18, 'Mister Gutsy on patrol', 'It hunts Chinese infiltrators and may turn hostile without proof the party aren''t any. What it takes for proof is another matter.', '[{"npcs":[["character","4e9934ea-9281-5363-af82-441505fafc00"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('tk_ordinary', 19, 19, 'Traveling merchant', 'A merchant and a guard on the way to a trading post, a settlement, even a vault. They may have things to sell, and will say where they''re headed.', '[{"npcs":[["character","34870dd4-ed5b-5435-b382-3fb42de3d1fa"]],"count":"1","friendly":true},{"npcs":[["character","6a6b8531-206c-5c0f-a0ee-3d8f7ad9d784"],["character","e9059054-4275-529c-9bf9-192de00b708a"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('tk_ordinary', 20, 20, 'Wandering impostor', 'Someone claims to be a person the party already knows, collecting donations or recruits for that person''s faction. Seen through, they run.', '[{"npcs":[["character","4baedaaa-7548-584a-be95-d41cf2743e8e"],["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"1","friendly":true}]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('tk_object', 'Objects', 'travel', 100, 22, '1d20', 'Things found standing around the wasteland.', 4);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('tk_object', 1, 3, 'Locked fridge', 'A scavenger is trying to open a refrigerator in the middle of nowhere, and takes everyone for a thief. PER + Lockpick, difficulty 3. Inside: a random gun, 1d20 rounds for it and 3d20 caps.', '[{"npcs":[["character","bb774f45-68bd-5f49-9fe1-fb391f061111"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('tk_object', 4, 5, 'The hatch', 'A heavy hatch to an old shelter, and a scavenger who calls it theirs. It takes a mini nuke, or three grenades or mines wired together (INT + Explosives, difficulty 2), with the charge placed right (PER + Explosives, difficulty 3). Inside: a skeleton, 3 junk items and 2 random foods.', '[{"npcs":[["character","bb774f45-68bd-5f49-9fe1-fb391f061111"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('tk_object', 6, 9, 'Safe landing', 'A dented safe in a small crater. PER + Lockpick at a difficulty you set; it holds that many d20 in caps.', '[]', NULL, 1, 0),
  ('tk_object', 10, 11, 'Pop-up bar', 'A stall with a sign that says it''s a bar. Drinks for sale, local news and rumors. The owner has 3d20 caps but isn''t really buying.', '[{"npcs":[["character","34870dd4-ed5b-5435-b382-3fb42de3d1fa"],["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('tk_object', 12, 14, 'Minefield', '3+3 CD armed fragmentation mines. PER + Explosives, difficulty 2, disarms one to keep; failing sets it off. If the dice for how many show an Effect, there''s a body in the middle, animal or person, untouched.', '[]', NULL, 1, 0),
  ('tk_object', 15, 15, 'Crashed Vertibird', 'A recent wreck with two dead knights whose gear is worth taking. In the hold: a random weapon, a random piece of armor and a random chem, at the party''s level +2.', '[]', NULL, 1, 0),
  ('tk_object', 16, 16, 'Radioactive barrels', '3+3 CD barrels of waste, a unit of radioactive materials in each, at a minute a barrel. Standing near costs 2 CD radiation damage a minute. If the dice for how many show an Effect, a mighty, feral, glowing animal of your choice attacks on sight.', '[]', NULL, 1, 0),
  ('tk_object', 17, 18, 'Burning tires', '3d20 tires (at least 10), 3 rubber each if you can get them. AGI + Athletics, difficulty 2, pulls one out; failing costs 3 CD persistent energy damage and the tire. Only a lot of dirt or sand puts the fire out.', '[]', NULL, 1, 0),
  ('tk_object', 19, 20, 'Wrecked car', 'Ten minutes'' work gives 1+1 CD steel. Roll 1 CD: on 1 or 2 a scavenger is already stripping it; on an Effect feral ghouls lie in wait, one more than the party; otherwise it''s just a car.', '[{"npcs":[["creature","17"]],"count":"pcs+1","friendly":false},{"npcs":[["character","bb774f45-68bd-5f49-9fe1-fb391f061111"]],"count":"~1","friendly":true}]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('tk_choke', 'Choke points', 'travel', 100, 23, '1d20', 'Where there''s no easy way around.', 5);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('tk_choke', 1, 4, 'None shall pass', 'Three raiders want a toll: 50 caps times the level of the highest among them. CHA + Barter or Speech against their leader brings it down to 40 a level; failing ends the haggling, and refusing starts a fight.', '[{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"],["character","7762ff9b-2193-5639-acee-9fd926e33eed"],["character","c056a8d5-a4b2-5f27-85f1-344f72992e0a"],["character","932338a6-d964-57b5-be4a-116f520c2ad3"]],"count":"3","friendly":false}]', NULL, 1, 0),
  ('tk_choke', 5, 8, 'Robotic imperative', 'A military robot has orders to let nobody by. It may be talked into it with a reason it accepts, which depends on its programming and its quirks.', '[{"npcs":[["character","4e9934ea-9281-5363-af82-441505fafc00"],["creature","21"],["creature","19"],["creature","22"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('tk_choke', 9, 12, 'Dispute', 'Three raiders are shaking down a pair of farmers. No violence yet, but seeing the party may change that. The farmers pay 2d20 caps for the help.', '[{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"],["character","7762ff9b-2193-5639-acee-9fd926e33eed"],["character","c056a8d5-a4b2-5f27-85f1-344f72992e0a"],["character","932338a6-d964-57b5-be4a-116f520c2ad3"]],"count":"3","friendly":false},{"npcs":[["character","5d524fb6-4e13-5aac-becd-e78cbda93e27"],["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"2","friendly":true}]', NULL, 1, 0),
  ('tk_choke', 13, 16, 'Nervous settlers', 'Settlers guard the way to their home. Holstered weapons and good manners get the party through; they''d rather not fight, but will.', '[{"npcs":[["character","6f386552-3b77-5834-a13d-1437fdfdd0ef"],["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"~3","friendly":true}]', NULL, 1, 0),
  ('tk_choke', 17, 20, 'Minefield', '3+3 CD armed fragmentation mines. PER + Explosives, difficulty 2, disarms one to keep; failing sets it off. There''s no way around it, and an explosion in the field sets off another mine for each Effect in its damage.', '[]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('tk_animosity', 'Who''s fighting?', 'travel', 100, 24, '1d20', 'Roll for both sides, and again if they match (animals and raiders may: two kinds, or two gangs). A few of each to start with.', 6);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('tk_animosity', 1, 3, 'Animals', 'A pack of something powerful.', '[{"npcs":[["creature","4"],["creature","16"],["creature","13"]],"count":"~1","friendly":false}]', NULL, 1, 1),
  ('tk_animosity', 4, 6, 'Feral ghouls', 'A large pack, maybe with a glowing one or two.', '[{"npcs":[["creature","17"]],"count":"~4","friendly":false},{"npcs":[["creature","18"]],"count":"~1","friendly":false}]', NULL, 1, 0),
  ('tk_animosity', 7, 9, 'Raiders', 'Fighters from one of the local gangs.', '[{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"],["character","7762ff9b-2193-5639-acee-9fd926e33eed"],["character","c056a8d5-a4b2-5f27-85f1-344f72992e0a"],["character","932338a6-d964-57b5-be4a-116f520c2ad3"]],"count":"~4","friendly":false}]', NULL, 1, 1),
  ('tk_animosity', 10, 10, 'Children of Atom', 'Zealots who do badly against anything that shrugs off radiation.', '[{"npcs":[["character","f384b54e-54dd-5399-bf88-0ff1564cae93"]],"count":"~3","friendly":false}]', NULL, 1, 0),
  ('tk_animosity', 11, 12, 'The Brotherhood of Steel', 'Scribes holding out until help comes, or knights led by a paladin in power armor.', '[{"npcs":[["character","c160d6ca-e388-5aad-af2e-7f1092994272"],["character","847959e1-0643-5b99-ac01-345189113be0"]],"count":"~3","friendly":false},{"npcs":[["character","b20377b2-d45d-596b-b902-76dee24aa8b4"]],"count":"~1","friendly":false}]', NULL, 1, 0),
  ('tk_animosity', 13, 14, 'Robots', 'Protectrons, Mister Gutsies, assaultrons, domestic robots gone wrong; in the Commonwealth, maybe synths.', '[{"npcs":[["creature","21"],["character","4e9934ea-9281-5363-af82-441505fafc00"],["creature","19"],["creature","22"],["character","5e307a8c-fe60-5815-be2f-4a6d4dc3a850"],["creature","37"],["creature","24"]],"count":"~3","friendly":false}]', NULL, 1, 0),
  ('tk_animosity', 15, 17, 'Super mutants', 'A group of them, with or without hounds.', '[{"npcs":[["character","59621b14-4b4b-5553-b44a-cdeb2211b0da"],["character","40c75fef-2c9b-55bb-acb2-0bb3996245fd"]],"count":"~3","friendly":false},{"npcs":[["creature","11"]],"count":"~1","friendly":false}]', NULL, 1, 0),
  ('tk_animosity', 18, 19, 'Mirelurks', 'A wandering group.', '[{"npcs":[["creature","8"],["creature","9"]],"count":"~3","friendly":false}]', NULL, 1, 0),
  ('tk_animosity', 20, 20, 'Massive monster', 'One huge or deadly thing makes up a whole side.', '[{"npcs":[["creature","23"],["creature","10"],["creature","49"],["creature","44"]],"count":"1","friendly":false}]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('woa_random', 'Commonwealth winter', 'travel', 5, 33, '1d20', 'For each complication on a navigation test that failed, or whenever something should happen in the snow.', 7);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('woa_random', 1, 2, 'Wandering merchant', 'Goods to trade and news from a settlement nearby.', '[{"npcs":[["character","34870dd4-ed5b-5435-b382-3fb42de3d1fa"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('woa_random', 3, 4, 'Lost protectron', 'It can''t find its way back to the site it guards.', '[{"npcs":[["creature","21"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('woa_random', 5, 6, 'Ruined campsite', 'Raiders hit it, and not long ago.', '[]', NULL, 1, 0),
  ('woa_random', 7, 8, 'Fleeing deathclaw', 'It charges the group and doesn''t stop: something worse is behind it.', '[{"npcs":[["creature","4"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('woa_random', 9, 10, 'Minutemen patrol', 'They want to know what the group is doing here.', '[{"npcs":[["character","7c03d0de-4957-541f-98bc-1e7caff73fc5"],["character","a908fea9-5b10-58a1-a8c8-02570645930c"]],"count":"~3","friendly":true}]', NULL, 1, 0),
  ('woa_random', 11, 12, 'Freezing wastelanders', 'Desperate people asking for help.', '[{"npcs":[["character","ac80fdb6-f021-5f27-8136-3aa17b3babce"]],"count":"~4","friendly":true}]', NULL, 1, 0),
  ('woa_random', 13, 14, 'False survivors', 'They say they''re from a vault nearby. They''re con artists leading the group into an ambush.', '[{"npcs":[["character","36741367-49c4-58bc-b99c-25a134c2571c"],["character","3cf18b9b-ed6c-59e4-b9cb-40828a940424"],["character","4baedaaa-7548-584a-be95-d41cf2743e8e"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('woa_random', 15, 16, 'Feral ghouls', 'A pack heads straight for the party.', '[{"npcs":[["creature","85"],["creature","17"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('woa_random', 17, 18, 'Super mutants', 'They see the group and charge.', '[{"npcs":[["character","c64eb00c-25bc-5cfa-988b-710b097225de"],["character","40c75fef-2c9b-55bb-acb2-0bb3996245fd"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('woa_random', 19, 19, 'The deathclaw rider', 'A super mutant on a harnessed, muzzled deathclaw wants all their food and caps.', '[{"npcs":[["character","c64eb00c-25bc-5cfa-988b-710b097225de"]],"count":"1","friendly":false},{"npcs":[["creature","4"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('woa_random', 20, 20, 'The Last Son''s recruiters', 'Followers of the Last Son of Atom would like the group to join.', '[{"npcs":[["character","c06d2af9-fc4e-5d25-9a37-a022c6fabc40"],["character","1c3e3a57-16b5-59cd-b40e-a797126d3938"]],"count":"~3","friendly":true}]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('woa_glowing_sea', 'The Glowing Sea', 'travel', 5, 195, '1d20', 'For each complication on a navigation test that failed. The book has 17-18 and then 20; here 19 counts with 17-18.', 8);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('woa_glowing_sea', 1, 1, 'The ruined church', 'The party stumbles on the church over the Last Son''s stronghold (p. 216). Warn them: they may not be ready.', '[]', NULL, 1, 0),
  ('woa_glowing_sea', 2, 4, 'Protectron patrols', 'Twenty Children of Atom protectrons in groups of five look for the Last Son''s enemies.', '[{"npcs":[["creature","86"]],"count":"5","friendly":false}]', NULL, 1, 0),
  ('woa_glowing_sea', 5, 8, 'Bloodbug swarm', '40 of them in the glowing sky, a little too close.', '[{"npcs":[["creature","1"]],"count":"40","friendly":false}]', NULL, 1, 0),
  ('woa_glowing_sea', 9, 10, 'Radscorpion surprise', 'Four burrow up around one character and sting.', '[{"npcs":[["creature","13"]],"count":"4","friendly":false}]', NULL, 1, 0),
  ('woa_glowing_sea', 11, 12, 'The acolyte''s trap', 'An acolyte says a deathclaw is after them. Agree to kill it, and they lead the group to 20 fanatics in the ruins.', '[{"npcs":[["character","60cf3a00-38ad-51b8-9664-230a3c938bde"],["character","114eb637-54e3-5d3c-97d6-d3e33a3790b8"]],"count":"20","friendly":false}]', NULL, 1, 0),
  ('woa_glowing_sea', 13, 16, 'A radscorpion feeds', 'It comes up to eat a lone brahmin, and is only a danger to those who come too close.', '[{"npcs":[["creature","13"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('woa_glowing_sea', 17, 19, 'The horde wakes', 'A massive horde of frost feral ghouls stirs under the snow, drawn by noise and warmth.', '[{"npcs":[["creature","85"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('woa_glowing_sea', 20, 20, 'Six deathclaws', 'Hungry, close, and they have the group''s scent.', '[{"npcs":[["creature","4"]],"count":"6","friendly":false}]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('rf_deck', 'The encounter deck', 'travel', 7, 36, 'deck', 'Royal Flush''s 52 cards for the Mojave: clubs are animals, hearts raiders, spades hazards and diamonds groups of people; high cards are worse. Draw at the start of a scene (the book: 1 card in the first chapter, 2 in the second, 3 in the third) or for a complication, up to 5 in a scene. Drawn cards stay out; after a scene, 2 AP puts any of them back. Set aside what doesn''t suit your game.', 9);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('rf_deck', 1, 1, 'Ace of clubs', 'Counts as any other card drawn of its suit (the lowest, if there are several); alone, as any card of the suit you like.', '[]', NULL, 1, 0),
  ('rf_deck', 2, 2, 'Radroaches', '', '[{"npcs":[["creature","12"]],"count":"4+4CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 3, 3, 'Mole rats', '', '[{"npcs":[["creature","@MOLERAT"]],"count":"2+2CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 4, 4, 'Bloatflies', '', '[{"npcs":[["creature","2"]],"count":"2+2CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 5, 5, 'Bloatflies', '', '[{"npcs":[["creature","2"]],"count":"3+3CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 6, 6, 'Mongrels', '', '[{"npcs":[["creature","6"]],"count":"2+2CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 7, 7, 'Mongrels', '', '[{"npcs":[["creature","6"]],"count":"3+3CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 8, 8, 'Bloodbugs', '', '[{"npcs":[["creature","1"]],"count":"1+2CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 9, 9, 'Bloodbugs', '', '[{"npcs":[["creature","1"]],"count":"2+3CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 10, 10, 'Radscorpion', '', '[{"npcs":[["creature","13"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 11, 11, 'Radscorpions', '', '[{"npcs":[["creature","13"]],"count":"1+1CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 12, 12, 'Deathclaw', '', '[{"npcs":[["creature","4"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 13, 13, 'Yao guai', '', '[{"npcs":[["creature","16"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 14, 14, 'Ace of hearts', 'Counts as any other card drawn of its suit (the lowest, if there are several); alone, as any card of the suit you like.', '[]', NULL, 1, 0),
  ('rf_deck', 15, 15, 'Raiders', '', '[{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"]],"count":"3+3CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 16, 16, 'Raiders', '', '[{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"]],"count":"4+4CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 17, 17, 'Raiders and mongrels', '', '[{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"]],"count":"3+2CD","friendly":false},{"npcs":[["creature","6"]],"count":"2+2CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 18, 18, 'Raider psycho', '', '[{"npcs":[["character","c056a8d5-a4b2-5f27-85f1-344f72992e0a"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 19, 19, 'Raider scavver', '', '[{"npcs":[["character","7762ff9b-2193-5639-acee-9fd926e33eed"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 20, 20, 'Psycho and raiders', '', '[{"npcs":[["character","c056a8d5-a4b2-5f27-85f1-344f72992e0a"]],"count":"1","friendly":false},{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"]],"count":"2+2CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 21, 21, 'Scavver and raiders', '', '[{"npcs":[["character","7762ff9b-2193-5639-acee-9fd926e33eed"]],"count":"1","friendly":false},{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"]],"count":"2+2CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 22, 22, 'Raider psychos', '', '[{"npcs":[["character","c056a8d5-a4b2-5f27-85f1-344f72992e0a"]],"count":"1+1CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 23, 23, 'Raider scavvers', '', '[{"npcs":[["character","7762ff9b-2193-5639-acee-9fd926e33eed"]],"count":"1+1CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 24, 24, 'Veteran and raiders', '', '[{"npcs":[["character","932338a6-d964-57b5-be4a-116f520c2ad3"]],"count":"1","friendly":false},{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"]],"count":"2+2CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 25, 25, 'Veteran and more raiders', '', '[{"npcs":[["character","932338a6-d964-57b5-be4a-116f520c2ad3"]],"count":"1","friendly":false},{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"]],"count":"3+3CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 26, 26, 'Boss and raiders', '', '[{"npcs":[["character","f6e16d73-c09a-57fb-8230-bcac47bed216"]],"count":"1","friendly":false},{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"]],"count":"3+3CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 27, 27, 'Ace of spades', 'Counts as any other card drawn of its suit (the lowest, if there are several); alone, as any card of the suit you like.', '[]', NULL, 1, 0),
  ('rf_deck', 28, 28, 'Standing water', 'Pools of dirty water in one zone or more: difficult terrain.', '[]', NULL, 1, 0),
  ('rf_deck', 29, 29, 'Cloudburst', 'Sudden heavy rain across the area.', '[]', NULL, 1, 0),
  ('rf_deck', 30, 30, 'Smoke or fog', 'Fills several zones, drifts from round to round, and blocks sight through them.', '[]', NULL, 1, 0),
  ('rf_deck', 31, 31, 'Toxic spill', 'One or two zones side by side: 2 CD poison damage to anyone in them.', '[]', NULL, 1, 0),
  ('rf_deck', 32, 32, 'Minor rad source', 'In one or two zones. 2 CD piercing 1 radiation damage to anyone there.', '[]', NULL, 1, 0),
  ('rf_deck', 33, 33, 'Irradiated water', 'In one or two zones. Difficult terrain, and 2 CD persistent radiation damage.', '[]', NULL, 1, 0),
  ('rf_deck', 34, 34, 'Radstorm', 'Everyone in the open takes 2 CD radiation damage at the start of each turn.', '[]', NULL, 1, 0),
  ('rf_deck', 35, 35, 'Sandstorm', 'Without shelter: no sight beyond close range, and 2 CD piercing 1, spread physical damage each turn.', '[]', NULL, 1, 0),
  ('rf_deck', 36, 36, 'Frag minefield', 'In one or two zones. Frag mines.', '[]', NULL, 1, 0),
  ('rf_deck', 37, 37, 'Plasma minefield', 'In one or two zones. 1+2 CD plasma mines.', '[]', NULL, 1, 0),
  ('rf_deck', 38, 38, 'Rad sandstorm', 'Without shelter: no sight beyond close range, and 2 CD piercing 1, spread physical and radiation damage each turn.', '[]', NULL, 1, 0),
  ('rf_deck', 39, 39, 'Bomb crater', 'A major source in one zone: 5 CD radiation damage each turn to anyone in it, 2 CD in the zones next to it.', '[]', NULL, 1, 0),
  ('rf_deck', 40, 40, 'Ace of diamonds', 'Counts as any other card drawn of its suit (the lowest, if there are several); alone, as any card of the suit you like.', '[]', NULL, 1, 0),
  ('rf_deck', 41, 41, 'Travelers', '', '[{"npcs":[["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"3+3CD","friendly":true}]', NULL, 1, 0),
  ('rf_deck', 42, 42, 'Scavengers', '', '[{"npcs":[["character","2df31193-addd-5387-9f38-c0ece847bc57"],["character","bb774f45-68bd-5f49-9fe1-fb391f061111"]],"count":"2+2CD","friendly":true}]', NULL, 1, 0),
  ('rf_deck', 43, 43, 'Mercenary band', '', '[{"npcs":[["character","6a6b8531-206c-5c0f-a0ee-3d8f7ad9d784"]],"count":"2+2CD","friendly":true}]', NULL, 1, 0),
  ('rf_deck', 44, 44, 'Eyebot', '', '[{"npcs":[["creature","20"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('rf_deck', 45, 45, 'Traveling trader', 'With a brahmin.', '[{"npcs":[["character","34870dd4-ed5b-5435-b382-3fb42de3d1fa"]],"count":"1","friendly":true},{"npcs":[["creature","3"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('rf_deck', 46, 46, 'Feral ghoul pack', '', '[{"npcs":[["creature","17"]],"count":"3+3CD","friendly":false},{"npcs":[["creature","18"]],"count":"1CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 47, 47, 'Roaming robot', 'An assaultron or a Mister Gutsy.', '[{"npcs":[["creature","19"],["character","4e9934ea-9281-5363-af82-441505fafc00"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 48, 48, 'NCR patrol', '', '[{"npcs":[["character","7968553b-e9ec-5a6d-b741-65d49622c8b0"]],"count":"1","friendly":true},{"npcs":[["character","0ad58639-7e87-50fa-b848-f701d8a7fbf6"],["character","0364c7d1-7221-5e0d-b4f0-9a911571634e"],["character","649e2193-78d8-5d32-b695-05797e93840a"]],"count":"3+2CD","friendly":true}]', NULL, 1, 0),
  ('rf_deck', 49, 49, 'Super mutant band', '', '[{"npcs":[["character","59621b14-4b4b-5553-b44a-cdeb2211b0da"]],"count":"2+2CD","friendly":false},{"npcs":[["character","40c75fef-2c9b-55bb-acb2-0bb3996245fd"]],"count":"1CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 50, 50, 'Brotherhood expedition', '', '[{"npcs":[["character","b20377b2-d45d-596b-b902-76dee24aa8b4"]],"count":"1","friendly":true},{"npcs":[["character","c160d6ca-e388-5aad-af2e-7f1092994272"]],"count":"1+1CD","friendly":true},{"npcs":[["character","847959e1-0643-5b99-ac01-345189113be0"]],"count":"1+1CD","friendly":true}]', NULL, 1, 0),
  ('rf_deck', 51, 51, 'Legion scouts', '', '[{"npcs":[["character","27f2925c-c0b6-51e5-bcfe-39a4d72009a0"]],"count":"1","friendly":false},{"npcs":[["character","d0e4e9d7-4226-55ee-a885-bcf6641353be"]],"count":"3+3CD","friendly":false}]', NULL, 1, 0),
  ('rf_deck', 52, 52, 'Caravan', '', '[{"npcs":[["character","2bf3d689-c690-5a3f-afd9-2f177a9ed060"]],"count":"1","friendly":true},{"npcs":[["character","e9059054-4275-529c-9bf9-192de00b708a"]],"count":"2+2CD","friendly":true},{"npcs":[["creature","3"]],"count":"3+1CD","friendly":true}]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('tk_campsite', 'Campsites', 'camp', 100, 23, '1d20', 'People around a campfire, which works as a cooking station.', 10);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('tk_campsite', 1, 3, 'Walking wounded', 'A traveling doctor patches up a wastelander, and trades in chems and medical supplies (4d20 caps).', '[{"npcs":[["character","6d372d9d-49a8-5c44-9988-cb7cf32b1eb3"],["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"1","friendly":true},{"npcs":[["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('tk_campsite', 4, 7, 'Friendly argument', 'Two wastelanders argue over something that can''t be settled, such as what counts as a sandwich, and want the party''s opinion. It won''t come to blows.', '[{"npcs":[["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"2","friendly":true}]', NULL, 1, 0),
  ('tk_campsite', 8, 10, 'Parent and child', 'On their way somewhere safe, perhaps the party''s way. A good talk: each character gets 1 spent Luck point back.', '[{"npcs":[["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('tk_campsite', 11, 14, 'Minor distress', 'A wastelander ate something they shouldn''t have, and may say where they got it: a scavenging location, or the start of a quest.', '[{"npcs":[["character","541a0654-fc9f-555b-92a2-5182c7040d96"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('tk_campsite', 15, 17, 'Itinerant bartender', 'A merchant and a scavenger or two, in good spirits. The merchant is off to open a bar and sells drinks to pay for it (6d20 caps).', '[{"npcs":[["character","34870dd4-ed5b-5435-b382-3fb42de3d1fa"]],"count":"1","friendly":true},{"npcs":[["character","bb774f45-68bd-5f49-9fe1-fb391f061111"]],"count":"~2","friendly":true}]', NULL, 1, 0),
  ('tk_campsite', 18, 20, 'Violent trade', 'A merchant in weapons and ammunition (5d20 caps) with two heavily armed mercenaries, who watch for trouble.', '[{"npcs":[["character","34870dd4-ed5b-5435-b382-3fb42de3d1fa"]],"count":"1","friendly":true},{"npcs":[["character","6a6b8531-206c-5c0f-a0ee-3d8f7ad9d784"]],"count":"2","friendly":true}]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('woa_campsite', 'Campsite visitors', 'camp', 5, 36, '1d20', 'Who turns up at the party''s own camp at night.', 11);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('woa_campsite', 1, 10, 'Nobody', 'Just the group and the wind. Sleep well.', '[]', NULL, 1, 0),
  ('woa_campsite', 11, 12, 'Hooded stranger', 'Near the camp, looking for something, or someone.', '[{"npcs":[["character","ac80fdb6-f021-5f27-8136-3aa17b3babce"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('woa_campsite', 13, 13, 'Starving super mutant', 'Demands food. Whatever meat it prefers, it can be bargained with.', '[{"npcs":[["character","c64eb00c-25bc-5cfa-988b-710b097225de"]],"count":"1","friendly":false}]', NULL, 1, 0),
  ('woa_campsite', 14, 14, 'Trader', 'Wants shelter, and may trade the party something they need.', '[{"npcs":[["character","34870dd4-ed5b-5435-b382-3fb42de3d1fa"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('woa_campsite', 15, 15, 'Quiet stranger', 'Secretly a synth from a nearby settlement, withdrawn unless the party has a synth to recognize.', '[{"npcs":[["creature","35"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('woa_campsite', 16, 16, 'Raiders on the run', 'A small band flees a hazard or a monster, and comes up warily.', '[{"npcs":[["character","3cf18b9b-ed6c-59e4-b9cb-40828a940424"]],"count":"~3","friendly":true}]', NULL, 1, 0),
  ('woa_campsite', 17, 17, 'Passing ghouls', 'A small horde, close by. They haven''t noticed the camp, yet.', '[{"npcs":[["creature","17"],["creature","85"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('woa_campsite', 18, 18, 'Refugees', 'A family moving house, lost, with supplies and caps. They need the party''s help.', '[{"npcs":[["character","ac80fdb6-f021-5f27-8136-3aa17b3babce"]],"count":"~3","friendly":true}]', NULL, 1, 0),
  ('woa_campsite', 19, 20, 'A crash in the dark', 'A loud bang in the distance, then silence. Something is out there.', '[]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('woa_reaction', 'Strangers'' reactions', 'camp', 5, 67, '1d20', 'For Children of Atom met in the Boston sewers, and handy for anyone. With a reason to be wary, roll twice and take the lower; with a good argument, the higher.', 12);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('woa_reaction', 1, 4, 'Violent or terrified', '', '[]', NULL, 1, 0),
  ('woa_reaction', 5, 9, 'Threatening or demanding', '', '[]', NULL, 1, 0),
  ('woa_reaction', 10, 14, 'Cautious or anxious', '', '[]', NULL, 1, 0),
  ('woa_reaction', 15, 17, 'Neutral or uninterested', '', '[]', NULL, 1, 0),
  ('woa_reaction', 18, 20, 'Friendly or curious', '', '[]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('rf_camp', 'Who''s here already?', 'camp', 7, 18, '1d20', 'For a complication while looking for a place to camp (PER + Survival).', 13);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('rf_camp', 1, 2, 'Odd company', 'A Brotherhood outfit in tatters, a couple of scavengers, a raider, a Mister Handy and a super mutant, arguing amiably about the best snack in the wasteland.', '[{"npcs":[["character","bb774f45-68bd-5f49-9fe1-fb391f061111"]],"count":"2","friendly":true},{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"]],"count":"1","friendly":true},{"npcs":[["character","5e307a8c-fe60-5815-be2f-4a6d4dc3a850"]],"count":"1","friendly":true},{"npcs":[["character","59621b14-4b4b-5553-b44a-cdeb2211b0da"]],"count":"1","friendly":true},{"npcs":[["character","c160d6ca-e388-5aad-af2e-7f1092994272"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('rf_camp', 3, 4, 'Trader setting up', 'Friendly enough. The guards aren''t. Why?', '[{"npcs":[["character","34870dd4-ed5b-5435-b382-3fb42de3d1fa"]],"count":"1","friendly":true},{"npcs":[["character","e9059054-4275-529c-9bf9-192de00b708a"],["character","6a6b8531-206c-5c0f-a0ee-3d8f7ad9d784"]],"count":"~2","friendly":true}]', NULL, 1, 0),
  ('rf_camp', 5, 6, 'Robots at work', 'A Mister Handy and some protectrons fix the place up for a tinkerer, or for an owner long dead.', '[{"npcs":[["character","5e307a8c-fe60-5815-be2f-4a6d4dc3a850"]],"count":"1","friendly":true},{"npcs":[["creature","21"]],"count":"~3","friendly":true}]', NULL, 1, 0),
  ('rf_camp', 7, 8, 'Scavengers', 'A couple of them, going through the place. There may be loot worth having.', '[{"npcs":[["character","bb774f45-68bd-5f49-9fe1-fb391f061111"]],"count":"2","friendly":true}]', NULL, 1, 0),
  ('rf_camp', 9, 10, 'Ghouls', 'A pack of ferals has moved in.', '[{"npcs":[["creature","17"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('rf_camp', 11, 12, 'A sprung trap', 'With a fresh leg in it, and no other sound. Keep your eyes open.', '[]', NULL, 1, 0),
  ('rf_camp', 13, 14, 'Raiders', 'Bodies on show, graffiti, and voices on Psycho.', '[{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"],["character","c056a8d5-a4b2-5f27-85f1-344f72992e0a"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('rf_camp', 15, 16, 'No super mutants inside', 'It says so outside, in bright green letters.', '[{"npcs":[["character","59621b14-4b4b-5553-b44a-cdeb2211b0da"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('rf_camp', 17, 18, 'Deathclaw nest', 'Claw marks and shed scales.', '[{"npcs":[["creature","4"]],"count":"~1","friendly":false}]', NULL, 1, 0),
  ('rf_camp', 19, 20, 'The open cage', 'Broken open, on a wrecked cart, with a dead brahmin in front. Whatever was inside is out, and hungry.', '[{"npcs":[["creature","4"],["creature","16"],["creature","13"]],"count":"~1","friendly":false}]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('core_vault_rooms', 'Rooms in a vault', 'places', 1, 257, '1d20', 'What waits in a vault''s next room.', 14);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('core_vault_rooms', 1, 1, 'Disaster!', 'A cave-in, a purge, countermeasures: something that takes the whole vault. The party has to get out.', '[]', NULL, 1, 0),
  ('core_vault_rooms', 2, 3, 'Faction scouts', 'Raiders on a mission for a faction that matters to the campaign. Roll a d20: friendly on 1-5, hostile on 16-20, otherwise neutral or unknown. The book has 7 to 12 of them.', '[{"npcs":[["character","bb2f1612-8223-5ee4-8815-e99b1eb1ca60"],["character","7762ff9b-2193-5639-acee-9fd926e33eed"],["character","c056a8d5-a4b2-5f27-85f1-344f72992e0a"],["character","932338a6-d964-57b5-be4a-116f520c2ad3"]],"count":"6+1d6","friendly":false}]', NULL, 1, 0),
  ('core_vault_rooms', 4, 5, 'Mutant gang', '2 to 4 mutants who attack at once. Roll a d20: on 1-4 there''s at least one super mutant.', '[{"npcs":[["creature","11"],["character","59621b14-4b4b-5553-b44a-cdeb2211b0da"]],"count":"1+1d3","friendly":false}]', NULL, 1, 0),
  ('core_vault_rooms', 6, 7, 'Bots', 'Security robots that suit this vault, ordered to kill or capture intruders.', '[{"npcs":[["creature","21"],["creature","19"],["creature","22"],["character","4e9934ea-9281-5363-af82-441505fafc00"]],"count":"~fit","friendly":false}]', NULL, 1, 0),
  ('core_vault_rooms', 8, 10, 'Nobody', 'The area is empty.', '[]', NULL, 1, 0),
  ('core_vault_rooms', 11, 13, 'The dead', 'Dead humans, and signs of something large and hungry. A fitting test finds clean water and good food for as many days as successes.', '[]', NULL, 1, 0),
  ('core_vault_rooms', 14, 15, 'Mole rats', 'Three times as many as the party, biting everything in their way.', '[{"npcs":[["creature","@MOLERAT"]],"count":"3xpcs","friendly":false}]', NULL, 1, 0),
  ('core_vault_rooms', 16, 17, 'Bugs!', 'Giant radscorpions, giant ants or mirelurks, as many as the party.', '[{"npcs":[["creature","13"],["creature","53"],["creature","8"]],"count":"pcs","friendly":false}]', NULL, 1, 0),
  ('core_vault_rooms', 18, 19, 'Ghoul pack', '2 to 4 feral ghouls leap out. Roll a d20: on 1-4 one is a roamer or a reaver.', '[{"npcs":[["creature","17"],["creature","69"]],"count":"1+1d3","friendly":false}]', NULL, 1, 0),
  ('core_vault_rooms', 20, 20, 'Conflict!', 'Roll twice: the two are fighting each other to the death and pay the party no mind.', '[]', 'core_vault_rooms', 2, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('woa_journey', 'Winter journeys', 'complications', 5, 32, '1d20', 'For a complication on the navigation test, instead of 2 AP for the GM.', 15);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('woa_journey', 1, 2, 'Hungry', 'They arrive starving: everyone moves one step down on hunger.', '[]', NULL, 1, 0),
  ('woa_journey', 3, 4, 'Low spirits', 'CHA tests to deal with people are 1 harder until they rest.', '[]', NULL, 1, 0),
  ('woa_journey', 5, 6, 'Broken gear', 'Something they need broke on the way.', '[]', NULL, 1, 0),
  ('woa_journey', 7, 8, 'The way is blocked', 'A tree, a bridge, a rockslide. A group test of STR + Athletics, difficulty 3, clears it; if it fails they clear it anyway, at 1 fatigue each.', '[]', NULL, 1, 0),
  ('woa_journey', 9, 10, 'Bad omen', 'Something ominous or strange. 2 AP for the GM.', '[]', NULL, 1, 0),
  ('woa_journey', 11, 12, 'Spoiled supplies', 'All the food and drink they carry becomes irradiated.', '[]', NULL, 1, 0),
  ('woa_journey', 13, 14, 'Through the glow', 'Each takes radiation damage: as many CD as the navigation test''s difficulty.', '[]', NULL, 1, 0),
  ('woa_journey', 15, 16, 'An encounter', 'They arrive once it''s dealt with.', '[]', 'woa_random', 1, 0),
  ('woa_journey', 17, 18, 'The weather turns', 'Pick a winter environment condition (p. 28).', '[]', NULL, 1, 0),
  ('woa_journey', 19, 19, 'A heavy toll', 'Each needs END + Survival, difficulty 2, or takes 1 fatigue.', '[]', NULL, 1, 0),
  ('woa_journey', 20, 20, 'Bitter cold', 'Each needs END + Survival, difficulty 3, or gets a step colder.', '[]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('woa_visions', 'Strange visions', 'complications', 5, 194, '1d20', 'What the Glowing Sea shows people.', 16);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('woa_visions', 1, 2, 'The acolyte in the snow', 'A familiar follower of the Last Son shivers in a snowbank, trapped in a nightmare. No treatment helps.', '[]', NULL, 1, 0),
  ('woa_visions', 3, 5, 'The follower', 'Someone the character has lost walks behind them through the ruins. Sought out, there''s only an icy skeleton, and it has something to say.', '[]', NULL, 1, 0),
  ('woa_visions', 6, 8, 'Blissful deathclaw', 'It writhes in the snow, dreaming of an endless feast. It notices nobody and won''t defend itself.', '[{"npcs":[["creature","4"]],"count":"1","friendly":true}]', NULL, 1, 0),
  ('woa_visions', 9, 10, 'Friends turned ghoul', 'The character sees their companions as feral ghouls out to eat them, for an hour or until sedated with chems.', '[]', NULL, 1, 0),
  ('woa_visions', 11, 12, 'Bloodbug swarm', '40 bloodbugs sting each other to death around a pool of irradiated water. Anyone coming close scatters them.', '[{"npcs":[["creature","1"]],"count":"40","friendly":true}]', NULL, 1, 0),
  ('woa_visions', 13, 15, 'Before the bombs', 'Until they rest, the character sees the world as it was: commuters, families, picket fences.', '[]', NULL, 1, 0),
  ('woa_visions', 16, 18, 'The dance', 'Thirteen glowing ones stamp and dance around a ruin with the Last Son''s symbol, for ten minutes, seeing nothing else. Then they drop off to sleep, one by one.', '[{"npcs":[["creature","90"]],"count":"13","friendly":true}]', NULL, 1, 0),
  ('woa_visions', 19, 20, 'The land speaks', 'Until they rest, the landscape talks to them. Mostly it complains.', '[]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('rf_journey', 'Mojave journeys', 'complications', 7, 27, '1d20', 'For a complication on the navigation test.', 17);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('rf_journey', 1, 4, 'Damaged gear', 'One item a random traveler carries is damaged, and useless until repaired at the right workbench.', '[]', NULL, 1, 0),
  ('rf_journey', 5, 9, 'Interrupted', 'Enemies: draw from the encounter deck, a card for each complication rolled.', '[]', 'rf_deck', 1, 0),
  ('rf_journey', 10, 15, 'The weather turns', 'Roll for a desert condition. It interrupts the journey if it needs to; otherwise it lasts its full time after they arrive.', '[]', 'rf_desert', 1, 0),
  ('rf_journey', 16, 20, 'Merciless sun', 'Each traveler drinks one more beverage for every four hours on the road, or gets a step thirstier.', '[]', NULL, 1, 0);

INSERT INTO encounter_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES ('rf_desert', 'Desert conditions', 'complications', 7, 24, '1d20', 'A condition lasts 1+2 CD hours or so. Best used when the characters are up and about.', 18);
INSERT INTO encounter_rows (table_id, low, high, title, text, who, target, times, repeats) VALUES
  ('rf_desert', 1, 4, 'Refreshing rainfall', 'Clean water: with something to catch it in, 2+2 CD bottles of purified water.', '[]', NULL, 1, 0),
  ('rf_desert', 5, 8, 'Heat wave or flash freeze', 'By day or by night. END tests are 1 harder while exposed, and 1 more for each hour of it.', '[]', NULL, 1, 0),
  ('rf_desert', 9, 12, 'Heat haze', 'PER tests by sight and attacks at extreme range or beyond are 2 harder.', '[]', NULL, 1, 0),
  ('rf_desert', 13, 16, 'Flash flood', 'Exposed characters need STR + Athletics, difficulty 3, at the start of their turn or fall prone. Still prone next turn: END + Survival, difficulty 2, or be carried 2 zones off for 3 CD breaking physical damage.', '[]', NULL, 1, 0),
  ('rf_desert', 17, 20, 'Dust storm', 'PER tests by sight and attacks at medium range or beyond are 2 harder, and so are END tests to do with breathing. If the dice for how long show an Effect, it''s a rad-dust storm: also END + Survival, difficulty 3, each turn exposed, or 5 CD vicious persistent radiation damage.', '[]', NULL, 1, 0);

-- the mole rat (core p. 348) was missing from the codex
INSERT INTO npc_creatures (name, lvl, type, keywords, body, mind, melee, guns, other, defense, initiative, health, phys_dr, enrg_dr, rads_dr, pois_dr, attacks, abilities, butcher, inventory, sourcebook_id, xp, options, items, description) VALUES ('Mole Rat', 2, 1, '["Mutated", "Mammal"]', 5, 4, 2, NULL, 2, 1, 9, 7, 1, 0, 255, 0, '[{"name": "Bite", "attribute": "Body", "skill": "Melee", "tn": 7, "damage": 4, "type": "Ph", "effects": ["Piercing 1"]}]', '[{"name": "Burrow", "text": "As a major action the mole rat goes underground, away from its enemies. On its next turn a minor action brings it up anywhere within medium range of where it went down; for 1 AP its bite then does an extra 1 CD."}, {"name": "Keen Senses", "text": "It can try to detect creatures or objects characters normally can''t, and the difficulty of its other PER tests is 1 lower (to a minimum of 0). This works on creatures above ground while it''s burrowed."}, {"name": "Immune to Radiation", "text": "The mole rat reduces all Radiation damage suffered to 0 and cannot suffer any damage or effects from radiation."}]', 'Scavengers can butcher a dead mole rat with a successful END + Survival test with a difficulty of 0. This yields 1 portion of mole rat meat and 1 common material.', '[]', 1, 17, '[]', '[]', 'A mutated naked mole rat the size of a dog, found almost anywhere in the wasteland. They live and hunt in packs, burst out of their burrows to surprise their prey, and slip back underground when a fight goes badly. Some people have managed to tame them.');
INSERT INTO page_refs (kind, item_id, sourcebook_id, page) VALUES ('npc_creatures', (SELECT CAST(MAX(id) AS TEXT) FROM npc_creatures WHERE name = 'Mole Rat' AND sourcebook_id = 1), 1, 348);
UPDATE encounter_rows SET who = replace(who, '@MOLERAT', (SELECT CAST(MAX(id) AS TEXT) FROM npc_creatures WHERE name = 'Mole Rat' AND sourcebook_id = 1)) WHERE who LIKE '%@MOLERAT%';
