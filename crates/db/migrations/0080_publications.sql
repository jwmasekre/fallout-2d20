-- 8.4.0: what a character has read, and the perks publications teach.
-- Rare books (Wanderer's Guide Book p. 108) open a perk for good. Magazines
-- (core rulebook p. 172) teach theirs at the next level up, or it's forgotten.

-- Which perk a publication teaches.
CREATE TABLE publication_perks (
    consumable_id INTEGER PRIMARY KEY REFERENCES consumables (id),
    perk_id INTEGER NOT NULL REFERENCES perks (id)
);

-- One for every issue in the core rulebook, with what it does once learned.
INSERT INTO perks (id, name, description, ranks, rank_range, level_req, reqs, limits, sourcebook_id)
SELECT t.publication - 5, c.name, t.text, 1, 0, 1, '["Magazine"]', '[]', 1
FROM (
    SELECT 0 AS publication, '' AS text WHERE 0
    UNION ALL SELECT 210, 'Once per scene, when you succeed at a Sneak test to avoid notice, you may spend 1 AP to create a distraction somewhere within Medium range: whoever failed to detect you heads towards it.'
    UNION ALL SELECT 211, 'Your attacks against mirelurks inflict +1 CD damage.'
    UNION ALL SELECT 212, 'Your attacks against super mutants inflict +1 CD damage.'
    UNION ALL SELECT 213, 'You have +2 Physical and Energy damage resistance against robots.'
    UNION ALL SELECT 214, 'You have +2 Poison damage resistance.'
    UNION ALL SELECT 215, 'Your attacks with Accurate weapons inflict +1 CD damage.'
    UNION ALL SELECT 216, 'Your attacks against ghouls inflict +1 CD damage.'
    UNION ALL SELECT 217, 'You have +2 Radiation damage resistance.'
    UNION ALL SELECT 218, 'Your attacks with Energy Weapons inflict +1 CD damage.'
    UNION ALL SELECT 219, 'You have +2 Energy damage resistance.'
    UNION ALL SELECT 220, 'Your attacks inflict +1 CD damage when you spend one or more ammunition for bonus damage.'
    UNION ALL SELECT 221, 'Once per scene, when you butcher a creature, you find twice as much meat.'
    UNION ALL SELECT 222, 'Once per scene, an attack you make with a Thrown weapon (other than an Explosive) inflicts +2 CD damage.'
    UNION ALL SELECT 223, 'Once per scene, you may reduce the difficulty of crafting a weapon by 1 (minimum 0).'
    UNION ALL SELECT 224, 'Once per scene, when you scavenge from plants, you gain twice as much.'
    UNION ALL SELECT 225, 'Once per scene, an attack you make against a mammal or lizard inflicts +2 CD damage.'
    UNION ALL SELECT 226, 'Once per scene, one item of cooked food you make and eat heals +3 HP.'
    UNION ALL SELECT 227, 'Once per scene, you may reduce the difficulty of a test to resist catching a disease by 1 (minimum 0).'
    UNION ALL SELECT 228, 'Once per scene, when you find ammunition, you find +2 CD more shots.'
    UNION ALL SELECT 229, 'Once per scene, you may reduce the difficulty of repairing a damaged item by 1 (minimum 0).'
    UNION ALL SELECT 230, 'Once per scene, you heal +2 HP when you consume an alcoholic drink.'
    UNION ALL SELECT 231, 'When you succeed at an Unarmed attack and spend any AP to increase the damage, you may add the Stun damage effect to that attack.'
    UNION ALL SELECT 232, 'Whenever you are affected by a Blast weapon, you may spend 1 AP to fall prone. If you do, you have +3 to all damage resistances against the damage caused by that Blast.'
    UNION ALL SELECT 233, 'Whenever you attempt to repair an item, halve the amounts of the materials needed (round up).'
    UNION ALL SELECT 234, 'Once per scene, when you attack with an Energy Weapon, you may overcharge it: that attack inflicts +2 CD damage, and the weapon can''t be used to attack in the turn after, as it cools down.'
    UNION ALL SELECT 235, 'Once per scene, one successful melee attack you make inflicts +2 CD damage.'
    UNION ALL SELECT 236, 'Once per scene, you may add +1 to the difficulty of another character''s skill test to detect you.'
    UNION ALL SELECT 237, 'Once per scene, when you suffer Poison damage, you have +3 Poison damage resistance against it.'
    UNION ALL SELECT 238, 'Once per scene, one successful melee attack you make automatically inflicts a Critical Hit.'
    UNION ALL SELECT 239, 'Once per scene, one attack you make against ghouls inflicts +2 CD damage.'
    UNION ALL SELECT 240, 'Once per scene, when you make a melee attack with a Two-Handed melee weapon, it gains the Piercing 1 damage effect (or +1 to a Piercing effect it has).'
    UNION ALL SELECT 241, 'Once per scene, you may ignore one complication on a melee attack.'
    UNION ALL SELECT 242, 'Once per scene, you have +2 Physical damage resistance against one attack.'
    UNION ALL SELECT 243, 'Once per scene, you may gain +10 carry weight for that scene.'
    UNION ALL SELECT 244, 'Once per scene, you have +2 Energy damage resistance against one attack.'
    UNION ALL SELECT 245, 'Once per scene, one attack you make against robots inflicts +2 CD damage.'
    UNION ALL SELECT 246, 'Once per scene, one attack you make with a Laser weapon gains the Vicious damage effect, if it didn''t already have it.'
    UNION ALL SELECT 247, 'Once per scene, one attack you make with a Small Guns weapon gains the Vicious damage effect, if it didn''t already have it.'
    UNION ALL SELECT 248, 'Once per scene, you gain an extra 2 AP after one successful attack. This AP must be spent immediately: it can''t be saved.'
    UNION ALL SELECT 249, 'Once per scene, when you salvage a weapon, you gain 2 AP which may only be spent to salvage additional units of materials.'
    UNION ALL SELECT 250, 'Once per scene, you have +2 Physical or Energy damage resistance against one attack at night.'
    UNION ALL SELECT 251, 'Once per scene, one aimed attack you make with a weapon that lacks the Accurate quality inflicts +2 CD damage.'
    UNION ALL SELECT 252, 'Once per scene, one attack you make against yao guai inflicts +3 CD damage.'
    UNION ALL SELECT 253, 'Once per scene, one attack you make with a Plasma weapon gains the Vicious damage effect, if it didn''t already have it.'
    UNION ALL SELECT 254, 'Once per scene, one attack you make against an enemy of a lower level than you inflicts +2 CD damage.'
    UNION ALL SELECT 255, 'All party members have +1 maximum health points.'
    UNION ALL SELECT 256, 'Attacks from all party members inflict +1 CD damage.'
    UNION ALL SELECT 257, 'You regain twice as many HP from fruit and vegetables.'
    UNION ALL SELECT 258, 'At the start of each scene, add +1 AP to the group pool.'
    UNION ALL SELECT 259, 'You gain 1 Luck point when you consume an alcoholic drink. It is lost at the end of the scene if not used.'
    UNION ALL SELECT 260, 'All party members have +1 Physical damage resistance.'
    UNION ALL SELECT 261, 'The group AP pool may contain 1 AP more than normal.'
    UNION ALL SELECT 262, 'Choose one other magazine perk you have used before but not learned: that takes effect.'
    UNION ALL SELECT 263, 'You have +2 to all damage resistances against robots.'
    UNION ALL SELECT 264, 'Once per session, when you provide medical attention to another character and assist their END + Survival test to heal injuries, you may treat your assistance die as if it had rolled a 1.'
    UNION ALL SELECT 265, 'Once per scene, when you roll one or more complications on a Speech test, you may ignore those complications.'
    UNION ALL SELECT 266, 'Whenever you fail a Science test to hack into a computer terminal and would be locked out, you may choose not to be, so you can make another attempt.'
    UNION ALL SELECT 267, 'When you succeed or fail at a Barter test to haggle on the price of a trade, you may spend 1 Luck point to shift the price 10% in your favor. Each extra time in a session costs one more Luck point (1 the first time, 2 the second, 3 the third...).'
    UNION ALL SELECT 268, 'Once per scene, you may have +2 Physical and Energy damage resistance against robots.'
    UNION ALL SELECT 269, 'Once per scene, you may have +2 Physical and Energy damage resistance against plasma weapons.'
    UNION ALL SELECT 270, 'Once per scene, one attack you make with a Blast weapon inflicts +2 CD damage.'
    UNION ALL SELECT 271, 'Once per scene, after spending a fusion core charge, you may spend 1 Luck point: if you do, the charge is not spent.'
    UNION ALL SELECT 272, 'Once per scene, when you fire a Gatling weapon, you may consume ammunition at 8x the rate, rather than 10x.'
    UNION ALL SELECT 273, 'Once per scene, one attack you make against a mutated creature inflicts +2 CD damage.'
    UNION ALL SELECT 274, 'Once per scene, on one attack with an Energy Weapon, you inflict a Critical Hit if you inflict 3 or more damage after damage resistance (rather than 5 or more).'
    UNION ALL SELECT 275, 'Once per scene, when you inflict a Critical Hit, increase the total damage inflicted by +2.'
    UNION ALL SELECT 276, 'Once per scene, on one attack with a Big Gun, you inflict a Critical Hit if you inflict 3 or more damage after damage resistance (rather than 5 or more).'
    UNION ALL SELECT 277, 'Once per scene, when you roll the damage of an attack, you may spend a Luck point to turn up to three CD to any face, rather than rolling them.'
    UNION ALL SELECT 278, 'Once per scene, you may re-roll 1d20 on a Lockpicking test.'
    UNION ALL SELECT 279, 'Once per scene, when using a bobby pin, you may reduce the difficulty of a Lockpicking test by a further 1 (minimum 0).'
    UNION ALL SELECT 280, 'Once per scene, when scavenging or looting, you may spend 1 Luck point to find 2+2 CD bobby pins.'
    UNION ALL SELECT 281, 'Once per scene, when you successfully pick a lock, you may use the Reduce Time AP option without spending AP.'
    UNION ALL SELECT 282, 'Once per scene, when you suffer one or more complications on a Lockpicking test, you may spend 1 Luck point to ignore those complications.'
    UNION ALL SELECT 283, 'Spend 3 Luck points to avoid all damage from a single attack or hazard.'
    UNION ALL SELECT 284, 'Spend 2 Luck points to avoid all damage from an attack from a mutated human (including ghouls and super mutants).'
    UNION ALL SELECT 285, 'Spend 1 Luck point to avoid all damage from a Blast weapon.'
    UNION ALL SELECT 286, 'Spend 1 Luck point to avoid all damage from a single melee attack.'
    UNION ALL SELECT 287, 'Spend 1 Luck point to avoid all Energy damage from a single attack.'
    UNION ALL SELECT 288, 'Once per scene, if you are detected while sneaking, you have +2 Physical damage resistance against the first attack you receive after being detected.'
    UNION ALL SELECT 289, 'Once per scene, enemies suffer +1 difficulty on a test to detect you. This does not stack with any difficulty increases for poor light or darkness.'
    UNION ALL SELECT 290, 'Once per scene, you have +1 to all damage resistances against an attack from a character NPC.'
    UNION ALL SELECT 291, 'Once per scene, an attack you make against a character NPC inflicts +1 CD damage.'
    UNION ALL SELECT 292, 'Once per scene, when you spend a Luck point to re-roll a d20 on a PER test, instead count that die as if it had rolled a 1.'
    UNION ALL SELECT 293, 'Once per scene, when you suffer one or more complications on a Sneak test, you may ignore them.'
    UNION ALL SELECT 294, 'Once per scene, when an enemy aims before making an attack against you, you may cause them to lose the benefits of aiming.'
    UNION ALL SELECT 295, 'Once per scene, an unarmed attack or an attack with a knife inflicts +2 CD damage.'
    UNION ALL SELECT 296, 'Once per scene, when you use a Stealth Boy, it lasts for one additional turn.'
    UNION ALL SELECT 297, 'Once per scene, when you spend a Luck point to re-roll a d20 on an AGI test, instead count that die as if it had rolled a 1.'
    UNION ALL SELECT 298, 'Once per scene, a fruit or vegetable food item you consume heals twice as many HP.'
    UNION ALL SELECT 299, 'Once per scene, you have +2 to all damage resistances against an attack from an insect.'
    UNION ALL SELECT 300, 'Once per scene, when you consume irradiated food or drink, heal additional HP equal to the roll on the CD.'
    UNION ALL SELECT 301, 'Once per scene, when buying food or drink items, the price is shifted an additional 10% in your favor.'
    UNION ALL SELECT 302, 'Once per scene, you may reduce the difficulty of an Athletics test to swim by 1 (minimum 0).'
    UNION ALL SELECT 303, 'Once per scene, you have +1 defense against a melee attack.'
    UNION ALL SELECT 304, 'Once per scene, when you butcher an animal you''ve killed, and the amount of meat found can be increased by spending AP, you gain 1 bonus AP for that purpose. It is lost if not used.'
) t JOIN consumables c ON c.id = t.publication
WHERE c.type = 5 AND c.sourcebook_id = 1;

INSERT INTO publication_perks (consumable_id, perk_id)
SELECT c.id, p.id FROM consumables c JOIN perks p ON p.id = c.id - 5
WHERE c.type = 5 AND c.sourcebook_id = 1 AND p.reqs = '["Magazine"]';
-- a rare book's effect is the name of its perk
INSERT INTO publication_perks (consumable_id, perk_id)
SELECT c.id, p.id FROM consumables c JOIN perks p ON p.reqs = '[Book]' AND c.eff = '["' || p.name || '"]'
WHERE c.type = 5 AND c.sourcebook_id = 4;

INSERT INTO page_refs (kind, item_id, sourcebook_id, page)
SELECT 'perks', CAST(m.perk_id AS TEXT), r.sourcebook_id, r.page
FROM publication_perks m JOIN page_refs r ON r.kind = 'consumables' AND r.item_id = CAST(m.consumable_id AS TEXT)
WHERE r.sourcebook_id = 1;

-- By perk, not by publication: Master Infiltrator is in no book, so the GM says
-- when they can have it. `level` is the one they read it at.
CREATE TABLE character_reading (
    character_id TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
    perk_id INTEGER NOT NULL REFERENCES perks (id),
    level INTEGER NOT NULL,
    PRIMARY KEY (character_id, perk_id)
);
-- (never used)
DROP TABLE character_publications_read;
