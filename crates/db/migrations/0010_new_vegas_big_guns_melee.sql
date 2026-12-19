-- 0010_new_vegas_big_guns_melee
-- The last New Vegas weapons: the K9000 Cyberdog Gun (big guns), six melee
-- weapons and two unarmed ones, with their effects and qualities, and the
-- six mods unique to them (with perk requirements and recipes; recipes use
-- the Repair skill, rarity 2 = uncommon). Katana and Machete Gladius take
-- the Sword's and Machete's mods.
--
-- Slots: the book gives none for unique mods. Each weapon's two mods are put
-- in different slots so both can be fitted together (K9000: Mentat Chow in
-- Receiver, Resla Roil in Capacitors; Zap Glove: Overcharge in Blunt,
-- Unstable Energy Cell in Capacitors). Gauntlet and Hatchet mods use Blade.
--
-- The book's recipe tables list perks for the recipe too; there is no table
-- for weapon recipe perks, so only the mods' own perks are stored. (They
-- match, except Mentat Chow's recipe asks for Science! 1, the mod 2.)
-- Matched by name and only added when missing: safe to run twice.


-- mod: Mentat Chow
INSERT INTO weapon_mods (name, prefix, effects, slot, wgt, cost) SELECT 'Mentat Chow', 'Rapid', '["+1 Rate"]', 1, 0, 40 WHERE NOT EXISTS (SELECT 1 FROM weapon_mods WHERE name = 'Mentat Chow');
INSERT INTO weapon_mod_perks (mod_id, perk_id, rank) SELECT m.id, k.id, 2 FROM weapon_mods m, perks k WHERE m.name = 'Mentat Chow' AND k.name = 'Science' AND NOT EXISTS (SELECT 1 FROM weapon_mod_perks x WHERE x.mod_id = m.id AND x.perk_id = k.id);
INSERT INTO weapon_recipes (weapon_mod, complexity, rarity) SELECT m.id, 2, 2 FROM weapon_mods m WHERE m.name = 'Mentat Chow' AND NOT EXISTS (SELECT 1 FROM weapon_recipes r WHERE r.weapon_mod = m.id);
INSERT INTO weapon_recipe_skills (weapon_id, skill_id) SELECT r.id, k.id FROM weapon_recipes r JOIN weapon_mods m ON m.id = r.weapon_mod, skills k WHERE m.name = 'Mentat Chow' AND k.name = 'Repair' AND NOT EXISTS (SELECT 1 FROM weapon_recipe_skills x WHERE x.weapon_id = r.id AND x.skill_id = k.id);

-- mod: Resla Roil
INSERT INTO weapon_mods (name, prefix, effects, slot, wgt, cost) SELECT 'Resla Roil', 'Ruh Roh', '["+1CD Dam","Dam Type = Energy"]', 8, 5, 89 WHERE NOT EXISTS (SELECT 1 FROM weapon_mods WHERE name = 'Resla Roil');
INSERT INTO weapon_mod_perks (mod_id, perk_id, rank) SELECT m.id, k.id, 2 FROM weapon_mods m, perks k WHERE m.name = 'Resla Roil' AND k.name = 'Gun Nut' AND NOT EXISTS (SELECT 1 FROM weapon_mod_perks x WHERE x.mod_id = m.id AND x.perk_id = k.id);
INSERT INTO weapon_mod_perks (mod_id, perk_id, rank) SELECT m.id, k.id, 2 FROM weapon_mods m, perks k WHERE m.name = 'Resla Roil' AND k.name = 'Science' AND NOT EXISTS (SELECT 1 FROM weapon_mod_perks x WHERE x.mod_id = m.id AND x.perk_id = k.id);
INSERT INTO weapon_recipes (weapon_mod, complexity, rarity) SELECT m.id, 4, 2 FROM weapon_mods m WHERE m.name = 'Resla Roil' AND NOT EXISTS (SELECT 1 FROM weapon_recipes r WHERE r.weapon_mod = m.id);
INSERT INTO weapon_recipe_skills (weapon_id, skill_id) SELECT r.id, k.id FROM weapon_recipes r JOIN weapon_mods m ON m.id = r.weapon_mod, skills k WHERE m.name = 'Resla Roil' AND k.name = 'Repair' AND NOT EXISTS (SELECT 1 FROM weapon_recipe_skills x WHERE x.weapon_id = r.id AND x.skill_id = k.id);

