"""Writes the recipes migration (3.5.0) from the books' tables.

    python3 tools/recipes/gen.py path/to/migrated.db > crates/db/migrations/0053_recipes.sql

Every item, mod, perk and ingredient is looked up in the database; a name
that isn't there stops the script. A mod line starts with the mod's id and
how its name begins, so a wrong id stops it too.
"""
import re, sqlite3, sys

db = sqlite3.connect(sys.argv[1])
one = lambda q, *a: (db.execute(q, a).fetchone() or [None])[0]
PERKS = {k: one("SELECT id FROM perks WHERE name = ?", n) for k, n in {
    "A": "Armorer", "S": "Science", "G": "Gun Nut", "B": "Blacksmith", "X": "Robotics Expert",
    "D": "Demolition Expert", "C": "Chemist", "BC": "Brawling Chemist", "NP": "Nuclear Proliferator", "SS": "Survival Shortcut"}.items()}
assert all(PERKS.values()), PERKS
SKILLS = {k: one("SELECT id FROM skills WHERE name = ?", n) for k, n in {"R": "Repair", "S": "Science", "E": "Explosives", "V": "Survival"}.items()}
RARITY = {"C": 0, "U": 1, "R": 2}
# the app's five missing armor upgrades (core p. 136), added by this migration
NEW_MODS = [
    (186, "Lighter Build", 0, "[]", -1, 1, []),
    (187, "Pocketed", 0, '["+10 CW"]', 1, 1, [("A", 1)]),
    (188, "Deep Pocketed", 0, '["+20 CW"]', 2, 5, [("A", 1)]),
    (189, "Lead Lined", 3, "[]", 2, 5, [("A", 4), ("S", 1)]),
    (190, "Ultra-Light Build", 0, "[]", -3, 7, [("A", 3)]),
]
NAMES = {}
for t in ["consumables", "ammo", "gear", "robot_modules", "weapons", "apparel"]:
    for i, n, b in db.execute(f"SELECT id, name, sourcebook_id FROM {t} ORDER BY id"):
        if b != 2:
            NAMES.setdefault((t, " ".join(n.split()).lower()), i)
MODS = {t: dict(db.execute(f"SELECT id, name FROM {t}")) for t in ("weapon_mods", "apparel_mods")}
for m in NEW_MODS:
    assert m[0] not in MODS["apparel_mods"], m
    MODS["apparel_mods"][m[0]] = m[1]

recipes, perks, needs = [], [], []

def item(kind, name):
    i = NAMES.get((kind, name.replace("'", "’").lower())) or NAMES.get((kind, name.lower()))
    if i is None:
        sys.exit(f"no {kind} called {name}")
    return i

def add(name, station, group, kind, target, complexity, perk, skill, rarity, book, page, note="", fits=None, ingredients="", taught=0):
    rid = len(recipes) + 1
    recipes.append((rid, name, station, group, kind, target, complexity, SKILLS[skill], RARITY[rarity], taught, fits, book, page, note))
    for code in perk.split():
        m = re.fullmatch(r"([A-Z]+)(\d)", code)
        perks.append((rid, PERKS[m[1]], int(m[2])))
    for part in filter(None, (p.strip() for p in ingredients.split(","))):
        m = re.fullmatch(r"(\d+) (.*)", part)
        n, what = int(m[1]), m[2]
        if what in ("common", "uncommon", "rare"):
            needs.append((rid, what, None, "", n))
        elif what.startswith("*"):  # nothing the app has an item for
            needs.append((rid, "named", None, what[1:], n))
        elif what.startswith("ammo:"):
            needs.append((rid, "ammo", item("ammo", what[5:]), "", n))
        else:
            needs.append((rid, "consumables", item("consumables", what), "", n))

def mods(station, group, kind, book, page, text, skill="R", note=""):
    """'id name; complexity; perks; [skill]; [rarity]': common without a perk, uncommon with one"""
    for line in text.strip().splitlines():
        p = [x.strip() for x in line.split(";")] + ["", "", ""]
        i, name = p[0].split(" ", 1)
        full = MODS[kind][int(i)]
        assert full.lower().startswith(name.lower()), (line, full)
        perk = "" if p[2] == "-" else p[2]
        add(full, station, group, kind, int(i), int(p[1]), perk, p[3] or skill, p[4] or ("U" if perk else "C"), book, page, note)

def items(station, group, kind, book, page, text, skill):
    """'name; complexity; perks; rarity; ingredients'"""
    for line in text.strip().splitlines():
        name, c, perk, rarity, ing = [x.strip() for x in line.split(";")]
        add(name, station, group, kind, item(kind, name), int(c), "" if perk == "-" else perk, skill, rarity, book, page, ingredients=ing)

# ------------------------------------------------------------ armor workbench
W = "armor"
for page, ids, name in [(211, range(170, 175), "Ballistic weave")]:
    for k, i in enumerate(ids):
        add(MODS["apparel_mods"][i], W, name, "apparel_mods", i, 3, f"A{k}" if k else "", "R", "R", 1, page)
