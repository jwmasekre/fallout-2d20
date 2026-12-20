"""Writes NPC migrations from the data modules. Usage: python3 gen.py 0027"""
import json, sys, uuid

NS = uuid.UUID("6f1d2c1e-6a43-4f61-9a0e-2d20fa110000")
SKILLS = ["athletics", "barter", "bigGuns", "energyWeapons", "explosives", "lockpick", "medicine",
          "meleeWeapons", "pilot", "repair", "science", "smallGuns", "sneak", "speech", "survival",
          "throwing", "unarmed"]
SPECIAL = ["strength", "perception", "endurance", "charisma", "intelligence", "agility", "luck"]

def q(v):
    if v is None: return "NULL"
    if isinstance(v, bool): return "1" if v else "0"
    if isinstance(v, int): return str(v)
    if isinstance(v, (list, dict)): v = json.dumps(v, ensure_ascii=False)
    return "'" + str(v).replace("'", "''") + "'"

def npc_id(book, name): return str(uuid.uuid5(NS, f"{book}/{name}"))

def creature_insert(c, book):
    row = {"name": c["name"], "lvl": c["lvl"], "type": c.get("type", 1), "keywords": c["keywords"],
           "body": c["body"], "mind": c["mind"], "melee": c["melee"], "guns": c["guns"], "other": c["other"],
           "defense": c["defense"], "initiative": c["initiative"], "health": c["health"],
           "phys_dr": c["phys"], "enrg_dr": c["enrg"], "rads_dr": c["rads"], "pois_dr": c["pois"],
           "attacks": c["attacks"], "abilities": c["abilities"], "butcher": c.get("butcher"),
           "salvage": c.get("salvage"), "caps": c.get("caps"), "junk": c.get("junk"),
           "inventory": c.get("inventory", []), "sourcebook_id": book, "xp": c["xp"],
           "description": c["description"], "family": c.get("family"), "family_text": c.get("family_text"),
           "defense_note": c.get("defense_note"), "dr_note": c.get("dr_note"), "options": c.get("options", [])}
    if c.get("items"): row["items"] = c["items"]
    if c.get("rank"): row["rank"] = c["rank"]
    return (f"INSERT INTO npc_creatures ({', '.join(row)})\nSELECT {', '.join(q(v) for v in row.values())}\n"
            f"WHERE NOT EXISTS (SELECT 1 FROM npc_creatures WHERE name = {q(c['name'])} AND sourcebook_id = {book});\n")

def character_insert(p, book):
    i = npc_id(book, p["name"])
    row = {"id": i, "name": p["name"], "lvl": p["lvl"], "type": p["type"], "keywords": p["keywords"],
           "rads_dr": p["rads"], "poison_dr": p["pois"], "phys_dr": p["phys"], "enrg_dr": p["enrg"],
           "attacks": p["attacks"], "abilities": p["abilities"], "caps": p.get("caps"),
           "inventory": p.get("items", []), "sourcebook_id": book, "xp": p["xp"],
           "description": p["description"], "family": p.get("family"), "family_text": p.get("family_text"),
           "health": p["health"], "initiative": p["initiative"], "defense": p["defense"],
           "defense_note": p.get("defense_note"), "dr_note": p.get("dr_note"),
           "carry_weight": p["carry"], "melee_bonus": p["melee_bonus"], "luck_points": p["luck"],
           "tag_skills": p["tags"], "salvage": p.get("salvage"), "loot_note": p.get("loot_note"),
           "options": p.get("options", [])}
    for k in ("special_note", "health_note"):
        if p.get(k): row[k] = p[k]
    for loc, dr in p.get("loc", {}).items():
        row[f"{loc}_phys_dr"] = dr[0]; row[f"{loc}_enrg_dr"] = dr[1]
        if len(dr) > 2: row[f"{loc}_rads_dr"] = dr[2]
    out = (f"INSERT INTO npc_characters ({', '.join(row)})\nSELECT {', '.join(q(v) for v in row.values())}\n"
           f"WHERE NOT EXISTS (SELECT 1 FROM npc_characters WHERE name = {q(p['name'])} AND sourcebook_id = {book});\n")
    out += (f"INSERT INTO npc_character_special (npc_character_id, {', '.join(SPECIAL)})\n"
            f"SELECT {q(i)}, {', '.join(str(v) for v in p['special'])}\n"
            f"WHERE NOT EXISTS (SELECT 1 FROM npc_character_special WHERE npc_character_id = {q(i)});\n")
    sk = [p["skills"].get(s, 0) for s in SKILLS]
    assert set(p["skills"]) <= set(SKILLS), p["skills"]
    out += (f"INSERT INTO npc_character_skills (npc_character_id, {', '.join(SKILLS)})\n"
            f"SELECT {q(i)}, {', '.join(map(str, sk))}\n"
            f"WHERE NOT EXISTS (SELECT 1 FROM npc_character_skills WHERE npc_character_id = {q(i)});\n")
    return out

