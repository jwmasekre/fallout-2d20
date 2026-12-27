-- 8.8.1: what kind of body an NPC has, for hit locations (`HitTable::name`).
-- Without one, it's guessed from the name and keywords: the GM's own.
ALTER TABLE npc_creatures ADD COLUMN "hit_table" TEXT;
ALTER TABLE npc_characters ADD COLUMN "hit_table" TEXT;

-- who walks on two legs, and what the books don't say more about
UPDATE npc_creatures SET hit_table = 'humanoid' WHERE sourcebook_id <> 2;
UPDATE npc_creatures SET hit_table = 'quadruped' WHERE sourcebook_id <> 2
  AND (keywords LIKE '%Mammal%' OR keywords LIKE '%Feline%' OR name = 'Snallygaster');
UPDATE npc_creatures SET hit_table = 'flying insect' WHERE sourcebook_id <> 2 AND keywords LIKE '%Insect%';
UPDATE npc_creatures SET hit_table = 'ant' WHERE sourcebook_id <> 2 AND name = 'Giant Ant';
UPDATE npc_creatures SET hit_table = 'swarm' WHERE sourcebook_id <> 2 AND name = 'Bee Swarm';
UPDATE npc_creatures SET hit_table = 'centipede' WHERE sourcebook_id <> 2 AND keywords LIKE '%Centipede%';
UPDATE npc_creatures SET hit_table = 'radscorpion' WHERE sourcebook_id <> 2 AND keywords LIKE '%Arachnid%';
UPDATE npc_creatures SET hit_table = 'mirelurk' WHERE sourcebook_id <> 2 AND name LIKE '%Mirelurk%';
UPDATE npc_creatures SET hit_table = 'hermit crab' WHERE sourcebook_id <> 2 AND name = 'Hermit Crab';
UPDATE npc_creatures SET hit_table = 'snake or floater' WHERE sourcebook_id <> 2
  AND name IN ('Floater', 'Nasty Floater', 'Twinjaw Rattler');
UPDATE npc_creatures SET hit_table = 'fish' WHERE sourcebook_id <> 2 AND name = 'Reefstalker';
UPDATE npc_creatures SET hit_table = 'many limbs' WHERE sourcebook_id <> 2 AND name = 'Devil of the Depths';
UPDATE npc_creatures SET hit_table = 'scorchbeast' WHERE sourcebook_id <> 2 AND name = 'Scorchbeast';
UPDATE npc_creatures SET hit_table = 'eyebot' WHERE sourcebook_id <> 2
  AND (name LIKE '%Eyebot%' OR name IN ('ED-E', 'Liberator'));
UPDATE npc_creatures SET hit_table = 'sentry bot' WHERE sourcebook_id <> 2
  AND (name LIKE '%Sentry Bot%' OR name = 'Ahab');
UPDATE npc_creatures SET hit_table = 'turret' WHERE sourcebook_id <> 2
  AND (family = 'Turrets' OR name = 'Eliza''s Dragon');
UPDATE npc_creatures SET hit_table = 'Securitron' WHERE sourcebook_id <> 2 AND family = 'Securitrons';

UPDATE npc_characters SET hit_table = 'humanoid' WHERE sourcebook_id <> 2;
UPDATE npc_characters SET hit_table = 'Mister Handy' WHERE sourcebook_id <> 2 AND keywords LIKE '%Robot"%'
  AND (family = 'Mister Handy' OR name LIKE '%Handy%' OR name LIKE '%Gutsy%' OR name IN ('Rudy', 'Mr. Frothy', 'The Major'));
UPDATE npc_characters SET hit_table = 'Securitron' WHERE sourcebook_id <> 2 AND family = 'Securitrons';