def am(*a, **k): mods(W, a[0], "apparel_mods", *a[1:], **k)
am("Vault suit lining", 1, 211, "175 Insulated; 2; -\n176 Treated; 3; A2\n177 Resistant; 4; A3\n178 Protective; 5; A4 S2\n179 Shielded; 6; A4 S4")
am("Raider armor", 1, 212, "1 Welded; 2; -\n2 Tempered; 3; -\n3 Hardened; 4; A1\n4 Buttressed; 5; A1")
am("Leather armor", 1, 212, "5 Boiled; 2; -\n6 Girded; 3; -\n7 Treated; 4; A1\n8 Shadowed; 5; A1\n9 Studded; 6; A1")
am("Metal and robot armor", 1, 212, "10 Painted; 2; -\n11 Enameled; 3; A1;; C\n12 Shadowed; 4; A1\n13 Alloyed; 5; A1\n14 Polished; 6; A2")
am("Combat armor", 1, 212, "15 Reinforced; 3; -\n16 Shadowed; 4; A1\n17 Fiberglass; 5; A1\n18 Polymer; 6; A1")
am("Synth armor", 1, 212, "19 Laminated; 4; -\n20 Resin; 5; A1\n21 Microcarbon; 6; A1\n22 Nanofilament; 7; A1")
am("Armor upgrades", 1, 212, """186 Lighter Build; 2; -
187 Pocketed; 2; -;; U
188 Deep Pocketed; 4; A2
189 Lead Lined; 5; A2 S1
190 Ultra-Light; 5; A3
26 Padded; 3; -
27 Asbestos; 4; A1
28 Dense; 6; A3
29 BioCommMesh; 7; A4 S2
30 Pneumatic; 6; A4
31 Brawling; 3; A1
32 Braced; 3; A1
33 Stabilized; 4; A2
34 Aerodynamic; 5; A3
35 Weighted; 6; A4
36 Cushioned; 3; A1
37 Muffled; 4; A2""")
am("Underarmor suit", 4, 87, "152 Treated; 2; -\n153 Resistant; 3; A1\n154 Protective; 3; A1\n155 Shielded; 4; A2")
am("Legion armor", 4, 90, "156 Reinforced; 3; -\n157 Shadowed; 5; A1\n158 Treated; 4; A1\n159 Studded; 6; A1")
am("Marine armor", 4, 91, "160 Welded; 2; -\n161 Tempered; 3; A1\n162 Hardened; 4; A1\n163 Buttressed; 5; A2")
am("Scout armor", 4, 92, "164 Reinforced; 3; -\n165 Shadowed; 4; A1\n166 Fiberglass; 5; A1\n167 Polymer; 6; A2")
am("Wood armor", 4, 93, "168 Shrouded; 3; A1; V; R")

# -------------------------------------------------------------- power armor
W = "power"
def steps(group, first, names, levels):
    for k, (name, (c, perk)) in enumerate(zip(names, levels)):
        for j, piece in enumerate(["Helm", "Chest", "Arm", "Leg"]):
            i = first + 4 * k + j
            assert MODS["apparel_mods"][i] == f"{name} {piece}", (i, name, piece)
            add(f"{name} {piece}", W, group, "apparel_mods", i, c, perk, "R", "U" if perk else "C", 1, 219)
OLD = [(3, "A1"), (4, "A2"), (5, "A2 S1"), (6, "A3 S1"), (7, "A3 S2")]
NEW = [(3, ""), (4, "A1 S1"), (5, "A2 S2"), (6, "A3 S1"), (7, "A3 S2")]
steps("Raider power armor", 39, ["Raider II"], OLD)
steps("T-45 upgrades", 43, ["T-45" + x for x in "bcdef"], OLD)
steps("T-51 upgrades", 63, ["T-51" + x for x in "bcdef"], OLD)
steps("T-60 upgrades", 83, ["T-60" + x for x in "bcdef"], NEW)
steps("X-01 upgrades", 103, ["X-01 Mk " + x for x in ["II", "III", "IV", "V", "VI"]], NEW)
am("Power armor systems", 1, 220, """124 Rad Scrubber; 4; S2
125 Sensor Array; 5; S3
126 Targeting HUD; 5; S3
127 Internal Database; 4; S2
38 Welded Rebar; 2; A1; R
128 Core Assembly; 5; S3
129 Blood Cleanser; 4; S1
130 Emergency Protocols; 6; S4
131 Motion-Assist; 5; S3
132 Kinetic Dynamo; 6; S4
133 Medic Pump; 6; S4
134 Reactive Plates; 5; A4; R
135 Tesla Coils; 5; S3
136 Stealth Boy; 6; S4
137 Jetpack; 7; A4 S4; R
138 Rusty Knuckles; 2; B1; R
139 Hydraulic Bracers; 4; B3; R
140 Optimized Bracers; 2; B1; R
141 Tesla Bracers; 6; B3 S1; R
142 Calibrated Shocks; 4; S2
143 Explosive Vent; 5; S3
144 Overdrive Servos; 5; S3""", skill="S")
am("Power armor plating", 1, 220, """145 Titanium Torso; 4; A3; R
146 Titanium; 4; A3; R
147 Lead; 3; A1; R
148 Photovoltaic; 5; S3
149 Winterized; 3; A1; R
150 Prism; 4; S2
151 Explosive; 3; S1
123 EMP; 3; A1; R""", skill="S")