def m0027():
    import core_creatures as cc, core_robots_mutants as rm
    out = ["""-- 0027_core_robots_mutants
-- NPC characters get the rest of a stat block: book, XP, description, family,
-- HP, initiative, defense, carry weight, melee bonus (CD), luck points (NULL
-- for none), overall Phys./Energy DR (the *_phys_dr / *_enrg_dr location
-- columns are set only when the book gives DR by location), tag skills
-- (JSON names), salvage and loot notes. Both NPC tables get `options`
-- (optional special rules, e.g. Protectron personalities).
-- Attacks now use the weapons table's damage type codes (Ph/En/Rad/Poi), a
-- bare Piercing is Piercing 1, Throwing is the Thrown quality, and fire rate
-- is `rate`; the core creatures from 0026 are rewritten to match. Stingwing
-- initiative is 11; the Mirelurk Queen's Acid Spray is Radiation damage.
ALTER TABLE npc_creatures ADD COLUMN options TEXT;
ALTER TABLE npc_characters ADD COLUMN sourcebook_id INTEGER REFERENCES sourcebooks (id);
ALTER TABLE npc_characters ADD COLUMN xp INTEGER;
ALTER TABLE npc_characters ADD COLUMN description TEXT;
ALTER TABLE npc_characters ADD COLUMN family TEXT;
ALTER TABLE npc_characters ADD COLUMN family_text TEXT;
ALTER TABLE npc_characters ADD COLUMN health INTEGER;
ALTER TABLE npc_characters ADD COLUMN initiative INTEGER;
ALTER TABLE npc_characters ADD COLUMN defense INTEGER;
ALTER TABLE npc_characters ADD COLUMN defense_note TEXT;
ALTER TABLE npc_characters ADD COLUMN phys_dr INTEGER;
ALTER TABLE npc_characters ADD COLUMN enrg_dr INTEGER;
ALTER TABLE npc_characters ADD COLUMN dr_note TEXT;
ALTER TABLE npc_characters ADD COLUMN carry_weight INTEGER;
ALTER TABLE npc_characters ADD COLUMN melee_bonus INTEGER;
ALTER TABLE npc_characters ADD COLUMN luck_points INTEGER;
ALTER TABLE npc_characters ADD COLUMN tag_skills TEXT;
ALTER TABLE npc_characters ADD COLUMN salvage TEXT;
ALTER TABLE npc_characters ADD COLUMN loot_note TEXT;
ALTER TABLE npc_characters ADD COLUMN options TEXT;
UPDATE npc_creatures SET options = '[]' WHERE options IS NULL;
"""]
    for c in cc.C:
        out.append(f"UPDATE npc_creatures SET attacks = {q(c['attacks'])}, initiative = {c['initiative']} "
                   f"WHERE name = {q(c['name'])} AND sourcebook_id = 1;\n")
    out += [creature_insert(c, 1) for c in rm.C]
    out += [character_insert(p, 1) for p in rm.P]
    return "\n".join(out)