-- mod: Serrated (Bladed Gauntlet)
INSERT INTO weapon_mods (name, prefix, effects, slot, wgt, cost) SELECT 'Serrated (Bladed Gauntlet)', 'Serrated', '["+1CD Dam","Gain Persistent"]', 13, 0, 25 WHERE NOT EXISTS (SELECT 1 FROM weapon_mods WHERE name = 'Serrated (Bladed Gauntlet)');
INSERT INTO weapon_mod_perks (mod_id, perk_id, rank) SELECT m.id, k.id, 2 FROM weapon_mods m, perks k WHERE m.name = 'Serrated (Bladed Gauntlet)' AND k.name = 'Blacksmith' AND NOT EXISTS (SELECT 1 FROM weapon_mod_perks x WHERE x.mod_id = m.id AND x.perk_id = k.id);
INSERT INTO weapon_recipes (weapon_mod, complexity, rarity) SELECT m.id, 3, 2 FROM weapon_mods m WHERE m.name = 'Serrated (Bladed Gauntlet)' AND NOT EXISTS (SELECT 1 FROM weapon_recipes r WHERE r.weapon_mod = m.id);
INSERT INTO weapon_recipe_skills (weapon_id, skill_id) SELECT r.id, k.id FROM weapon_recipes r JOIN weapon_mods m ON m.id = r.weapon_mod, skills k WHERE m.name = 'Serrated (Bladed Gauntlet)' AND k.name = 'Repair' AND NOT EXISTS (SELECT 1 FROM weapon_recipe_skills x WHERE x.weapon_id = r.id AND x.skill_id = k.id);

-- mod: Balanced Handle
INSERT INTO weapon_mods (name, prefix, effects, slot, wgt, cost) SELECT 'Balanced Handle', 'Throwing', '["+1CD Dam","Gain Thrown (C)"]', 13, 0, 10 WHERE NOT EXISTS (SELECT 1 FROM weapon_mods WHERE name = 'Balanced Handle');
INSERT INTO weapon_mod_perks (mod_id, perk_id, rank) SELECT m.id, k.id, 1 FROM weapon_mods m, perks k WHERE m.name = 'Balanced Handle' AND k.name = 'Blacksmith' AND NOT EXISTS (SELECT 1 FROM weapon_mod_perks x WHERE x.mod_id = m.id AND x.perk_id = k.id);
INSERT INTO weapon_recipes (weapon_mod, complexity, rarity) SELECT m.id, 1, 2 FROM weapon_mods m WHERE m.name = 'Balanced Handle' AND NOT EXISTS (SELECT 1 FROM weapon_recipes r WHERE r.weapon_mod = m.id);
INSERT INTO weapon_recipe_skills (weapon_id, skill_id) SELECT r.id, k.id FROM weapon_recipes r JOIN weapon_mods m ON m.id = r.weapon_mod, skills k WHERE m.name = 'Balanced Handle' AND k.name = 'Repair' AND NOT EXISTS (SELECT 1 FROM weapon_recipe_skills x WHERE x.weapon_id = r.id AND x.skill_id = k.id);

-- mod: Overcharge
INSERT INTO weapon_mods (name, prefix, effects, slot, wgt, cost) SELECT 'Overcharge', 'Overcharged', '["+1CD Dam"]', 14, 0, 25 WHERE NOT EXISTS (SELECT 1 FROM weapon_mods WHERE name = 'Overcharge');
INSERT INTO weapon_mod_perks (mod_id, perk_id, rank) SELECT m.id, k.id, 1 FROM weapon_mods m, perks k WHERE m.name = 'Overcharge' AND k.name = 'Blacksmith' AND NOT EXISTS (SELECT 1 FROM weapon_mod_perks x WHERE x.mod_id = m.id AND x.perk_id = k.id);
INSERT INTO weapon_mod_perks (mod_id, perk_id, rank) SELECT m.id, k.id, 1 FROM weapon_mods m, perks k WHERE m.name = 'Overcharge' AND k.name = 'Science' AND NOT EXISTS (SELECT 1 FROM weapon_mod_perks x WHERE x.mod_id = m.id AND x.perk_id = k.id);
INSERT INTO weapon_recipes (weapon_mod, complexity, rarity) SELECT m.id, 3, 2 FROM weapon_mods m WHERE m.name = 'Overcharge' AND NOT EXISTS (SELECT 1 FROM weapon_recipes r WHERE r.weapon_mod = m.id);
INSERT INTO weapon_recipe_skills (weapon_id, skill_id) SELECT r.id, k.id FROM weapon_recipes r JOIN weapon_mods m ON m.id = r.weapon_mod, skills k WHERE m.name = 'Overcharge' AND k.name = 'Repair' AND NOT EXISTS (SELECT 1 FROM weapon_recipe_skills x WHERE x.weapon_id = r.id AND x.skill_id = k.id);