# --------------------------------------------------------- weapons workbench
W = "weapons"
def wm(*a, **k): mods(W, a[0], "weapon_mods", *a[1:], **k)
wm("Small gun receivers", 1, 222, "1 Hardened; 2; -\n2 Powerful; 3; G1\n3 Advanced; 5; G2\n4 Calibrated; 2; -\n5 Automatic; 3; G1\n6 Hair Trigger; 4; G2\n7 .38; 6; G4\n8 .308; 6; G4\n9 .45; 4; G2\n10 .50; 6; G4\n11 Automatic Piston; 4; G2")
wm("Small gun receivers", 4, 82, "159 Armor Piercing; 3; G1\n160 Armor Piercing Automatic; 4; G3\n161 Hardened Automatic; 4; G3\n162 Rapid Automatic; 4; G4\n163 Calibrated Powerful; 4; G4\n164 Powerful Automatic; 4; G4\n165 Hardened Piercing; 5; G4\n166 9mm; 3; G2\n13 .357; 3; G3")
wm("Small gun barrels", 1, 222, "15 Snubnose; 2; -\n16 Bull; 5; G3\n17 Long (Small; 3; G1\n21 Ported; 6; G4\n22 Vented; 6; G4\n23 Sawed-Off; 2; -\n25 Finned; 4; G2")
wm("Grips", 1, 222, "41 Comfort (Small; 2; -\n42 Sharpshooter; 3; G1")
wm("Magazines", 1, 222, "38 Large; 4; G1\n39 Quick-Eject; 5; G1\n40 Large Quick-Eject; 5; G2")
wm("Stocks", 1, 223, "43 Full (Small; 2; -\n45 Marksman; 4; G2\n46 Recoil; 5; G3")
wm("Stocks", 1, 224, "48 Standard; 2; -\n44 Full (Energy; 2; -")
wm("Sights", 1, 223, "49 Reflex; 2; -\n51 Short Scope; 2; -\n52 Long Scope; 4; S2\n53 Short Night; 4; S2\n54 Long Night; 5; S3\n55 Recon; 5; S3")
wm("Small gun muzzles", 1, 223, "61 Bayonet; 2; -\n62 Compensator; 3; G1\n63 Muzzle; 3; G1\n64 Suppressor; 4; G2")
wm("Energy weapon capacitors", 1, 223, "76 Beta; 2; -\n78 Boosted Capacitor; 2; -\n80 Photon Exciter; 3; S1\n82 Photon Agitator; 4; S2\n84 Three; 2; -\n85 Four; 3; S1\n86 Five; 4; S2\n87 Six; 5; S3", skill="S")
wm("Energy weapon capacitors", 4, 84, "167 Gamma; 3; S1\n169 Maximized; 3; S2\n171 Boosted Photon; 4; S2\n173 Boosted Gamma; 5; S2\n175 Overcharged; 4; S3", skill="S")
wm("Energy weapon barrels", 1, 223, "26 Bracketed Short; 3; -\n18 Long (Energy; 3; -\n27 Splitter; 3; -\n28 Automatic; 4; S1\n29 Bracketed Long; 4; S1\n30 Improved; 4; S1\n31 Sniper; 4; S1\n32 Flamer; 5; S2", skill="S")
wm("Energy weapon barrels", 4, 84, "177 Improved Long; 4; S2\n178 Improved Automatic; 5; S3\n179 Improved Sniper; 5; S3\n180 Improved Splitter; 4; S3", skill="S")
wm("Energy weapon muzzles", 1, 224, "65 Beam Splitter; 4; S1\n66 Beam Focuser; 4; S1\n67 Gyro; 4; S1", skill="S")
wm("Energy weapon muzzles", 4, 84, "181 Amplified; 5; S2\n182 Fine; 5; S2\n183 Quantum; 5; S3", skill="S")
wm("Assaultron head laser", 4, 66, "145 Capacitor Mk III; 2; X1\n146 Capacitor Mk IV; 3; X1 S1\n147 Capacitor Mk V; 4; X1 S2\n148 Capacitor Mk VI; 5; X1 S3", skill="S")
wm("Laser RCW recycler", 6, 86, "237 Laser RCW; 3; S2", skill="S")
wm("Flamer", 1, 224, "89 Napalm; 3; -\n19 Long (Flamer; 3; -\n90 Large; 3; -\n91 Huge; 4; -\n92 Compression; 3; -\n93 Vaporization; 4; -")
wm("Gamma gun", 1, 224, "88 Deep Dish; 6; S4\n68 Electric Signal; 5; S3\n69 Signal Repeater; 6; S4", skill="S")
wm("Gatling laser", 1, 224, "81 Photon Exciter; 6; S3\n77 Beta; 4; -\n79 Boosted; 4; -\n83 Photon Agitator; 6; S3\n33 Charging; 7; S4\n50 Reflex; 7; S4\n94 Beam Focuser; 4; -", skill="S")
wm("Gatling laser", 4, 85, "168 Gamma; 3; S3\n170 Maximized; 3; S4\n172 Boosted Photon; 4; S4\n174 Boosted Gamma; 5; S4\n176 Overcharged; 4; S4", skill="S")
wm("Junk jet", 1, 225, "20 Long; 3; G1\n47 Recoil; 2; -\n56 Gunner; 2; -\n70 Electrification; 6; G2 S1\n71 Ignition; 7; G3 S1")
wm("Minigun", 1, 225, "34 Accelerated; 5; G3\n35 Tri-Barrel; 6; G4\n57 Gunner; 2; -\n72 Shredder; 4; G2")
wm("Missile launcher", 1, 225, "36 Triple; 4; G2\n37 Quad; 5; G3\n58 Scope; 4; G2\n59 Night; 6; G4 S1\n60 Targeting; 6; G2 S2\n73 Stabilizer; 4; G2")
wm(".50 cal and grenade launcher", 4, 68, "184 Heavy; 4; G4\n185 Long (Auto; 4; G4\n186 25mm; 5; G4")
wm("Gatling gun", 4, 69, "187 Speedy; 3; G3\n188 Long; 4; G4\n189 Comfort; 3; G4\n190 Extra-Large; 3; G4\n191 Front Sight; 2; G4\n192 Large Bayonet; 2; G4")
# the book prints the Gatling gun's names here; perks and order match these mods
wm("Gauss minigun", 4, 71, "197 Tri-Barrel; 3; S1\n198 Penta; 5; S1\n199 Tesla Coil Cap; 4; S1\n200 Tesla Coil Dyn; 5; S2", skill="S", note="the book's table has the wrong names; matched by order and perks")
wm("Plasma caster", 4, 72, "201 Calibrated; 3; S4\n202 Pulse; 4; S3\n203 High Speed; 5; S3\n204 Long; 3; S4", skill="S")
wm("K9000 cyberdog gun", 6, 87, "238 Mentat; 2; S1\n239 Resla; 4; G2 S2")
BOW, CROSSBOW = item("weapons", "Bow"), item("weapons", "Crossbow")
for i, c, perk in [(206, 2, "G1"), (207, 3, "G2")]:
    n = MODS["weapon_mods"][i]
    add(f"{n} Sights (Bow)", W, "Bow and crossbow", "weapon_mods", i, c, perk, "V", "U", 4, 74, fits=BOW)
    add(f"{n} Sights (Crossbow)", W, "Bow and crossbow", "weapon_mods", i, c, perk, "R", "U", 4, 75, fits=CROSSBOW)