def m0028():
    import core_factions as f
    out = ["""-- 0028_core_factions
-- Core synths, turrets, Brotherhood of Steel and raiders. New columns: Rad. DR
-- by location on NPC characters (set only when the book gives it by location),
-- `special_note` / `health_note` (Paladin: STR 11 and piece HP in power armor),
-- and `items` (JSON item strings) on creatures. Raider and Brotherhood DR
-- lists leave out locations with 0 (no helmet), so those are 0.
ALTER TABLE npc_characters ADD COLUMN head_rads_dr INTEGER;
ALTER TABLE npc_characters ADD COLUMN la_rads_dr INTEGER;
ALTER TABLE npc_characters ADD COLUMN ra_rads_dr INTEGER;
ALTER TABLE npc_characters ADD COLUMN torso_rads_dr INTEGER;
ALTER TABLE npc_characters ADD COLUMN ll_rads_dr INTEGER;
ALTER TABLE npc_characters ADD COLUMN rl_rads_dr INTEGER;
ALTER TABLE npc_characters ADD COLUMN special_note TEXT;
ALTER TABLE npc_characters ADD COLUMN health_note TEXT;
ALTER TABLE npc_creatures ADD COLUMN items TEXT;
UPDATE npc_creatures SET items = '[]' WHERE items IS NULL;
"""]
    out += [creature_insert(c, 1) for c in f.C]
    out += [character_insert(p, 1) for p in f.P]
    return "\n".join(out)

def m0029():
    import core_wastelanders as w
    out = ["""-- 0029_core_wastelanders
-- Core wastelanders, the Zetan, and the intro quest's NPCs. The intro quest's
-- Synth Strider is the core one plus Let Rip, added as an option on it; its two
-- Synth Replica pages are one stat block. Intro quest blocks have no
-- description (family "Intro Quest").
"""]
    out.append(f"UPDATE npc_creatures SET options = {q(w.STRIDER_OPTIONS)} WHERE name = 'Synth Strider' AND sourcebook_id = 1 AND options = '[]';\n")
    out += [creature_insert(c, 1) for c in w.C]
    out += [character_insert(p, 1) for p in w.P]
    return "\n".join(out)

def m0030():
    import settlers as st
    out = ["""-- 0030_settlers_npcs
-- Settler's Guide (sourcebook 3) NPCs: settlers, Minutemen, NCR and Railroad.
-- Sidebars (Using Mama Murphy's Sight, Local Leader Perks, Spy Inventories,
-- Deacon's Inventory) are options on their NPCs.
"""]
    out += [character_insert(p, 3) for p in st.P]
    return "\n".join(out)

def m0031():
    import settlers2 as st
    out = ["""-- 0031_settlers_npcs_2
-- Settler's Guide (sourcebook 3) NPCs, part 2: Institute, caravans and
-- traders, robots and turrets. Sidebars (Trade Perks, Trader Inventories,
-- Robobrain Configurations) are options on their NPCs.
"""]
    out += [creature_insert(c, 3) for c in st.C]
    out += [character_insert(p, 3) for p in st.P]
    return "\n".join(out)

def m0032():
    import wanderers as w
    out = ["""-- 0032_wanderers_creatures
-- Wanderer's Guide (sourcebook 4) creatures. Sidebars (Fire Ants, Gatorclaw
-- Conversion, Hermit Crab Hatchlings, Scorched Plague) are options. The
-- Gatorclaw's skills, attacks and most abilities come from the core Deathclaw.
"""]
    out += [creature_insert(c, 4) for c in w.C]
    return "\n".join(out)

def m0033():
    import wanderers2 as w
    out = ["""-- 0033_wanderers_npcs_2
-- Wanderer's Guide (sourcebook 4) cryptids, mutated humanoids and robots.
-- `npc_creatures.rank` overrides the "<type> Creature" label (the Vengeful
-- Mothman is printed as a Major Character with a creature stat block).
ALTER TABLE npc_creatures ADD COLUMN rank TEXT;
"""]
    out += [creature_insert(c, 4) for c in w.C]
    out += [character_insert(p, 4) for p in w.P]
    return "\n".join(out)

def m0034():
    import wanderers3 as w
    out = ["""-- 0034_wanderers_npcs_3
-- Wanderer's Guide (sourcebook 4) super mutants, Enclave and Gunners.
-- Physical/Energy damage is "Ph/En". Clint's level line wasn't sent, so his
-- level and XP are NULL until known.
"""]
    out += [creature_insert(c, 4) for c in w.C]
    out += [character_insert(p, 4) for p in w.P]
    return "\n".join(out)