-- mod: Unstable Energy Cell
INSERT INTO weapon_mods (name, prefix, effects, slot, wgt, cost) SELECT 'Unstable Energy Cell', 'Shocking', '["Gain Arc"]', 8, 0, 40 WHERE NOT EXISTS (SELECT 1 FROM weapon_mods WHERE name = 'Unstable Energy Cell');
INSERT INTO weapon_mod_perks (mod_id, perk_id, rank) SELECT m.id, k.id, 1 FROM weapon_mods m, perks k WHERE m.name = 'Unstable Energy Cell' AND k.name = 'Blacksmith' AND NOT EXISTS (SELECT 1 FROM weapon_mod_perks x WHERE x.mod_id = m.id AND x.perk_id = k.id);
INSERT INTO weapon_mod_perks (mod_id, perk_id, rank) SELECT m.id, k.id, 2 FROM weapon_mods m, perks k WHERE m.name = 'Unstable Energy Cell' AND k.name = 'Science' AND NOT EXISTS (SELECT 1 FROM weapon_mod_perks x WHERE x.mod_id = m.id AND x.perk_id = k.id);
INSERT INTO weapon_recipes (weapon_mod, complexity, rarity) SELECT m.id, 4, 2 FROM weapon_mods m WHERE m.name = 'Unstable Energy Cell' AND NOT EXISTS (SELECT 1 FROM weapon_recipes r WHERE r.weapon_mod = m.id);
INSERT INTO weapon_recipe_skills (weapon_id, skill_id) SELECT r.id, k.id FROM weapon_recipes r JOIN weapon_mods m ON m.id = r.weapon_mod, skills k WHERE m.name = 'Unstable Energy Cell' AND k.name = 'Repair' AND NOT EXISTS (SELECT 1 FROM weapon_recipe_skills x WHERE x.weapon_id = r.id AND x.skill_id = k.id);

-- K9000 Cyberdog Gun
INSERT INTO weapons (name, type, dam, dtype, rate, range, wgt, cost, rarity, ammo, sourcebook_id) SELECT 'K9000 Cyberdog Gun', 3, '4', 'Ph', 5, 'M', 27, 625, 5, NULL, 6 WHERE NOT EXISTS (SELECT 1 FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val) SELECT (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6), d.id, NULL FROM dam_effects d WHERE d.name = 'Burst' AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6) AND x.effect_id = d.id);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val) SELECT (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6), d.id, NULL FROM dam_effects d WHERE d.name = 'Spread' AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6) AND x.effect_id = d.id);
INSERT INTO weapon_quals (weapon_id, qual_id, qual_val) SELECT (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6), q.id, NULL FROM qualities q WHERE q.name = 'Accurate' AND NOT EXISTS (SELECT 1 FROM weapon_quals x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6) AND x.qual_id = q.id);
INSERT INTO weapon_quals (weapon_id, qual_id, qual_val) SELECT (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6), q.id, NULL FROM qualities q WHERE q.name = 'Gatling' AND NOT EXISTS (SELECT 1 FROM weapon_quals x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6) AND x.qual_id = q.id);
INSERT INTO weapon_quals (weapon_id, qual_id, qual_val) SELECT (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6), q.id, NULL FROM qualities q WHERE q.name = 'Two-Handed' AND NOT EXISTS (SELECT 1 FROM weapon_quals x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6) AND x.qual_id = q.id);
INSERT INTO weapon_slot_available (weapon_id, slot_id) SELECT (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6), 1 WHERE NOT EXISTS (SELECT 1 FROM weapon_slot_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6) AND x.slot_id = 1);
INSERT INTO weapon_slot_available (weapon_id, slot_id) SELECT (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6), 8 WHERE NOT EXISTS (SELECT 1 FROM weapon_slot_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6) AND x.slot_id = 8);
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6), m.id FROM weapon_mods m WHERE m.name = 'Mentat Chow' AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6) AND x.mod_id = m.id);
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6), m.id FROM weapon_mods m WHERE m.name = 'Resla Roil' AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'K9000 Cyberdog Gun' AND sourcebook_id = 6) AND x.mod_id = m.id);