add("Bow", W, "Bow and crossbow", "weapons", BOW, 3, "", "V", "C", 4, 74)
add("Crossbow", W, "Bow and crossbow", "weapons", CROSSBOW, 3, "G1", "R", "U", 4, 75)
wm("Bow and crossbow", 4, 74, "205 Compound; 3; G1", skill="V")
wm("Bow and crossbow", 4, 75, "208 Heavy; 2; G1\n209 Repeating; 3; G3\n210 Multiple; 3; G2")
wm("Blades", 1, 225, "95 Serrated (Sword; 3; B2\n99 Electrified; 4; B2 S1\n100 Electrified Serrated; 5; B3 S1\n101 Stun Pack; 5; B3 S1\n96 Serrated (Knife; 3; B1\n102 Stealth; 4; B2\n97 Serrated (Machete; 3; B1\n103 Curved; 2; -\n104 Extended; 5; B3\n105 Extra Flame; 5; B3\n98 Serrated (Switch; 3; B1")
wm("Blunt weapons", 1, 226, "107 Barbed; 1; -\n110 Spiked (Bat; 2; -\n115 Sharp (Bat; 2; -\n118 Chain; 3; B1\n119 Bladed (Bat; 4; B2\n111 Spiked (Board; 1; -\n123 Puncturing (Board; 2; B1\n120 Bladed (Board; 2; B1\n112 Spiked (Lead; 1; -\n128 Heavy (Lead; 3; B2\n131 Hooked; 1; -\n129 Heavy (Pipe; 2; B1\n124 Puncturing (Pipe; 2; B1\n132 Extra Heavy; 3; B2\n108 Barbed (Pool; 1; -\n116 Sharp (Pool; 1; -\n113 Spiked (Rolling; 1; -\n133 Electrified; 4; B2 S1\n134 Stun Pack; 4; B2 S1\n125 Puncturing (Sledge; 3; B2\n130 Heavy (Sledge; 3; B2\n136 Heating; 3; B2\n135 Stun Pack; 5; B3 S1\n121 Bladed (Tire; 3; B2\n109 Barbed (Cane; 1; -")
wm("Unarmed weapons", 1, 227, "114 Spiked; 1; -\n126 Puncturing; 2; B1\n138 Lead Lining; 2; B1\n106 Extra Claw; 1; -\n117 Sharp (Knuckles; 1; -\n122 Bladed (Knuckles; 2; B1\n127 Puncturing (Power; 3; B2\n137 Heating Coil (Power; 4; B3")
wm("Assaultron blade and auto axe", 4, 76, "211 Electrified; 4; B2 S1\n212 Burning; 3; B2 S1\n213 Poisoned; 3; B2 S1\n214 Turbo; 4; B2 S1")
wm("Chainsaw", 4, 78, "215 Dual; 3; B2\n216 Bow Bar; 3; B3\n217 Long Bow; 4; B3\n218 Flamer; 4; B2 G1")
wm("New Vegas melee weapons", 6, 88, "240 Serrated; 3; B2\n241 Balanced; 1; B1")
wm("New Vegas melee weapons", 6, 89, "242 Overcharge; 3; B1 S1\n243 Unstable; 4; B1 S2")