def m0035():
    import wanderers4 as w
    out = ["""-- 0035_wanderers_npcs_4
-- Wanderer's Guide (sourcebook 4) Caesar's Legion and raiders, and Clint's
-- level line (level 14, Notable, 204 XP; 0034 stored it as unknown).
"""]
    out.append("UPDATE npc_characters SET lvl = 14, type = 2, xp = 204 WHERE name = 'Clint' AND sourcebook_id = 4 AND lvl IS NULL;\n")
    out += [character_insert(p, 4) for p in w.P]
    return "\n".join(out)

def m0036():
    import atom as a
    out = ["""-- 0036_atom_npcs
-- Winter of Atom (sourcebook 5) questbook NPCs, a Minion character rank, and
-- the Wanderer's Guide Thermic Lance (a second weapon of that name, book 4:
-- 6CD Energy, Piercing 1, Stun, Recoil (7), Parry, Two-Handed, 20 / 150 / 4).
-- Repeated pages are one entry (variants as options); the two Children of
-- Atom Fanatic loadouts are two entries. Brahmin, Yao Guai and Machine Gun
-- Turret Mk I reprints are not added. The questbook marks no tag skills.
INSERT INTO character_types (id, name) SELECT 4, 'Minion' WHERE NOT EXISTS (SELECT 1 FROM character_types WHERE id = 4);
INSERT INTO weapons (name, type, dam, dtype, rate, range, wgt, cost, rarity, ammo, sourcebook_id, eff)
SELECT name, type, '6', 'En', 0, range, 20, 150, 4, NULL, 4, '[]' FROM weapons
WHERE name = 'Thermic Lance' AND sourcebook_id = 6
  AND NOT EXISTS (SELECT 1 FROM weapons WHERE name = 'Thermic Lance' AND sourcebook_id = 4);
INSERT INTO weapon_effects (weapon_id, effect_id, effect_val)
SELECT w.id, e.effect_id, e.effect_val FROM weapons w, (SELECT 4 AS effect_id, 1 AS effect_val UNION ALL SELECT 7, NULL) e
WHERE w.name = 'Thermic Lance' AND w.sourcebook_id = 4
  AND NOT EXISTS (SELECT 1 FROM weapon_effects x WHERE x.weapon_id = w.id);
INSERT INTO weapon_quals (weapon_id, qual_id, qual_val)
SELECT w.id, q.qual_id, q.qual_val FROM weapons w, (SELECT 15 AS qual_id, NULL AS qual_val UNION ALL SELECT 10, NULL UNION ALL SELECT 22, 7) q
WHERE w.name = 'Thermic Lance' AND w.sourcebook_id = 4
  AND NOT EXISTS (SELECT 1 FROM weapon_quals x WHERE x.weapon_id = w.id);
"""]
    out += [creature_insert(c, 5) for c in a.C]
    out += [character_insert(p, 5) for p in a.P]
    return "\n".join(out)

def m0037():
    import atom2 as a
    out = ["""-- 0037_atom_npcs_2
-- Winter of Atom (sourcebook 5) questbook NPCs, part 2, and its Yao Guai
-- (HP 46, an entry of its own). Repeated pages are one entry; the Children of
-- Atom Fanatic (Shotgun) and Minuteman Rifleman pages repeat 0036 entries.
"""]
    out += [creature_insert(c, 5) for c in a.C]
    out += [character_insert(p, 5) for p in a.P]
    return "\n".join(out)

def m0038():
    import atom3 as a
    out = ["""-- 0038_atom_npcs_3
-- Winter of Atom (sourcebook 5) questbook NPCs, part 3: Deathskull
-- Radscorpion, Children of Atom Berserker, The Last Son of Atom.
"""]
    out += [creature_insert(c, 5) for c in a.C]
    out += [character_insert(p, 5) for p in a.P]
    return "\n".join(out)

def m0039():
    import newvegas as nv
    out = ["""-- 0039_new_vegas_npcs
-- New Vegas (sourcebook 6) NPCs: animals and abominations, Legion,
-- companions, NCR; and the Spore Infection disease. Caesar, Legate Lanius
-- and Craig Boone reprint earlier books and aren't added again.
INSERT INTO diseases (name, eff, duration, sourcebook_id)
SELECT 'Spore Infection', 'At the beginning of each day, you suffer 1 Fatigue. After any scene involving heavy exertion (such as combat), make an END + Survival skill test at difficulty 2. If you fail, suffer 1 Fatigue. If you die while suffering from this disease, you become a spore carrier.', '4', 6
WHERE NOT EXISTS (SELECT 1 FROM diseases WHERE name = 'Spore Infection');
"""]
    out += [creature_insert(c, 6) for c in nv.C]
    out += [character_insert(p, 6) for p in nv.P]
    return "\n".join(out)

