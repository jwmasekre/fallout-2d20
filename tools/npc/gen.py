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
    for loc, (ph, en) in p.get("loc", {}).items():
        row[f"{loc}_phys_dr"] = ph; row[f"{loc}_enrg_dr"] = en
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

if __name__ == "__main__":
    which = sys.argv[1]
    sql = {"0027": m0027}[which]()
    names = {"0027": "0027_core_robots_mutants.sql"}
    open(f"../../crates/db/migrations/{names[which]}", "w").write(sql)
    print("wrote", names[which])