# --------------------------------------------------------- chemistry station
W = "chemistry"
items(W, "Chems", "consumables", 1, 213, """
Antibiotics; 4; C1; U; 2 rare, 3 *Glowing fungus, 2 Purified Water, 3 Stimpak
Berry Mentats; 3; -; C; 1 rare, 1 Mentats, 2 Tarberry
Buffjet; 2; -; C; 1 Buffout, 1 Jet
Bufftats; 2; -; C; 1 Buffout, 1 Mentats
RadAway (Diluted); 2; -; C; 1 RadAway, 1 Purified Water
Rad-X (Diluted); 2; -; C; 1 Rad-X, 1 Purified Water
Stimpak (Diluted); 2; -; C; 1 Stimpak, 1 Purified Water
Fury; 2; C1; U; 1 ammo:Berserk, 1 Buffout
Glowing Blood Pack; 3; -; C; 1 rare, 1 Blood Pack, 1 Irradiated Blood
Grape Mentats; 3; -; C; 2 *Hubflower, 1 Mentats, 1 Whiskey
Jet; 2; -; C; 2 uncommon, 1 common""", "S")
items(W, "Chems", "consumables", 1, 214, """
Jet Fuel; 2; C1; U; 5 ammo:Flamer Fuel, 1 Jet
Mentats; 3; -; C; 3 uncommon, 2 rare, 2 Brain Fungus
Orange Mentats; 3; -; C; 1 uncommon, 3 Carrot, 1 Mentats
Overdrive; 3; C1; U; 2 rare, 1 Nuka-Cola, 1 Psycho
Psycho; 4; -; C; 2 rare, 2 *Hubflower, 1 Stimpak
Psycho Jet; 2; -; C; 1 Jet, 1 Psycho
Psychobuff; 2; -; C; 1 Buffout, 1 Psycho
RadAway; 4; -; C; 2 rare, 3 *Glowing fungus, 1 common, 1 Purified Water
Refreshing Beverage; 5; -; C; 3 rare, 1 Blood Pack, 2 Purified Water, 2 RadAway, 1 Stimpak
Robot Repair Kit; 4; -; C; 2 rare, 4 ammo:Fusion Cell, 2 uncommon, 1 common
Skeeto Spit; 4; -; C; 1 *Blood sac, 1 *Bloodleaf, 1 uncommon, 1 common
Stimpak; 3; -; C; 2 *Antiseptic, 1 Blood Pack, 1 common
Ultra Jet; 4; C1; U; 1 *Bloodleaf, 1 uncommon, 1 Jet, 2 common""", "S")
for name, page, ing, perk in [("Super Chem Mk I", 110, "1 Stimpak, 1 Buffout, 2 *Hubflower", "BC1"),
                              ("Survival Syringe", 113, "1 Stimpak, 1 Nuka-Cola, 1 Antibiotics", "SS1")]:
    add(name, W, "Chems", "consumables", item("consumables", name), 3, perk, "S", "R", 4, page, "the perk teaches it; it spoils within hours", ingredients=ing, taught=1)