def m0040():
    import newvegas2 as nv
    boone = ["Merc Grunt Outfit (Tough Clothing)", "1st Recon Beret and Sunglasses (Casual Hat)", "Boone's Scoped Hunting Rifle (Long Scope)", "6+3CD .308 rounds", "Boone's Machete", "Wealth 2"]
    out = ["""-- 0040_new_vegas_npcs_2
-- New Vegas (sourcebook 6) NPCs part 2: Robert House, the three families,
-- Securitrons, tribes and super mutants. Craig Boone (Settler's Guide) gets
-- the New Vegas reprint's .308 rounds.
""", f"UPDATE npc_characters SET inventory = {q(boone)} WHERE name = 'Craig Boone' AND sourcebook_id = 3 AND inventory NOT LIKE '%.308%';\n"]
    out += [creature_insert(c, 6) for c in nv.C]
    out += [character_insert(p, 6) for p in nv.P]
    return "\n".join(out)

def m0041():
    import royalflush as rf
    out = ["""-- 0041_royal_flush_npcs
-- Royal Flush (sourcebook 7) questbook NPCs. Pristine Weapons and Jet Fuel
-- sidebars are options on the NPCs that use them.
"""]
    out += [character_insert(p, 7) for p in rf.P]
    return "\n".join(out)

def m0042():
    import royalflush2 as rf
    out = ["""-- 0042_royal_flush_npcs_2
-- Royal Flush (sourcebook 7) questbook NPCs part 2. Its Assaultron and
-- Laser Turret 3-Shot reprint the core blocks and aren't added. The Splayer,
-- Bozar, Bumper Sword and Fiend Totem are already items.
"""]
    out += [creature_insert(c, 7) for c in rf.C]
    out += [character_insert(p, 7) for p in rf.P]
    return "\n".join(out)

def m0043():
    import starter as st
    out = ["""-- 0043_starter_set_npcs
-- The Starter Set as sourcebook 8, and its NPCs. Raider, Dog, Feral Ghoul,
-- Mirelurk Hatchling and Super Mutant reprint the core blocks and aren't added.
INSERT INTO sourcebooks (id, name) SELECT 8, 'Starter Set' WHERE NOT EXISTS (SELECT 1 FROM sourcebooks WHERE id = 8);
"""]
    out += [creature_insert(c, 8) for c in st.C]
    out += [character_insert(p, 8) for p in st.P]
    return "\n".join(out)

if __name__ == "__main__":
    which = sys.argv[1]
    sql = {"0043": m0043, "0042": m0042, "0041": m0041, "0040": m0040, "0039": m0039, "0038": m0038, "0037": m0037, "0036": m0036, "0035": m0035, "0034": m0034, "0027": m0027, "0028": m0028, "0029": m0029, "0030": m0030, "0031": m0031, "0032": m0032, "0033": m0033}[which]()
    names = {"0027": "0027_core_robots_mutants.sql", "0028": "0028_core_factions.sql", "0029": "0029_core_wastelanders.sql",
             "0030": "0030_settlers_npcs.sql", "0031": "0031_settlers_npcs_2.sql",
             "0032": "0032_wanderers_creatures.sql", "0033": "0033_wanderers_npcs_2.sql",
             "0034": "0034_wanderers_npcs_3.sql",
             "0035": "0035_wanderers_npcs_4.sql",
             "0036": "0036_atom_npcs.sql",
             "0037": "0037_atom_npcs_2.sql",
             "0038": "0038_atom_npcs_3.sql",
             "0039": "0039_new_vegas_npcs.sql",
             "0040": "0040_new_vegas_npcs_2.sql",
             "0041": "0041_royal_flush_npcs.sql",
             "0042": "0042_royal_flush_npcs_2.sql",
             "0043": "0043_starter_set_npcs.sql"}
    open(f"../../crates/db/migrations/{names[which]}", "w").write(sql)
    print("wrote", names[which])