-- Bladed Gauntlet
INSERT INTO weapons (name, type, dam, dtype, rate, range, wgt, cost, rarity, ammo, sourcebook_id) SELECT 'Bladed Gauntlet', 17, '3', 'Ph', 0, 'R', 10, 60, 3, NULL, 6 WHERE NOT EXISTS (SELECT 1 FROM weapons WHERE name = 'Bladed Gauntlet' AND sourcebook_id = 6);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val) SELECT (SELECT id FROM weapons WHERE name = 'Bladed Gauntlet' AND sourcebook_id = 6), d.id, 1 FROM dam_effects d WHERE d.name = 'Piercing X' AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Bladed Gauntlet' AND sourcebook_id = 6) AND x.effect_id = d.id);
INSERT INTO weapon_slot_available (weapon_id, slot_id) SELECT (SELECT id FROM weapons WHERE name = 'Bladed Gauntlet' AND sourcebook_id = 6), 13 WHERE NOT EXISTS (SELECT 1 FROM weapon_slot_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Bladed Gauntlet' AND sourcebook_id = 6) AND x.slot_id = 13);
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT (SELECT id FROM weapons WHERE name = 'Bladed Gauntlet' AND sourcebook_id = 6), m.id FROM weapon_mods m WHERE m.name = 'Serrated (Bladed Gauntlet)' AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Bladed Gauntlet' AND sourcebook_id = 6) AND x.mod_id = m.id);

-- Hatchet
INSERT INTO weapons (name, type, dam, dtype, rate, range, wgt, cost, rarity, ammo, sourcebook_id) SELECT 'Hatchet', 8, '4', 'Ph', 0, 'R', 3, 20, 1, NULL, 6 WHERE NOT EXISTS (SELECT 1 FROM weapons WHERE name = 'Hatchet' AND sourcebook_id = 6);
INSERT INTO weapon_slot_available (weapon_id, slot_id) SELECT (SELECT id FROM weapons WHERE name = 'Hatchet' AND sourcebook_id = 6), 13 WHERE NOT EXISTS (SELECT 1 FROM weapon_slot_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Hatchet' AND sourcebook_id = 6) AND x.slot_id = 13);
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT (SELECT id FROM weapons WHERE name = 'Hatchet' AND sourcebook_id = 6), m.id FROM weapon_mods m WHERE m.name = 'Balanced Handle' AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Hatchet' AND sourcebook_id = 6) AND x.mod_id = m.id);

-- Katana
INSERT INTO weapons (name, type, dam, dtype, rate, range, wgt, cost, rarity, ammo, sourcebook_id) SELECT 'Katana', 8, '5', 'Ph', 0, 'R', 3, 75, 3, NULL, 6 WHERE NOT EXISTS (SELECT 1 FROM weapons WHERE name = 'Katana' AND sourcebook_id = 6);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val) SELECT (SELECT id FROM weapons WHERE name = 'Katana' AND sourcebook_id = 6), d.id, 2 FROM dam_effects d WHERE d.name = 'Piercing X' AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Katana' AND sourcebook_id = 6) AND x.effect_id = d.id);
INSERT INTO weapon_quals (weapon_id, qual_id, qual_val) SELECT (SELECT id FROM weapons WHERE name = 'Katana' AND sourcebook_id = 6), q.id, NULL FROM qualities q WHERE q.name = 'Parry' AND NOT EXISTS (SELECT 1 FROM weapon_quals x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Katana' AND sourcebook_id = 6) AND x.qual_id = q.id);
INSERT INTO weapon_slot_available (weapon_id, slot_id) SELECT DISTINCT (SELECT id FROM weapons WHERE name = 'Katana' AND sourcebook_id = 6), a.slot_id FROM weapon_slot_available a WHERE a.weapon_id = (SELECT id FROM weapons WHERE name = 'Sword' AND sourcebook_id = 1) AND NOT EXISTS (SELECT 1 FROM weapon_slot_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Katana' AND sourcebook_id = 6) AND x.slot_id = a.slot_id);
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT DISTINCT (SELECT id FROM weapons WHERE name = 'Katana' AND sourcebook_id = 6), a.mod_id FROM weapon_mod_available a WHERE a.weapon_id = (SELECT id FROM weapons WHERE name = 'Sword' AND sourcebook_id = 1) AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Katana' AND sourcebook_id = 6) AND x.mod_id = a.mod_id);

-- Machete Gladius
INSERT INTO weapons (name, type, dam, dtype, rate, range, wgt, cost, rarity, ammo, sourcebook_id) SELECT 'Machete Gladius', 8, '4', 'Ph', 0, 'R', 4, 40, 3, NULL, 6 WHERE NOT EXISTS (SELECT 1 FROM weapons WHERE name = 'Machete Gladius' AND sourcebook_id = 6);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val) SELECT (SELECT id FROM weapons WHERE name = 'Machete Gladius' AND sourcebook_id = 6), d.id, 1 FROM dam_effects d WHERE d.name = 'Piercing X' AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Machete Gladius' AND sourcebook_id = 6) AND x.effect_id = d.id);
INSERT INTO weapon_quals (weapon_id, qual_id, qual_val) SELECT (SELECT id FROM weapons WHERE name = 'Machete Gladius' AND sourcebook_id = 6), q.id, NULL FROM qualities q WHERE q.name = 'Parry' AND NOT EXISTS (SELECT 1 FROM weapon_quals x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Machete Gladius' AND sourcebook_id = 6) AND x.qual_id = q.id);
INSERT INTO weapon_slot_available (weapon_id, slot_id) SELECT DISTINCT (SELECT id FROM weapons WHERE name = 'Machete Gladius' AND sourcebook_id = 6), a.slot_id FROM weapon_slot_available a WHERE a.weapon_id = (SELECT id FROM weapons WHERE name = 'Machete' AND sourcebook_id = 1) AND NOT EXISTS (SELECT 1 FROM weapon_slot_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Machete Gladius' AND sourcebook_id = 6) AND x.slot_id = a.slot_id);
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT DISTINCT (SELECT id FROM weapons WHERE name = 'Machete Gladius' AND sourcebook_id = 6), a.mod_id FROM weapon_mod_available a WHERE a.weapon_id = (SELECT id FROM weapons WHERE name = 'Machete' AND sourcebook_id = 1) AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Machete Gladius' AND sourcebook_id = 6) AND x.mod_id = a.mod_id);

-- Rebar Club
INSERT INTO weapons (name, type, dam, dtype, rate, range, wgt, cost, rarity, ammo, sourcebook_id) SELECT 'Rebar Club', 8, '5', 'Ph', 0, 'R', 15, 20, 1, NULL, 6 WHERE NOT EXISTS (SELECT 1 FROM weapons WHERE name = 'Rebar Club' AND sourcebook_id = 6);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val) SELECT (SELECT id FROM weapons WHERE name = 'Rebar Club' AND sourcebook_id = 6), d.id, NULL FROM dam_effects d WHERE d.name = 'Stun' AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Rebar Club' AND sourcebook_id = 6) AND x.effect_id = d.id);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val) SELECT (SELECT id FROM weapons WHERE name = 'Rebar Club' AND sourcebook_id = 6), d.id, NULL FROM dam_effects d WHERE d.name = 'Breaking' AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Rebar Club' AND sourcebook_id = 6) AND x.effect_id = d.id);
INSERT INTO weapon_quals (weapon_id, qual_id, qual_val) SELECT (SELECT id FROM weapons WHERE name = 'Rebar Club' AND sourcebook_id = 6), q.id, NULL FROM qualities q WHERE q.name = 'Two-Handed' AND NOT EXISTS (SELECT 1 FROM weapon_quals x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Rebar Club' AND sourcebook_id = 6) AND x.qual_id = q.id);

-- Straight Razor
INSERT INTO weapons (name, type, dam, dtype, rate, range, wgt, cost, rarity, ammo, sourcebook_id) SELECT 'Straight Razor', 8, '3', 'Ph', 0, 'R', 1, 40, 2, NULL, 6 WHERE NOT EXISTS (SELECT 1 FROM weapons WHERE name = 'Straight Razor' AND sourcebook_id = 6);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val) SELECT (SELECT id FROM weapons WHERE name = 'Straight Razor' AND sourcebook_id = 6), d.id, NULL FROM dam_effects d WHERE d.name = 'Vicious' AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Straight Razor' AND sourcebook_id = 6) AND x.effect_id = d.id);
INSERT INTO weapon_quals (weapon_id, qual_id, qual_val) SELECT (SELECT id FROM weapons WHERE name = 'Straight Razor' AND sourcebook_id = 6), q.id, NULL FROM qualities q WHERE q.name = 'Concealed' AND NOT EXISTS (SELECT 1 FROM weapon_quals x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Straight Razor' AND sourcebook_id = 6) AND x.qual_id = q.id);

-- Thermic Lance
INSERT INTO weapons (name, type, dam, dtype, rate, range, wgt, cost, rarity, ammo, sourcebook_id) SELECT 'Thermic Lance', 8, '9', 'En', 0, 'R', 25, 500, 5, NULL, 6 WHERE NOT EXISTS (SELECT 1 FROM weapons WHERE name = 'Thermic Lance' AND sourcebook_id = 6);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val) SELECT (SELECT id FROM weapons WHERE name = 'Thermic Lance' AND sourcebook_id = 6), d.id, 2 FROM dam_effects d WHERE d.name = 'Piercing X' AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Thermic Lance' AND sourcebook_id = 6) AND x.effect_id = d.id);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val) SELECT (SELECT id FROM weapons WHERE name = 'Thermic Lance' AND sourcebook_id = 6), d.id, NULL FROM dam_effects d WHERE d.name = 'Vicious' AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Thermic Lance' AND sourcebook_id = 6) AND x.effect_id = d.id);
INSERT INTO weapon_quals (weapon_id, qual_id, qual_val) SELECT (SELECT id FROM weapons WHERE name = 'Thermic Lance' AND sourcebook_id = 6), q.id, NULL FROM qualities q WHERE q.name = 'Two-Handed' AND NOT EXISTS (SELECT 1 FROM weapon_quals x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Thermic Lance' AND sourcebook_id = 6) AND x.qual_id = q.id);
INSERT INTO weapon_quals (weapon_id, qual_id, qual_val) SELECT (SELECT id FROM weapons WHERE name = 'Thermic Lance' AND sourcebook_id = 6), q.id, NULL FROM qualities q WHERE q.name = 'Parry' AND NOT EXISTS (SELECT 1 FROM weapon_quals x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Thermic Lance' AND sourcebook_id = 6) AND x.qual_id = q.id);

-- Zap Glove
INSERT INTO weapons (name, type, dam, dtype, rate, range, wgt, cost, rarity, ammo, sourcebook_id) SELECT 'Zap Glove', 17, '5', 'En', 0, 'R', 3, 215, 4, NULL, 6 WHERE NOT EXISTS (SELECT 1 FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val) SELECT (SELECT id FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6), d.id, NULL FROM dam_effects d WHERE d.name = 'Stun' AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6) AND x.effect_id = d.id);
INSERT INTO weapon_quals (weapon_id, qual_id, qual_val) SELECT (SELECT id FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6), q.id, NULL FROM qualities q WHERE q.name = 'Surge' AND NOT EXISTS (SELECT 1 FROM weapon_quals x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6) AND x.qual_id = q.id);
INSERT INTO weapon_slot_available (weapon_id, slot_id) SELECT (SELECT id FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6), 8 WHERE NOT EXISTS (SELECT 1 FROM weapon_slot_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6) AND x.slot_id = 8);
INSERT INTO weapon_slot_available (weapon_id, slot_id) SELECT (SELECT id FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6), 14 WHERE NOT EXISTS (SELECT 1 FROM weapon_slot_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6) AND x.slot_id = 14);
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT (SELECT id FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6), m.id FROM weapon_mods m WHERE m.name = 'Overcharge' AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6) AND x.mod_id = m.id);
INSERT INTO weapon_mod_available (weapon_id, mod_id) SELECT (SELECT id FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6), m.id FROM weapon_mods m WHERE m.name = 'Unstable Energy Cell' AND NOT EXISTS (SELECT 1 FROM weapon_mod_available x WHERE x.weapon_id = (SELECT id FROM weapons WHERE name = 'Zap Glove' AND sourcebook_id = 6) AND x.mod_id = m.id);