add("Marklee Magic", W, "Chems", "consumables", item("consumables", "Marklee Magic"), 4, "C1", "S", "R", 7, 156, ingredients="1 Marklee Magic Mash, 1 Rotten Tato Skin")
items(W, "Explosives", "weapons", 1, 214, "Baseball Grenade; 5; D1; U; 3 common, 2 uncommon", "E")
items(W, "Explosives", "weapons", 1, 215, """
Frag Grenade; 5; D1; U; 2 common, 3 uncommon
Molotov Cocktail; 4; -; C; 3 common, 2 uncommon
Plasma Grenade; 5; D1 S3; U; 3 uncommon, 2 rare
Pulse Grenade; 5; D1 S2; U; 3 uncommon, 2 rare
Bottlecap Mine; 5; D1; U; 4 common, 1 uncommon
Frag Mine; 5; D1; U; 2 common, 3 uncommon
Plasma Mine; 5; D1 S3; U; 3 uncommon, 2 rare
Pulse Mine; 5; D1 S2; U; 3 uncommon, 2 rare""", "E")
add("Lightweight Mini-Nuke", W, "Explosives", "weapons", item("weapons", "Lightweight Mini-Nuke"), 2, "NP1", "E", "R", 4, 112, "the perk teaches it; it decays within hours; the rare materials must be radioactive", ingredients="1 ammo:Frag Grenade, 2 rare", taught=1)
items(W, "Syringer ammunition", "ammo", 1, 215, """
Berserk; 4; -; C; 1 uncommon, 1 Bourbon, 1 Dirty Water, 1 common
Bleed-Out; 3; -; C; 2 uncommon, 1 common
Bloatfly Larva; 3; -; C; 1 *Bloatfly gland, 1 uncommon, 1 Psycho
Endangerol; 4; -; C; 3 uncommon, 1 Med-X, 1 Dirty Water
Lock Joint; 5; -; C; 2 uncommon, 1 common, 1 *Stingwing barb, 2 Tarberry
Mind Cloud; 4; -; C; 2 uncommon, 3 rare, 2 *Asbestos, 1 Purified Water
Pax; 3; -; C; 2 Mutfruit, 1 Nuka-Cola, 1 common
Radscorpion Venom; 3; -; C; 1 uncommon, 1 *Radscorpion stinger, 1 common
Yellow Belly; 4; -; C; 5 uncommon""", "S")
items(W, "Syringer ammunition", "ammo", 4, 120, "Cazadores Sting; 3; -; C; 1 uncommon, 1 common, 1 *Cazador stinger", "S")

# ----------------------------------------------------------- cooking station
W = "cooking"
items(W, "Beverages", "consumables", 1, 216, """
Dirty Wastelander; 3; -; R; 1 Mutfruit, 1 Nuka-Cola, 2 Whiskey
Purified Water; 1; -; C; 3 Dirty Water
Melon Juice; 2; -; C; 1 Purified Water, 1 Melon
Mutfruit Juice; 2; -; C; 1 Purified Water, 1 Mutfruit
Tarberry Juice; 2; -; C; 1 Purified Water, 1 Tarberry
Tato Juice; 2; -; C; 1 Purified Water, 1 Tato""", "V")
items(W, "Beverages", "consumables", 7, 156, "Marklee Magic Mash; 2; -; U; 1 Purified Water, 2 Razorgrain", "V")
items(W, "Food", "consumables", 1, 216, """
Baked Bloatfly; 1; -; C; 2 Bloatfly Meat
Bloodbug Steak; 1; -; C; 1 Bloodbug Meat
Cooked Softshell Meat; 1; -; C; 2 Softshell Mirelurk Meat
Crispy Squirrel Bits; 1; -; C; 1 Squirrel Bits
Deathclaw Omelette; 2; -; C; 1 Blood Pack, 1 Deathclaw Egg
Deathclaw Steak; 1; -; C; 1 Deathclaw Meat
Grilled Radroach; 1; -; C; 3 Radroach Meat
Grilled Radstag; 1; -; C; 1 Radstag Meat""", "V")
items(W, "Food", "consumables", 1, 217, """
Iguana on a Stick; 2; -; C; 1 Iguana Bits, 1 common
Iguana Soup; 3; -; C; 1 Carrot, 1 Dirty Water, 3 Iguana Bits
Mirelurk Cake; 4; -; R; 1 Mirelurk Egg, 1 Mirelurk Meat, 1 uncommon, 1 Razorgrain
Mirelurk Egg Omelette; 2; -; C; 1 Dirty Water, 1 Mirelurk Egg
Mirelurk Queen Steak; 1; -; C; 1 Queen Mirelurk Meat
Mole Rat Chunks; 1; -; C; 2 Mole Rat Meat
Mutant Hound Chops; 1; -; C; 1 Mutant Hound Meat
Mutt Chops; 1; -; C; 1 Mongrel Dog Meat
Noodle Cup; 2; -; R; 1 Dirty Water, 1 Razorgrain
Radscorpion Egg Omelette; 2; -; C; 1 Purified Water, 1 Radscorpion Egg
Radscorpion Steak; 1; -; C; 1 Radscorpion Meat
Radstag Stew; 4; -; R; 1 Gourd, 1 Radstag Meat, 1 Silt Bean, 1 Vodka
Ribeye Steak; 1; -; C; 1 Brahmin Meat
Roasted Mirelurk Meat; 1; -; C; 2 Mirelurk Meat
Squirrel on a Stick; 2; -; C; 1 Squirrel Bits, 1 common
Stingwing Filet; 1; -; C; 1 Stingwing Meat
Vegetable Soup; 3; -; C; 1 Carrot, 1 Dirty Water, 1 Tato
Yao Guai Ribs; 1; -; C; 1 Yao Guai Meat
Yao Guai Roast; 3; -; R; 1 Carrot, 1 Tato, 1 Yao Guai Meat""", "V")
items(W, "Food", "consumables", 4, 119, """
Cazador Omelet; 2; -; C; 2 Cazador Egg, 1 Purified Water
Crispy Cave Cricket; 1; -; C; 3 Cave Cricket Meat
Gecko Kebab; 1; -; C; 1 Gecko Meat, 1 common
Grilled Giant Mantis; 1; -; C; 2 Giant Mantis Foreleg, 1 Honey
Gulper Slurry; 4; -; R; 1 Dirty Water, 1 Gourd, 1 Gulper Innards, 1 Razorgrain
Hermit Crab Steak; 1; -; U; 1 Hermit Crab Meat
Honey; 1; -; U; 1 Honeycomb
Honey Cake; 4; -; R; 1 Honey, 1 Honeycomb, 1 Razorgrain, 2 Mirelurk Egg
Lamb Chops; 1; -; R; 1 Sheepsquach Meat
Mega Sloth Steak; 1; -; U; 1 Mega Sloth Meat
Mega Sloth Mushroom Soup; 2; -; U; 1 Dirty Water, 1 Mega Sloth Mushroom
Mongrel Ribs; 2; -; U; 1 Mongrel Dog Meat, 1 Lure Weed
Mutton Meat Pie; 4; -; R; 2 Sheepsquach Meat, 2 Razorgrain, 1 Dirty Water, 2 Carrot
Poached Angler; 1; -; C; 2 Angler Meat
Roasted Radrat; 1; -; C; 1 Radrat Meat
Scorchbeast Steak; 1; -; U; 1 Scorchbeast Meat
Scorchbeast Stew; 4; -; R; 1 Carrot, 1 Dirty Water, 1 Scorchbeast Meat, 1 Tato
Snallygaster Stew; 3; -; U; 1 Dirty Water, 1 Snallygaster Innards, 1 Tato""", "V")
items(W, "Food", "consumables", 6, 98, "Bighorner Steak; 1; -; C; 1 Bighorner Meat", "V")
items(W, "Food", "consumables", 6, 99, "Mushroom Cloud; 2; C1; R; 1 Gum Drops, 1 Nightstalker Egg, 1 Sugar Bombs", "V")

