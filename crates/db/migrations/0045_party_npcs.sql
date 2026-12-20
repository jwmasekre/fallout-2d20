-- 2.3.0: a party's NPCs (allies, companions, recurring NPCs), their
-- reputation with each party character, companion perks (Settler's Guide)
-- and automatron parts (Settler's Guide). The old, never used
-- active_npc_* tables are left alone; party_npcs replaces them.

CREATE TABLE party_npcs (
  "id" TEXT PRIMARY KEY, -- uuid
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "role" TEXT NOT NULL DEFAULT 'npc', -- companion / ally / npc
  "owner_id" TEXT REFERENCES characters (id) ON DELETE SET NULL,
  "draft" TEXT NOT NULL, -- the party's copy of the NPC (NpcDraft JSON)
  "source" TEXT, -- the codex NPC it was copied from
  "current_health" INTEGER,
  "luck_points" INTEGER,
  "injuries" TEXT, -- JSON list of location names
  "notes" TEXT,
  "companion_perks" TEXT, -- JSON list of perk names taken as a companion
  "pending_attributes" INTEGER NOT NULL DEFAULT 0, -- companion level-up points not yet spent
  "pending_skills" INTEGER NOT NULL DEFAULT 0,
  "sort" INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX party_npcs_party ON party_npcs (party_id);

CREATE TABLE npc_reputation (
  "party_npc_id" TEXT NOT NULL REFERENCES party_npcs (id) ON DELETE CASCADE,
  "character_id" TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  "rank" INTEGER NOT NULL DEFAULT 2, -- 0 hostile .. 5 allied
  "negative" INTEGER NOT NULL DEFAULT 0, -- negative influences (each +1 complication range)
  "notes" TEXT,
  PRIMARY KEY (party_npc_id, character_id)
);

CREATE TABLE companion_perks (
  "id" INTEGER PRIMARY KEY,
  "name" TEXT NOT NULL,
  "description" TEXT NOT NULL,
  "sourcebook_id" INTEGER REFERENCES sourcebooks (id)
);

INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (1, 'A Sense for Danger', 'Your companion is known to pick up on subtle, often imperceptible signs of trouble that you might otherwise be unaware of. At the start of combat, if any enemies would act before you (because of surprise, because they have a higher Initiative, or because the GM spent Luck to have them act first), roll a CD; add AP to the group pool from your companion''s warning equal to the total rolled on the CD (Effects count as 1).', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (2, 'Aggressive', 'Your companion is quick to action when it senses prey. When the companion enters a scene, immediately generate 1 Action Point for the group pool.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (3, 'Coordinated', 'Your companion takes a little more initiative to help you out. When you take a major action, if the companion does not assist, then you may spend 1 AP to allow the companion to take a major action of your choice, rolling their own skill test as if they were a player character.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (4, 'Fierce Loyalty', 'Your companion is highly protective of you and adds +1 to your Defense while within the same zone as you, at the cost of being hit by any attack against you which suffers a complication. If you begin dying, your companion may spend your Luck points, and re-roll 1d20 on any attack made while within close range of you.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (5, 'Find the Hidden Path', 'Your companion is used to staying out of sight, and they can guide you along unseen routes. When your companion assists on a Sneak test, ignore the first complication generated on the skill test.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (6, 'Forager', 'Your companion can find food and water for themselves in the wild, and this activity can often help their owner find additional supplies too. Whenever you scavenge a location and your companion assists, you reduce the difficulty of the test by 1, to a minimum of 0. In addition, if your test is successful, you gain one bonus AP from your companion, which may only be spent to make an additional roll for an item.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (7, 'Helpful Awareness', 'This companion''s senses are extremely keen, and their awareness of their surroundings can warn their owner of things that may not be immediately apparent to human senses. When the companion assists their owner on any PER-based test, the difficulty of the test is reduced by 1, to a minimum of 0.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (8, 'Indefatigable', 'Your companion does not tire easily, and it works to keep you going just a little longer. The first time you or your companion would suffer Fatigue, ignore that instance of Fatigue. You regain the use of this ability once you and your companion have both slept for six or more hours.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (9, 'Judge of Character', 'The companion has a sense for people and has a strong reaction to anyone it regards as a threat. When your companion meets an NPC, you may spend 1 Luck point to let the companion make a PER + Observation test, opposed by the NPC''s CHA + Survival, immediately to judge whether that NPC is a danger to the companion''s owner.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (10, 'Mighty Beast', 'When this companion rolls STR or Body as part of a skill test or to assist, they may re-roll one d20. In addition, if the companion assists when its owner makes a melee attack, the owner may spend 1 AP to add the Stun effect to that attack and knock the target prone if they become stunned.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (11, 'Pack Hunter', 'The companion is used to hunting as a group, carefully encircling prey to trap them. At the start of a scene, you may spend 1 Luck point to declare the companion to be ''prowling'' and will not be present: they are somewhere nearby, waiting. At any point during the scene (at the start of any of your turns in combat) the companion may appear, emerging from hiding. They may appear anywhere, so long as there is darkness or some other sort of concealment to emerge from.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (12, 'Ready to Fight', 'This companion has been trained for battle. When you succeed at an attack, your companion attacks as well, choosing to make a ranged attack or a melee attack (it may need to move before making this attack). The companion''s attack hits automatically, but inflicts half the listed damage (round up), to a minimum of 2 CD. If the companion is a Creature with natural melee attacks, at 5th level, and every 5 levels beyond that, add +1 CD damage to one of the creature''s natural melee attacks.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (13, 'Soulful Eyes', 'The companion''s gaze and demeanor are striking, impressive, or endearing, and few people find themselves able to dislike the companion. When you make a CHA + Speech test, the companion may assist, and you may re-roll 1d20 from your dice pool.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (14, 'Swift Runner', 'When this companion rolls AGI as part of a skill test or to assist, a successful test generates one bonus AP. Bonus Momentum cannot be saved. In addition, your companion may move up to two zones, rather than one as a move minor action, or up to three zones as a sprint major action.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (15, 'Teamwork', 'The companion has been trained to accept commands from more than just a single owner. Each turn in combat, you may select a different ally within medium range; the companion assists that ally as if they were the companion''s owner during that turn. No character can be assisted by more than one companion per turn.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (16, 'Tough Old Beast', 'The companion is sturdy, resilient, and too stubborn to stay down. The companion''s maximum HP is increased by an amount equal to your LUC. At 5th level, and every 5 levels afterwards, add +1 to either the Physical or Energy Damage Resistance of the creature.', 3);
INSERT INTO companion_perks (id, name, description, sourcebook_id) VALUES (17, 'Tracker', 'The companion''s keen senses allow them to detect the trails left by prey and threats alike, and they''re trained to guide their owner to follow those trails. Whenever the companion makes a skill test, or assists a skill test, to track another creature, the difficulty of the test is reduced by 1, to a minimum of 0. In addition, the companion may re-roll its dice when it assists on these skill tests.', 3);

CREATE TABLE robot_parts (
  "id" INTEGER PRIMARY KEY,
  "slot" TEXT NOT NULL, -- torso / legs / head / arm / attachment / mod
  "name" TEXT NOT NULL,
  "complexity" INTEGER NOT NULL,
  "perks" TEXT NOT NULL, -- e.g. "Robotics Expert 2, Science! 1"
  "rarity" TEXT NOT NULL,
  "body" INTEGER,
  "carry_weight" INTEGER,
  "mind" INTEGER,
  "other" INTEGER,
  "melee" INTEGER,
  "guns" INTEGER,
  "note" TEXT, -- abilities given, or (attachments, mods) the crafting skill
  "sourcebook_id" INTEGER REFERENCES sourcebooks (id)
);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (1, 'torso', 'Mister Handy Torso', 4, 'Robotics Expert 1', 'Uncommon', 5, 150, NULL, NULL, NULL, NULL, 'three arm slots; only Mister Handy eye stalks as heads', 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (2, 'torso', 'Protectron Torso', 4, 'Robotics Expert 1', 'Uncommon', 5, 225, NULL, NULL, NULL, NULL, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (3, 'torso', 'Assaultron Torso', 5, 'Robotics Expert 2', 'Uncommon', 9, 150, NULL, NULL, NULL, NULL, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (4, 'torso', 'Robobrain Torso', 6, 'Robotics Expert 2, Science! 1', 'Rare', 6, 150, NULL, NULL, NULL, NULL, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (5, 'torso', 'Sentry Bot Torso', 7, 'Armorer 1, Robotics Expert 3, Science! 2', 'Rare', 10, 225, NULL, NULL, NULL, NULL, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (6, 'legs', 'Mister Handy Thruster', 4, 'Robotics Expert 1', 'Uncommon', NULL, NULL, NULL, NULL, NULL, NULL, 'Jet Propulsion', 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (7, 'legs', 'Protectron Legs', 3, 'Robotics Expert 1', 'Uncommon', NULL, NULL, NULL, NULL, NULL, NULL, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (8, 'legs', 'Assaultron Legs', 5, 'Robotics Expert 2', 'Uncommon', NULL, NULL, NULL, NULL, NULL, NULL, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (9, 'legs', 'Robobrain Treads', 5, 'Robotics Expert 2, Science! 1', 'Uncommon', NULL, NULL, NULL, NULL, NULL, NULL, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (10, 'legs', 'Sentry Legs', 6, 'Armorer 1, Robotics Expert 3', 'Rare', NULL, NULL, NULL, NULL, NULL, NULL, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (11, 'head', 'Protectron Head', 4, 'Robotics Expert 1', 'Uncommon', NULL, NULL, 5, 2, NULL, NULL, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (12, 'head', 'Mister Handy Eye Stalk', 4, 'Robotics Expert 1, Science! 1', 'Uncommon', NULL, NULL, 7, 3, NULL, NULL, '360 Vision', 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (13, 'head', 'Assaultron Head', 6, 'Robotics Expert 2, Science! 1', 'Uncommon', NULL, NULL, 6, 4, NULL, NULL, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (14, 'head', 'Assaultron Head Laser', 7, 'Robotics Expert 2, Science! 2', 'Rare', NULL, NULL, 6, 4, NULL, NULL, 'includes the Assaultron head laser (Settler''s Guide p.92)', 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (15, 'head', 'Robobrain Head', 6, 'Robotics Expert 2, Science! 3', 'Rare', NULL, NULL, 7, 3, NULL, NULL, 'includes a mesmetron (Settler''s Guide p.93)', 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (16, 'head', 'Sentry Bot Head', 6, 'Armorer 1, Robotics Expert 2, Science! 2', 'Rare', NULL, NULL, 6, 4, NULL, NULL, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (17, 'arm', 'Protectron Arm', 4, 'Robotics Expert 1', 'Uncommon', NULL, NULL, NULL, NULL, 2, 2, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (18, 'arm', 'Mister Handy Arm', 5, 'Robotics Expert 1', 'Uncommon', NULL, NULL, NULL, NULL, 3, 1, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (19, 'arm', 'Assaultron Arm', 5, 'Robotics Expert 2', 'Uncommon', NULL, NULL, NULL, NULL, 5, 5, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (20, 'arm', 'Robobrain Arm', 5, 'Robotics Expert 2, Science! 1', 'Rare', NULL, NULL, NULL, NULL, 5, 4, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (21, 'arm', 'Sentry Bot Arm', 6, 'Armorer 1, Robotics Expert 3, Science! 1', 'Rare', NULL, NULL, NULL, NULL, 4, 5, NULL, 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (22, 'attachment', 'Buzz Saw', 3, 'Blacksmith 1', 'Uncommon', NULL, NULL, NULL, NULL, NULL, NULL, 'Repair', 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (23, 'attachment', 'Construction Claw', 3, 'Blacksmith 1', 'Uncommon', NULL, NULL, NULL, NULL, NULL, NULL, 'Repair', 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (24, 'attachment', 'Cryojet', 4, 'Robotics Expert 1, Science! 1', 'Uncommon', NULL, NULL, NULL, NULL, NULL, NULL, 'Science', 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (25, 'attachment', 'Drill', 3, 'Blacksmith 2', 'Uncommon', NULL, NULL, NULL, NULL, NULL, NULL, 'Repair', 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (26, 'attachment', 'Vice Grip', 4, 'Blacksmith 3', 'Uncommon', NULL, NULL, NULL, NULL, NULL, NULL, 'Repair', 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (27, 'mod', 'Shock Mod', 4, 'Robotics Expert 2, Science! 1', 'Uncommon', NULL, NULL, NULL, NULL, NULL, NULL, 'Science', 3);
INSERT INTO robot_parts (id, slot, name, complexity, perks, rarity, body, carry_weight, mind, other, melee, guns, note, sourcebook_id) VALUES (28, 'mod', 'Stun Mod', 4, 'Robotics Expert 2, Science! 1', 'Uncommon', NULL, NULL, NULL, NULL, NULL, NULL, 'Science', 3);