# ----------------------------------------------------------- robot workbench
W = "robot"
plates = list(db.execute("SELECT id, name FROM apparel WHERE type = 6 ORDER BY id"))
for prefix, label, c, perk in [("Factory", "Factory armor", 2, ""), ("Factory Storage", "Factory armor", 3, "A1"), ("Primal", "Primal plate", 2, ""),
                               ("Serrated", "Serrated plate", 3, "A1"), ("Noxious", "Noxious plate", 3, "A1"), ("Toxic", "Toxic plate", 5, "A3"),
                               ("Actuated", "Actuated frame", 2, ""), ("Voltaic", "Voltaic frame", 4, "A2"), ("Hydraulic", "Hydraulic frame", 5, "A3")]:
    found = [(i, n) for i, n in plates if n.startswith(prefix + " ") and (prefix != "Factory" or "Storage" not in n)]
    assert found, prefix
    for i, n in found:
        add(n, W, label, "apparel", i, c, perk, "R", "U" if perk else "C", 1, 221)
for name, c, perk, rarity in [("Hacking Module", 5, "", "C"), ("Lockpick Module", 5, "", "C"), ("Radiation Coils", 5, "X1", "U"), ("Recon Sensors", 5, "X1", "U"),
                              ("Regeneration Field", 4, "X2 S2", "R"), ("Resistance Field", 4, "X1 S1", "U"), ("Sensor Array", 4, "X1", "U"),
                              ("Stealth Field", 5, "X1", "R"), ("Tesla Coils", 5, "X2 S1", "R")]:
    add(name, W, "Robot mods", "robot_modules", item("robot_modules", name), c, perk, "S", rarity, 1, 221)
FULL = {"Armorer": "A", "Science!": "S", "Robotics Expert": "X", "Blacksmith": "B"}
for i, slot, name, c, perk, rarity, note in db.execute("SELECT id, slot, name, complexity, perks, rarity, note FROM robot_parts ORDER BY id"):
    codes = " ".join(FULL[p.rsplit(" ", 1)[0]] + p.rsplit(" ", 1)[1] for p in perk.split(", "))
    r = {"Common": "C", "Uncommon": "U", "Rare": "R"}[rarity]
    if slot == "attachment":
        add(name, W, "Robot weapons", "weapons", item("weapons", name), c, codes, note[0], r, 3, 83)
    elif slot == "mod":
        add(name, W, "Robot weapons", "weapon_mods", {"Shock Mod": 235, "Stun Mod": 236}[name], c, codes, "S", r, 3, 83)
    else:
        page = {"torso": 79, "legs": 80, "head": 81, "arm": 82}[slot]
        add(name, W, "Robot body parts", "robot_parts", i, c, codes, "R", r, 3, page)

# --------------------------------------------------------------------- output
seen = {}
for r in recipes:
    k = (r[4], r[5], r[10])
    assert k not in seen, ("twice", r, seen[k])
    seen[k] = r
q = lambda v: "NULL" if v is None else str(v) if isinstance(v, int) else "'" + v.replace("'", "''") + "'"
def insert(table, columns, rows):
    for i in range(0, len(rows), 200):
        print(f"INSERT INTO {table} ({columns}) VALUES")
        print(",\n".join("  (" + ", ".join(map(q, r)) + ")" for r in rows[i:i + 200]) + ";")

print("""-- 3.5.0: the books' recipes in one place. Written by tools/recipes/gen.py.
-- The old recipe tables were almost empty (4 cooking, 7 weapon mods) and no
-- character used them.""")
old = ["character_apparel_recipes", "character_chem_recipes", "character_cook_recipes", "character_powerarmor_recipes",
       "character_robot_armor_recipes", "character_robot_modules_recipes", "character_weapon_recipes"]
have = {n for n, in db.execute("SELECT name FROM sqlite_master WHERE type = 'table'")}
rest = [t for t in sorted(have) if re.search("_recipe(s|_)", t) and t not in old]
bases = [t for t in rest if t.endswith("_recipes")]
for t in old + [t for t in rest if t not in bases] + bases + ["recipe_materials", "repair_materials"]:
    assert t in have, t
    print(f"DROP TABLE {t};")
print("""
CREATE TABLE recipes (
  "id" INTEGER PRIMARY KEY,
  "name" TEXT NOT NULL,
  "station" TEXT NOT NULL, -- armor / power / weapons / chemistry / cooking / robot
  "category" TEXT NOT NULL,
  "kind" TEXT NOT NULL, -- the table of what it makes: weapon_mods, apparel_mods, consumables, ammo, weapons, apparel, robot_modules, robot_parts
  "item_id" INTEGER NOT NULL,
  "complexity" INTEGER NOT NULL,
  "skill_id" INTEGER NOT NULL REFERENCES skills (id),
  "rarity" INTEGER NOT NULL, -- 0 common, 1 uncommon (perks), 2 rare (found or taught)
  "taught" INTEGER NOT NULL DEFAULT 0, -- rare, but taking the perk teaches it
  "fits" INTEGER, -- only for this weapon, when the same mod has a recipe for each
  "sourcebook_id" INTEGER REFERENCES sourcebooks (id),
  "page" INTEGER,
  "note" TEXT NOT NULL DEFAULT ''
);
CREATE TABLE recipe_perks (
  "recipe_id" INTEGER NOT NULL REFERENCES recipes (id) ON DELETE CASCADE,
  "perk_id" INTEGER NOT NULL REFERENCES perks (id),
  "rank" INTEGER NOT NULL,
  PRIMARY KEY (recipe_id, perk_id)
);
-- none: the complexity decides (core p. 211)
CREATE TABLE recipe_ingredients (
  "id" INTEGER PRIMARY KEY,
  "recipe_id" INTEGER NOT NULL REFERENCES recipes (id) ON DELETE CASCADE,
  "kind" TEXT NOT NULL, -- common, uncommon, rare, consumables, ammo, named (no item in the app)
  "item_id" INTEGER,
  "label" TEXT NOT NULL DEFAULT '',
  "quantity" INTEGER NOT NULL
);
CREATE INDEX idx_recipe_ingredients_recipe ON recipe_ingredients (recipe_id);
-- rare recipes someone has found or been taught
CREATE TABLE character_recipes (
  "character_id" TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  "recipe_id" INTEGER NOT NULL REFERENCES recipes (id) ON DELETE CASCADE,
  PRIMARY KEY (character_id, recipe_id)
);
""")
insert("recipes", "id, name, station, category, kind, item_id, complexity, skill_id, rarity, taught, fits, sourcebook_id, page, note", recipes)
insert("recipe_perks", "recipe_id, perk_id, rank", perks)
insert("recipe_ingredients", "recipe_id, kind, item_id, label, quantity", needs)
print("""
-- Armor upgrades (core p. 136): these five were missing. Laminated, Resin and
-- Microcarbon Upgrade are synth materials listed a second time; they are no
-- longer offered, but one somebody has keeps working.""")
insert("apparel_mods", "id, name, slot, phys_dr, enrg_dr, rads_dr, health, effects, wgt, cost, skill", [(m[0], m[1], 4, 0, 0, m[2], 0, m[3], m[4], m[5], SKILLS["R"]) for m in NEW_MODS])
insert("apparel_mod_perks", "mod_id, perk_id, rank", [(m[0], PERKS[p], r) for m in NEW_MODS for p, r in m[6]])
print("INSERT INTO apparel_mod_available (apparel_id, mod_id) SELECT a.apparel_id, m.id FROM apparel_mod_available a JOIN apparel_mods m ON m.id BETWEEN 186 AND 190 WHERE a.mod_id = 23;")
print("DELETE FROM apparel_mod_available WHERE mod_id IN (23, 24, 25);")
print("\n-- Settler's Guide p. 82\nUPDATE robot_parts SET melee = 2 WHERE name = 'Robobrain Arm';")
missing = [f"{n} ({i})" for t in MODS for i, n in MODS[t].items() if (t, i) not in {(r[4], r[5]) for r in recipes}]
print(len(recipes), "recipes; mods without one:", ", ".join(missing), file=sys.stderr)
