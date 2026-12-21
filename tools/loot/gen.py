"""Writes the loot table migration (3.3.0) from the books' tables.

    python3 tools/loot/gen.py path/to/migrated.db > crates/db/migrations/0051_loot_tables.sql

Every item is looked up by name in the database; a name that isn't there
stops the script.
"""
import json, re, sqlite3, sys

db = sqlite3.connect(sys.argv[1])
NAMES = {}
for t in ["consumables", "ammo", "gear", "robot_modules", "weapons", "apparel"]:
    for i, n, b in db.execute(f"SELECT id, name, sourcebook_id FROM {t} ORDER BY id"):
        if b != 2:
            NAMES.setdefault((t, " ".join(n.split()).lower()), i)
for t in ["weapon_legendary", "armor_legendary"]:
    for i, n in db.execute(f"SELECT id, name FROM {t}"):
        NAMES[(t, n.lower())] = i

tables, rows = [], []
AUTO, LONG_SG, LONG_EW, STOCK, SHORT_SCOPE = 5, 17, 18, 48, 51

def table(key, name, category, book, page, dice, note=""):
    tables.append((key, name, category, book, page, dice, note))
    return key

def row(t, lo, hi, kind, name=None, qty="", label="", note="", mods=None, one_of=0, target=None):
    item = None
    if kind in ("consumables", "ammo", "gear", "robot_modules", "weapons", "apparel", "weapon_legendary", "armor_legendary"):
        k = (kind, name.replace("'", "’").lower())
        item = NAMES.get(k) or NAMES.get((kind, name.lower()))
        if item is None:
            sys.exit(f"{t} {lo}: no {kind} called {name}")
    elif not label:
        label = name or ""
    rows.append((t, lo, hi, kind, item, qty, label, note, json.dumps(mods or []), one_of, target))

def lines(t, kind, text, start=None):
    """'2-4 name (quantity) [note]' per line"""
    for line in text.strip().splitlines():
        m = re.match(r"\s*(\d+)(?:-(\d+))?\s+(.*?)(?:\s*\{(.*?)\})?(?:\s*\[(.*?)\])?\s*$", line)
        lo, hi, name, qty, note = int(m[1]), int(m[2] or m[1]), m[3], m[4] or "", m[5] or ""
        row(t, lo, hi, kind, name, qty=qty, note=note)

# ------------------------------------------------------------------- core

t = table("core_ammo", "Ammunition", "loot", 1, 200, "2d20")
lines(t, "ammo", """
2-4 2mm EC {6+3CD}
5 Plasma Cartridge {10+5CD}
6 Missile {2+1CD} [Scavenger adds only +1CD per rank]
7 Fusion Core {1} [Scavenger adds none]
8-9 5mm {10x(12+6CD)}
10-11 .50 {4+2CD}
12-13 Syringe {4+2CD}
14 Gamma Round {4+2CD}
15-16 Flamer Fuel {12+6CD}
17-18 .45 {9+4CD}
19-20 10mm {8+4CD}
21-22 .38 {10+5CD}
23 Flare {2+1CD}
24 .308 {6+3CD}
25-26 Shotgun Shell {6+3CD}
27-28 Fusion Cell {14+7CD}
29-30 Railway Spike {6+3CD}
31-32 .44 Magnum {4+2CD}
33-34 5.56mm {8+4CD}
35 Missile {2+1CD} [Scavenger adds only +1CD per rank]
36 Fusion Core {1} [Scavenger adds none]
37 Plasma Cartridge {10+5CD}
38-40 Mini-Nuke {1+1CD} [Scavenger adds none]
""")

t = table("core_armor", "Armor", "loot", 1, 201, "2d20",
          "For pieces, roll a hit location to see which one it is; roll again if there is no such piece. Power armor frames come without a fusion core.")
LIMBS = ["Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg"]
def pieces(lo, hi, base, label, head=True):
    for limb in LIMBS:
        if limb == "Head" and not head:
            continue
        row(t, lo, hi, "apparel", f"{base} {limb}", label=label, one_of=1)
pieces(2, 4, "X-01", "X-01 power armor piece")
row(t, 5, 6, "apparel", "Power Armor Frame")
pieces(7, 8, "T-60", "T-60 power armor piece")
row(t, 9, 10, "apparel", "Heavy", label="Heavy dog armor")
pieces(11, 11, "Combat, Sturdy", "Sturdy combat armor")
pieces(12, 12, "Metal, Heavy", "Heavy metal armor")
pieces(13, 13, "Raider Power Armor", "Raider power armor piece")
row(t, 14, 14, "apparel", "Medium", label="Medium dog armor")
pieces(15, 15, "Metal, Sturdy", "Sturdy metal armor")
pieces(16, 16, "Raider, Heavy", "Heavy raider armor", head=False)
row(t, 17, 17, "apparel", "Vault-Tec Head", label="Vault-Tec security armor", one_of=1)
row(t, 17, 17, "apparel", "Vault-Tec", label="Vault-Tec security armor", one_of=1)
pieces(18, 18, "Raider, Sturdy", "Sturdy raider armor", head=False)
pieces(19, 19, "Leather", "Leather armor", head=False)
pieces(20, 20, "Raider, Sturdy", "Sturdy raider armor", head=False)
pieces(21, 21, "Raider", "Raider armor", head=False)
pieces(22, 22, "Raider, Sturdy", "Sturdy raider armor", head=False)
pieces(23, 23, "Metal", "Metal armor")
row(t, 24, 24, "apparel", "Light", label="Light dog armor")
pieces(25, 25, "Leather, Sturdy", "Sturdy leather armor", head=False)
pieces(26, 26, "Combat", "Combat armor")
pieces(27, 27, "T-45", "T-45 power armor piece")
pieces(28, 28, "Leather, Heavy", "Heavy leather armor", head=False)
pieces(29, 29, "Synth", "Synth armor")
pieces(30, 30, "T-51", "T-51 power armor piece")
pieces(31, 32, "Combat, Heavy", "Heavy combat armor")
pieces(33, 34, "Synth, Sturdy", "Sturdy synth armor")
pieces(35, 35, "Raider, Sturdy", "Sturdy raider armor", head=False)
row(t, 36, 37, "apparel", "Power Armor Frame")
pieces(38, 40, "Synth, Heavy", "Heavy synth armor")

t = table("core_clothing", "Clothing", "loot", 1, 201, "2d20")
lines(t, "apparel", """
2 BoS Fatigues
3 Welder's Visor
4 BoS Scribe Hat
5 BoS Hood
6 BoS Scribe Armor
7 BoS Uniform
8 Hard Hat
9 Army Helmet
10-11 Lab Coat
12-13 Engineer's Armor
14-15 Road Leathers
16-17 Casual Clothing
18-19 Hides
20-21 Harness
22-23 Sack Hood
24-25 Military Fatigues
26-27 Tough Clothing
28-29 Heavy Coat
30-31 Utility Coveralls
32 Casual Hat
33 Hood or Cowl
34 Vault Jumpsuit
35-36 Formal Clothing
37 Formal Hat
38 Gas Mask
39 Cage Armor
40 Hazmat Suit
""")

t = table("core_food", "Food", "loot", 1, 202, "2d20")
lines(t, "consumables", """
2 Tarberry
3 Perfectly Preserved Pie
4 Melon [not irradiated]
5 Carrot [not irradiated]
6 Institute Food Packet
7 Sugar Bombs [preserved]
8 Mutfruit [not irradiated]
9 Fancy Lads Snack Cakes [preserved]
10 Sweet Roll
11 Razorgrain
12 Iguana Bits
13 Cram
14 Squirrel Bits
15 BlamCo Brand Mac and Cheese
16 Sugar Bombs
17 Potted Meat
18 Pork ‘n’ Beans
19 InstaMash
20 Dandy Boy Apples
21 Canned Dog Food
22 Fancy Lads Snack Cakes
23 Gum Drops
24 Mutfruit
25 Potato Crisps
26 Salisbury Steak
27 Yum-Yum Deviled Eggs
28 Brain Fungus
29 Corn
30 Gourd
31 Melon
32 Silt Bean
33 Tato
34 InstaMash [preserved]
35 Salisbury Steak [preserved]
36 Food Paste
37 Noodle Cup
38 Corn [not irradiated]
39 BlamCo Brand Mac and Cheese [preserved]
40 Tarberry
""")

t = table("core_foraging", "Foraging", "loot", 1, 202, "1d20",
          "An hour and a PER + Survival test, difficulty 1. Roll once for what it is; you find as many as your Survival rank, +1 per AP.")
lines(t, "consumables", """
1 Brain Fungus
3-4 Carrot
5-6 Corn
7-8 Gourd
9-10 Melon
11-12 Mutfruit
13-14 Razorgrain
15-16 Silt Bean
17-18 Tato
""")
for r, n in ((2, "Glowing fungus"), (19, "Hubflower"), (20, "Bloodleaf")):
    row(t, r, r, "text", n, note="a crafting ingredient")

t = table("core_beverages", "Beverages", "loot", 1, 203, "2d20")
lines(t, "consumables", """
2-3 Wine
4-5 Whiskey
6-8 Nuka-Cherry
9-11 Nuka-Cola
12-14 Bourbon
15 Blood Pack
16-18 Beer
19-23 Dirty Water
24-26 Purified Water
27 Blood Pack
28-30 Brahmin Milk
31-33 Rum
34-36 Moonshine
37-38 Vodka
39-40 Wine
""")

t = table("core_nuka_cola", "Nuka-Cola machine", "loot", 1, 203, "1d20", "Roll twice for what the machine holds.")
row(t, 1, 8, "text", "empty")
row(t, 9, 12, "junk", "Glass bottles", qty="1+2CD", note="each salvages for 2 common materials")
row(t, 13, 15, "consumables", "Nuka-Cola")
row(t, 16, 17, "consumables", "Nuka-Cola", qty="2")
row(t, 18, 18, "consumables", "Nuka-Cola"); row(t, 18, 18, "consumables", "Nuka-Cherry")
row(t, 19, 19, "consumables", "Nuka-Cola", qty="2"); row(t, 19, 19, "consumables", "Nuka-Cherry")
row(t, 20, 20, "consumables", "Nuka-Cola Quantum")

t = table("core_chems", "Chems", "loot", 1, 204, "2d20")
lines(t, "consumables", """
2 Super Stimpak
3 Calmex
4 Day Tripper
5 Addictol
6-7 Stimpak
8-9 RadAway
10-11 Psycho
12-13 Med-X
14-15 Daddy-O
16-17 Rad-X (Diluted)
18-19 Healing Salve
20-22 Dirty Water
23-24 Stimpak (Diluted)
25-26 RadAway (Diluted)
27-28 Buffout
29-30 Jet
31-32 Mentats
33-34 Rad-X
35-36 Stimpak
37 Antibiotics
38 Overdrive
39 Fury
40 X-Cell
""")

t = table("core_ranged", "Ranged weapons", "loot", 1, 204, "2d20", "Each comes with its ammunition's standard quantity.")
def gun(lo, hi, name, label="", mods=None):
    row(t, lo, hi, "weapons", name, label=label, mods=mods)
gun(2, 3, "Fat Man"); gun(4, 5, "Missile Launcher"); gun(6, 6, "Railway Rifle"); gun(7, 7, "Junk Jet")
gun(8, 8, "Flamer"); gun(9, 9, "Plasma Gun", "Plasma pistol"); gun(10, 10, "Laser Gun", "Laser rifle", [LONG_EW, STOCK])
gun(11, 11, "Institute Laser", "Institute laser rifle", [LONG_EW, STOCK]); gun(12, 12, "Syringer"); gun(13, 13, "Hunting Rifle")
gun(14, 14, "Assault Rifle"); gun(15, 15, "Laser Musket"); gun(16, 16, "Submachine Gun"); gun(17, 17, "10mm Pistol")
gun(18, 18, "Pipe Bolt-Action"); gun(19, 19, "Pipe Gun", "Auto pipe rifle", [AUTO, LONG_SG, STOCK])
gun(20, 20, "Pipe Gun", "Pipe rifle", [LONG_SG, STOCK]); gun(21, 21, "Pipe Gun"); gun(22, 22, "Pipe Gun", "Auto pipe gun", [AUTO])
gun(23, 23, "Pipe Revolver"); gun(24, 24, "Pipe Bolt-Action", "Pipe bolt-action rifle", [LONG_SG, STOCK])
gun(25, 25, "10mm Pistol", "10mm auto pistol", [AUTO]); gun(26, 26, "Double-Barrel Shotgun"); gun(27, 27, ".44 Pistol")
gun(28, 28, "Combat Rifle"); gun(29, 29, "Hunting Rifle", "Scoped hunting rifle", [LONG_SG, SHORT_SCOPE]); gun(30, 30, "Combat Shotgun")
gun(31, 31, "Institute Laser", "Institute laser pistol"); gun(32, 32, "Laser Gun", "Laser pistol"); gun(33, 33, "Minigun")
gun(34, 34, "Plasma Gun", "Plasma rifle", [LONG_EW, STOCK]); gun(35, 35, "Gatling Laser"); gun(36, 36, "Gauss Rifle")
gun(37, 38, "Heavy Incinerator"); gun(39, 40, "Gamma Gun")

t = table("core_melee", "Melee weapons", "loot", 1, 205, "2d20")
lines(t, "weapons", """
2 Deathclaw Gauntlet
3-4 Shishkebab
5-6 Sledgehammer
7-8 Ripper
9-10 Boxing Glove
11-12 Baton
13-14 Machete
15-16 Walking Cane
17-18 Pool Cue
19-20 Switchblade
21-22 Board
23-24 Lead Pipe
25-26 Rolling Pin
27-28 Pipe Wrench
29-30 Knuckles
31-32 Tire Iron
33-34 Sword
35-36 Aluminum Baseball Bat
37-38 Power Fist
39-40 Super Sledge
""")

t = table("core_thrown", "Thrown weapons and explosives", "loot", 1, 206, "2d20")
lines(t, "weapons", """
2 Nuka Grenade {1}
3-4 Pulse Mine {1}
5-6 Plasma Mine {1}
7-9 Bottlecap Mine {1}
10-12 Frag Grenade {2+1CD}
13-14 Molotov Cocktail {2+1CD}
15-19 Javelin {2+1CD}
20-22 Throwing Knives {4+2CD}
23-27 Baseball Grenade {2+1CD}
28-29 Molotov Cocktail {2+1CD}
30-32 Tomahawk {2+1CD}
33-35 Frag Mine {1}
36-37 Plasma Grenade {1}
38-39 Pulse Grenade {1}
40 Nuke Mine {1}
""")

t = table("core_oddities", "Oddities and valuables", "loot", 1, 207, "3d20")
def odd(lo, hi, kind, name, qty="", note=""):
    row(t, lo, hi, kind, name, qty=qty, note=note)
odd(3, 4, "robot_modules", "Regeneration Field")
odd(5, 6, "prewar", "", "5d20"); odd(7, 9, "caps", "", "5d20")
odd(10, 10, "robot_modules", "Stealth Field"); odd(11, 11, "robot_modules", "Recon Sensors"); odd(12, 12, "robot_modules", "Diagnosis Mod")
odd(13, 13, "gear", "Geiger Counter"); odd(14, 14, "gear", "Doctor's Bag")
row(t, 15, 15, "table", label="Magazine", target="core_publications")
odd(16, 16, "prewar", "", "4d20"); odd(17, 17, "caps", "", "4d20")
CONTAINER = "holds an item from a table the GM picks, of the container's rarity"
odd(18, 18, "text", "Container", note=CONTAINER)
odd(19, 19, "robot_modules", "Hazard Detection Mod"); odd(20, 20, "gear", "Radio"); odd(21, 21, "gear", "Lock Pick Set")
odd(22, 22, "gear", "Holotape Player"); odd(23, 23, "gear", "Large Backpack"); odd(24, 24, "prewar", "", "3d20"); odd(25, 25, "caps", "", "3d20")
odd(26, 26, "robot_modules", "Integral Boiler Mod"); odd(27, 27, "gear", "Signal Flare", "1+2CD"); odd(28, 28, "prewar", "", "2d20"); odd(29, 29, "caps", "", "2d20")
odd(30, 30, "gear", "Bobby Pin", "2+1CD"); odd(31, 31, "caps", "", "1d20"); odd(32, 32, "prewar", "", "1d20"); odd(33, 33, "gear", "Bobby Pin", "4+2CD")
odd(34, 34, "gear", "Small Backpack"); odd(35, 35, "gear", "Torch")
odd(36, 36, "text", "Note or holotape", note="the GM decides what it says")
odd(37, 37, "gear", "Bobby Pin", "6+3CD"); odd(38, 38, "consumables", "Robot Repair Kit"); odd(39, 39, "gear", "First Aid Kit"); odd(40, 40, "gear", "Lantern")
odd(41, 41, "gear", "Multi-Tool"); odd(42, 42, "robot_modules", "Hacking Module"); odd(43, 43, "robot_modules", "Lockpick Module")
odd(44, 44, "text", "Locked container", note="PER + Lockpick, difficulty equal to its rarity; holds two items of that rarity from tables the GM picks")
odd(45, 45, "gear", "Bobby Pin", "8+4CD"); odd(46, 46, "consumables", "Stealth Boy"); odd(47, 47, "gear", "Deluxe Toolkit"); odd(48, 48, "gear", "Flashlight")
odd(49, 49, "robot_modules", "Behavioral Analysis Mod"); odd(50, 50, "robot_modules", "Radiation Coils"); odd(51, 51, "robot_modules", "Sensor Array")
odd(52, 54, "text", "Key", note="or a password; opens one lock or computer of a difficulty up to its rarity")
odd(55, 57, "gear", "Bobby Pin", "10+5CD"); odd(58, 59, "consumables", "Stimpak Diffuser"); odd(60, 60, "robot_modules", "Tesla Coils")

t = table("core_junk", "Junk", "loot", 1, 208, "", "Roll 2d20 for how many you find; 1 Luck point adds your LCK. Each weighs 2 lbs. and is worth 2 caps. The Wanderer's Guide has tables for what each one is.")
row(t, 0, 0, "junk", "Junk", qty="2d20")

# ------------------------------------------------------------ publications

SERIES = [
    (1, "¡La Fantoma!", None, 172), (2, "Astoundingly Awesome Tales", 2, 173), (3, "Backwoodsman", 2, 173), (4, "Boxing Times", None, 173),
    (5, "Duck and Cover!", None, 174), (6, "Fixin’ Things", None, 174), (7, "Future Weapons Today", None, 174), (8, "Grognak the Barbarian", 2, 174),
    (9, "Guns and Bullets", 2, 175), (10, "Live & Love", 2, 176), (11, "Massachusetts Surgical Journal", None, 176), (12, "Meeting People", None, 176),
    (13, "Programmer’s Digest", None, 177), (14, "Tales of a Junktown Jerkey Vendor", None, 177), (15, "Tesla Science Magazine", 2, 177),
    (16, "True Police Stores", None, 178), (17, "Tumblers Today", 4, 178), (18, "Unstoppables", 4, 179), (19, "US Covert Operations Manual", 2, 179),
    (20, "Wasteland Survival Guide", 3, 180),
]
pubs = table("core_publications", "Publications", "publications", 1, 172, "1d20", "1 Luck point finds a rare book instead (Wanderer's Guide).")
for roll, name, width, page in SERIES:
    if width is None:
        row(pubs, roll, roll, "consumables", name)
        continue
    key = "issues_" + re.sub(r"[^a-z]+", "_", name.lower()).strip("_")
    row(pubs, roll, roll, "table", label=name, target=key)
    table(key, name + " issues", "publications", 1, page, "1d20")
    # the issues are in the book's order in the database
    issues = [n for (n,) in db.execute("SELECT name FROM consumables WHERE name LIKE ? ORDER BY id", (name + " - %",))]
    lo = 1
    for n in issues:
        hi = min(lo + width - 1, 20)
        row(key, lo, hi, "consumables", n, label=n.split(" - ", 1)[1])
        lo = hi + 1
    if lo <= 20:
        row(key, lo, 20, "reroll", "roll again")

rare = table("wanderers_rare_books", "Rare books", "publications", 4, 108, "1d20", "Costs 1 Luck point in place of a publication roll. Reading one takes an hour and opens a rare perk for your next level up.")
for r, i in db.execute("SELECT roll_value, consumable_id FROM wanderer_publications_loot ORDER BY roll_value"):
    row(rare, r, r, "consumables", db.execute("SELECT name FROM consumables WHERE id = ?", (i,)).fetchone()[0])

# --------------------------------------------------------------- legendary

TYPES = [("sg_roll", "small guns", "small_guns"), ("ew_roll", "energy weapons", "energy_weapons"), ("bg_roll", "big guns", "big_guns"),
         ("mw_roll", "melee weapons", "melee"), ("u_roll", "unarmed", "unarmed")]
LUCK = "1 Luck point moves the result up or down by your LCK."
for col, label, key in TYPES:
    pick = table(f"legendary_{key}", f"Legendary {label}", "legendary", 4, 96, "1d20", "1 Luck point lets you choose the table instead.")
    for n, (lo, hi) in ((1, (1, 10)), (2, (11, 20))):
        sub = f"legendary_{key}_{n}"
        row(pick, lo, hi, "table", label=f"table {n}", target=sub)
        table(sub, f"Legendary {label}, table {n}", "legendary", 4, 96 + n, "1d20", LUCK)
        last = 0
        for name, r in db.execute(f"SELECT name, {col} FROM weapon_legendary WHERE roll_table = ? AND {col} > 0 ORDER BY {col}", (n,)):
            if r != last + 1:
                sys.exit(f"{sub}: gap at {r}")
            row(sub, r, r, "weapon_legendary", name)
            last = r
        if last < 20:
            row(sub, last + 1, 20, "reroll", "roll again")
for col, label in (("head_roll", "head"), ("arm_roll", "arm"), ("torso_roll", "torso"), ("leg_roll", "leg")):
    t = table(f"legendary_armor_{label}", f"Legendary armor, {label}", "legendary", 4, 104, "1d20", LUCK)
    last = 0
    for name, r in db.execute(f"SELECT name, {col} FROM armor_legendary WHERE {col} > 0 ORDER BY {col}"):
        if r != last + 1:
            sys.exit(f"{t}: gap at {r} ({name})")
        row(t, r, r, "armor_legendary", name)
        last = r
    if last < 20:
        row(t, last + 1, 20, "reroll", "roll again")

# -------------------------------------------------------------------- junk

ADJUST = "You may move a result up or down by up to your LCK."
jt = table("junk", "Junk items", "junk", 4, 120, "1d20", "Which junk table to roll on. " + ADJUST)
def junk(key, name, page, text):
    t = table("junk_" + key, name, "junk", 4, page, "1d20", ADJUST)
    for line in text.strip().splitlines():
        roll, rest = line.strip().split(" ", 1)
        lo, _, hi = roll.partition("-")
        lo, hi = int(lo), int(hi or lo)
        if rest.startswith("="):
            kind, what = rest[1:].split(":", 1)
            if kind == "table":
                label, target = what.split("|")
                row(t, lo, hi, "table", label=label, target=target)
            else:
                row(t, lo, hi, kind, what)
            continue
        name_, parts, weight, cost = [x.strip() for x in rest.split("|")]
        row(t, lo, hi, "junk", name_, note=f"{parts}; {weight} lbs., {cost} caps")
for lo, hi, label, key in [(1, 4, "Animal products and food", "animal"), (5, 5, "Household items 1", "household_1"), (6, 6, "Household items 2", "household_2"),
                           (7, 7, "Household items 3", "household_3"), (8, 8, "Household items 4", "household_4"), (9, 12, "Sporting equipment", "sporting"),
                           (13, 14, "Science and technology", "science"), (15, 16, "Medical equipment", "medical"), (17, 20, "Workplace items", "workplace")]:
    row(jt, lo, hi, "table", label=label, target="junk_" + key)
junk("animal", "Animal products and food", 121, """
1-4 Animal hide | 3CD leather | 2 | 6
5-6 Mutated viscera | 1CD acid (Effect: 1 nuclear material) | <1 | 2
7 Blood sac | 1CD antiseptic (Effect: 1 fiberglass) | <1 | 4
8 Stinger or proboscis | 1 acid | <1 | 10
9-10 Bones and teeth | 3CD bone | 3 | 3
11 Radscorpion stinger | 1CD nuclear material | <1 | 30
12-20 =table:Food|core_food
""")
junk("household_1", "Household items 1", 121, """
1 Abraxo cleaner | 1 acid, 2 antiseptic, 1 fiberglass | 1 | 10
2 Alarm clock | 2 aluminum, 1 glass, 1 nuclear material, 1 spring | 1 | 10
3 Ashtray | 1 ceramic | <1 | 1
4 Bread box | 3 plastic | 1 | 2
5 Broom | 1 plastic, 2 wood | 3 | 2
6 Bucket | 2 steel | 3 | 2
7 Camera | 2 gears, 2 springs, 2 crystal | 3 | 15
8 Can | 2 aluminum or 2 steel | <1 | 1
9 Chalk | 2 asbestos | <1 | 2
10 Chessboard | 2 wood | 1 | 2
11 Cigar or cigarettes | 1 cloth | <1 | 1
12 Cigar box | 3 cloth, 1 fiberglass, 2 wood | <1 | 40
13 Cigarette carton | 2 plastic, 4 cloth, 2 asbestos | 1 | 50
14 Clothes hanger | 2 springs, 1 wood | <1 | 1
15 Clothing iron | 2 steel, 1 plastic | 3 | 3
16 Cooking oil | 1 plastic, 3 oil | <1 | 4
17 Cookware | 2 steel | 1 | 2
18 Cotton yarn | 1 cloth | <1 | 1
19 Crockery and tableware | 2CD ceramic, 2CD plastic or 1CD silver | 1 | 5
20 Crystal decanter | 1 cork, 4 crystal | 3 | 18
""")
junk("household_2", "Household items 2", 122, """
1 Cutlery | 1 plastic, steel or silver | <1 | 1
2 Cutting board | 2 wood | <1 | 2
3 Dishrag | 1 cloth | <1 | 1
4 Dog bowl | 2 plastic | <1 | 1
5 Extinguisher | 2 asbestos, 2 rubber, 4 steel | 6 | 6
6 Feather duster | 2 plastic, 1 cloth | 1 | 1
7 Flag | 4 cloth, 2 wood | 3 | 3
8 Giddyup Buttercup parts | 2CD springs, 1CD steel, 2CD gears, 1CD screws | 2 | 50
9 Glass bottle | 3CD glass | 1 | 2
10 Glassware | 4CD glass | 2 | 6
11 Globe | 1 screw, 2 cork, 2 plastic | 3 | 2
12 Hairbrush | 2 plastic, or 1 plastic and 1 silver | <1 | 20
13 Hot plate | 2 circuitry, 1 copper, 1 screw | 3 | 7
14 Kitchen scale | 3 steel, 3 springs | 2 | 6
15 Ladle | 2 steel | <1 | 2
16 Lamp | 1CD copper, 2CD glass | 3 | 15
17 Light bulb | 1 copper, 1 glass | <1 | 3
18 Mop | 2 wood, 2 cloth | 2 | 1
19 Newspaper | 2 cloth | <1 | 2
20 Oven mitt | 1 asbestos, 2 cloth | 1 | 1
""")
junk("household_3", "Household items 3", 123, """
1 Paint | 2 oil, 2 steel | 5 | 10
2 Paintbrush | 1 cloth, 1 wood | <1 | 2
3 Pen | 1 plastic | <1 | 1
4 Pencil | 1 lead, 1 wood | <1 | 1
5 Picture frame | 2 wood | 1 | 4
6 Pillow | 2CD cloth | 1 | 3
7 Plastic decorations | 1CD plastic | 1 | 2
8 Plunger | 2 rubber, 1 wood | 1 | 1
9 Pool ball | 2 plastic | <1 | 2
10 Radio | 1 circuitry, 1 copper, 2 plastic, 2 rubber | 3 | 10
11 Rat poison | 1 steel, 1 asbestos, 2 fiberglass | <1 | 6
12 Scissors | 1 plastic, 2 steel | <1 | 3
13 Shopping basket | 3 steel, 1 plastic | 1 | 1
14 Soap | 1 oil | <1 | 4
15 Spatula | 1 rubber, 1 steel | <1 | 1
16 Stuffed toy | 1 leather, 2CD cloth (Effect: 1 fiberglass) | 1 | 3
17 Tea or coffee cup | 2 ceramic | <1 | 1
18 Tea or coffee pot | 2 plastic, 2 steel, 1 asbestos; or 5 ceramic, 1 asbestos | 1 | 2
19 Toaster | 2 springs, 2 steel | 3 | 3
20 Toothbrush | 1 plastic | <1 | 1
""")
junk("household_4", "Household items 4", 123, """
1-2 Toothpaste | 1 plastic, 2 antiseptic | <1 | 3
3-4 Toy alien | 2 plastic, 1 rubber | <1 | 5
5-6 Toy vehicle | 1 screw, 2CD aluminum or wood (Effect: 1 plastic) | 1 | 8
7-8 Tray | 1CD wood, aluminum or plastic | 1 | 5
9-10 Umbrella | 2 plastic, 2 springs | 2 | 3
11-12 Vase | 2 ceramic or 2 glass | 3 | 25
13-14 Wooden spoon | 2 wood | <1 | 1
15-16 Wooden toy | 1CD wood | 1 | 2
17-18 Watch | 2 gears, 2 silver or gold, 1 spring | <1 | 25
19-20 =table:Workplace items|junk_workplace
""")
junk("sporting", "Sporting equipment", 124, """
1-2 Baseball | 2 cork, 1 leather | <1 | 4
3-4 Baseball base | 2 cloth, 2 plastic | 3 | 4
5-6 Baseball glove | 3 leather | 1 | 4
7-8 =weapons:Baseball Bat
9-10 Basketball | 3 rubber | 1 | 2
11-12 Bowling ball | 7 plastic | 8 | 5
13-14 Bowling pin | 2 plastic, 2 wood | 3 | 3
15-16 Dumbbells, barbells and weights | 5CD lead | 25 | 4
17-18 Kickball | 3 rubber | <1 | 1
19-20 Life preserver | 3 plastic, 1 spring | 3 | 6
""")
junk("science", "Science and technology", 124, """
1 Battery | 3 lead, 3 acid, 1 plastic | 6 | 20
2 Circuit board | 4CD circuitry, 1CD plastic | 2 | 25
3 Coolant | 2 acid, 1 plastic | 1 | 7
4 Cutting fluid | 3 oil, 1 steel | 1 | 7
5 Duct tape | 1 adhesive, 1 cloth; or 1 ballistic fiber, 1 adhesive | <1 | 12
6 Electrical cable | 2 copper, 3 steel | 1 | 15
7 Fuse | 1 copper, 1 glass | <1 | 5
8 High-powered magnet | 3 copper, 1 ceramic, 1 nuclear material | 5 | 13
9 High-powered microscope | 2 crystal, 1 fiber optics, 2 gears, 2 glass | 5 | 22
10 High-tech gadget | 1CD fiber optics, 1CD asbestos, 1 glass, 2 circuitry (any Effects: 1 nuclear material) | 2 | 150
11 Lab equipment | 2 aluminum, wood, copper or steel | 5 | 15
12 Lab glassware | 1 glass | <1 | 2
13 Metal ingot | 10 copper, gold or silver | 2 | 300
14 Microscope | 2 gears, 2 glass, 2 crystal, 1 fiber optics | 5 | 22
15 Radio | 1 circuitry, 1 copper, 2 plastic, 2 rubber | 3 | 10
16 Sensor | 1 aluminum, 1 nuclear material | <1 | 20
17 Solvent | 3 steel, 4 antiseptic | 1 | 15
18 Suprathaw antifreeze | 4 acid, 3 plastic | 2 | 8
19 Turpentine | 2 steel, 2 antiseptic | 1 | 10
20 Vacuum tube | 1 copper, 2 glass | <1 | 3
""")
junk("medical", "Medical equipment", 125, """
1-2 Bandages | 2 cloth | 1 | 2
3 =consumables:Blood Pack
4 Bone saw | 1 rubber, 2 steel | 2 | 5
5-6 =consumables:Dirty Water
7-8 Empty blood pack or IV bag | 1 plastic | <1 | 1
9 High-powered microscope | 2 crystal, 1 fiber optics, 2 gears, 2 glass | 5 | 22
10 Lab equipment | 2 aluminum, wood, copper or steel | 5 | 15
11 Lab glassware | 1 glass | <1 | 2
12 =consumables:Purified Water
13 =consumables:RadAway (Diluted)
14-15 Scalpel | 1 steel | <1 | 5
16 =consumables:Stimpak
17-18 =consumables:Stimpak (Diluted)
19-20 Tweezers | 1 aluminum | <1 | 8
""")
junk("workplace", "Workplace items", 125, """
1 Bag of cement | 5 concrete | 8 | 15
2 Bag of fertilizer | 1 acid, 4 fertilizer | 4 | 25
3 Blowtorch | 2 steel, 1 oil | 3 | 15
4-6 Clipboard | 1 spring, 1 wood | <1 | 2
7 Desk fan | 2 gears, 2 screws, 2 steel | 3 | 4
8 Duct tape | 1 adhesive, 1 cloth; or 1 ballistic fiber, 1 adhesive | <1 | 12
9 Magnifying glass | 2 glass, 1 copper, 2 crystal | <1 | 8
10 Military ammo bag | 2 ballistic fiber | 3 | 4
11-12 Oil can | 1 aluminum, 4 oil | <1 | 15
13 Shovel | 3 steel, 3 wood | 5 | 3
14 Typewriter | 3 gears, 2 screws, 3 springs | 5 | 11
15 Wonderglue | 2 adhesive | <1 | 20
16 Hubcap | 2 screws, 2 aluminum | 3 | 5
17 Auto parts | 2CD steel | 3 | 2
18-19 Metal tools | 1+1CD steel (Effect: 1 wood or gears) | 1 | 1
20 Telephone | 2 circuitry, 1 copper, 2 fiberglass | 3 | 5
""")

# ---------------------------------------------------------- Winter of Atom

def place(key, name, page, note, text):
    t = table("atom_" + key, name, "places", 5, page, "2d20", note)
    for line in text.strip().splitlines():
        m = re.match(r"(\d+)(?:-(\d+))? (\w+):(.*?)(?:\{(.*?)\})?(?:\[(.*?)\])?(?:<(.*?)>)?$", line.strip())
        if not m:
            sys.exit(line)
        lo, hi, kind, name_, qty, note_, label = int(m[1]), int(m[2] or m[1]), m[3], m[4].strip(), m[5] or "", m[6] or "", m[7] or ""
        for n in name_.split(" + "):
            row(t, lo, hi, kind, n, qty=qty, note=note_, label=label)
    return t
t = place("winter_wasteland", "Winter wasteland", 34, "", """
2 apparel:Heavy<Heavy dog armor>
3 weapons:10mm Pistol
4 consumables:Addictol
5 consumables:Day Tripper
6 weapons:Machete
7 weapons:Sledgehammer
8 consumables:Healing Salve
9 ammo:.45{9+4CD}
10 materials:Uncommon materials{3+5CD}
11 consumables:Pork ‘n’ Beans
12 gear:Signal Flare{1+2CD}
13 gear:Holotape Player
14 weapons:Tomahawk{2+1CD}
15 weapons:Pool Cue
16 apparel:Hard Hat
17 apparel:Military Fatigues
18 text:Flapper dress
19 text:Well-preserved athletic clothes
20 consumables:Wine
21 junk:Glass bottles{1+2CD}[each salvages for 2 common materials]
22 materials:Common materials{5+5CD}
23 consumables:Yum-Yum Deviled Eggs
24 apparel:Lab Coat
25 consumables:Iguana Bits
26 consumables:Potato Crisps
27 ammo:Flare{2+1CD}
28 ammo:Syringe{2+2CD}
29 prewar:{4d20}
30 text:Toolkit
31 gear:First Aid Kit
32 gear:Lantern
33 consumables:Stimpak
34 consumables:RadAway
35 weapons:Knuckles
36 weapons:Tire Iron
37 consumables:Super Stimpak
38 consumables:Buffout
39 consumables:Jet
40 materials:Rare materials{1+5CD}
""")
t = place("boston_sewers", "Boston sewers", 68, "", """
2-3 apparel:Utility Coveralls
6-7 ammo:Syringe{4+2CD}
8-9 consumables:Sugar Bombs[irradiated]
10-11 materials:Uncommon materials{3+5CD}
12-13 consumables:Dirty Water
14-15 text:Key
16-17 consumables:Nuka-Cola{1CD}
18-19 weapons:Lead Pipe
20-21 materials:Common materials{5+5CD}
22-23 gear:Geiger Counter
24-25 consumables:Stimpak
26-27 consumables:Berry Mentats
28-29 ammo:Flamer Fuel{12+6CD}
30 text:Church of Atom pamphlet[about the river glowing green]
31 text:Radio stuck on one station[a man reads the Last Son's scripture]
32 text:Handmade holy symbol of the Last Son[matches Brother Landon's from The Train Job]
33 text:Pristine white robes[a green sun on the breast]
34 gear:Signal Flare{1+2CD}
35 consumables:RadAway{2CD}
36 consumables:Rad-X
37 text:Defaced Church of Atom pamphlet
38 materials:Rare materials{1+5CD}
39 ammo:Fusion Cell{14+7CD}
40 consumables:Psycho
""")
row(t, 4, 5, "weapons", "Combat Shotgun"); row(t, 4, 5, "ammo", "Shotgun Shell", qty="6+3CD")
t = place("glowing_sea", "Glowing Sea", 196, "", """
2 weapons:Fat Man
3-4 ammo:Mini-Nuke{1+1CD}
5-6 weapons:Gamma Gun
7 weapons:Gauss Rifle
8-9 ammo:2mm EC{6+3CD}
10-11 junk:Shattered deathclaw gauntlet
12 consumables:Rad-X
13-14 ammo:Fusion Cell{14+7CD}
15 apparel:Military Fatigues
16 apparel:Formal Clothing
17 apparel:Casual Clothing
18 apparel:Heavy Coat
19 gear:Geiger Counter
20 junk:Hazmat suit[ripped]
21 consumables:Dirty Water
22 materials:Common materials{5+5CD}
23 consumables:Potted Meat
24 consumables:Tesla Science Magazine - US Army Goes to Space
25 consumables:Astoundingly Awesome Tales - Attack of the Metal Men!
26 prewar:{5d20}
27 consumables:Live & Love - Nuke-the-Man!
28 gear:Bobby Pin{10+5CD}
29 consumables:Wasteland Survival Guide - The Bright Side of Radiation Poisoning
30 junk:Holy symbol of the Last Son's cult[trampled and frozen]
31 materials:Uncommon materials{3+5CD}
32-34 ammo:10mm{8+4CD}
35-36 ammo:Shotgun Shell{6+3CD}
37-38 consumables:US Covert Operations Manual - FH 5-10 Tiptoe Through the Tulips
39 materials:Rare materials{1+5CD}
40 consumables:Stealth Boy
""")
t = place("whately", "Whately Research Facility", 217, "Difficulty 2, complications on 17-20, 10 minutes a room: 1 item, +1 per AP, 4 at most.", """
2 ammo:Mini-Nuke{1+1CD}
5-6 weapons:Gamma Gun[with an Electric Signal Carrier Antennae]
7 weapons:Syringer[with a Recoil Compensating stock]
8-9 ammo:Syringe{4+2CD}[any one type]
10-11 ammo:Shotgun Shell{6+3CD}
12 ammo:.44 Magnum{4+2CD}
13-14 ammo:Gamma Round{4+2CD}
15 apparel:Formal Clothing[pre-war]
16 text:Pre-war military uniform
17 apparel:Lab Coat
18 apparel:Hazmat Suit
19 apparel:Welder's Visor
20 apparel:Hard Hat
21 apparel:Utility Coveralls
22 consumables:Perfectly Preserved Pie
23 consumables:Whiskey
24 text:Coroner's report on a chemical weapon test patient[a cruel joke scribbled on the back]
25 text:Church of Atom pamphlet[asks to be divided]
26 text:Holotape[a man regrets going down there]
27 text:Holotape[a woman prays to the Black Star]
28 text:Holotape[the Last Son announces the Great Division]
29 text:Obsidian statuette of a tentacled star
30 text:Preserved human hand[still moving]
31 robot_modules:Behavioral Analysis Mod
32-34 consumables:Addictol
35-36 consumables:Super Stimpak
37-38 consumables:Berry Mentats
39 consumables:Ultra Jet
40 consumables:X-Cell
""")
for limb in LIMBS:
    row(t, 3, 4, "apparel", f"Combat, Heavy {limb}", label="Heavy combat armor", note="with a Polymer mod; helmet, chest, arm or leg", one_of=1)

# ------------------------------------------------------------------ checks

for key, name, _, _, _, dice, _ in tables:
    if not dice:
        continue
    n = int(dice.split("d")[0])
    hit = {}
    for r in rows:
        if r[0] == key:
            for v in range(r[1], r[2] + 1):
                hit.setdefault(v, set()).add((r[1], r[2]))
    want = set(range(n, n * 20 + 1))
    if set(hit) != want or any(len(v) > 1 for v in hit.values()):
        sys.exit(f"{key}: missing {sorted(want - set(hit))}, extra {sorted(set(hit) - want)}, twice {[k for k, v in hit.items() if len(v) > 1]}")
keys = {t[0] for t in tables}
assert all(r[10] in keys for r in rows if r[3] == "table")
assert len(keys) == len(tables)

def q(v):
    return "NULL" if v is None else str(v) if isinstance(v, int) else "'" + v.replace("'", "''") + "'"

out = ["""-- Every loot table in one shape (3.3.0), checked against the books. Written by
-- tools/loot/gen.py; change the tables there or in a later migration.
--
-- A result is every row with the rolled number between low and high; with
-- one_of set, it is one of them (a piece of armor by hit location). kind is
-- the table item_id is in, or caps / prewar (quantity in caps), materials,
-- junk, text, table (roll on `target`) or reroll. label replaces the item's
-- name; mods are weapon_mods ids the item comes with.
CREATE TABLE loot_tables (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    category TEXT NOT NULL,
    sourcebook_id INTEGER NOT NULL,
    page INTEGER,
    dice TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '',
    sort INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE loot_rows (
    id INTEGER PRIMARY KEY,
    table_id TEXT NOT NULL REFERENCES loot_tables(id) ON DELETE CASCADE,
    low INTEGER NOT NULL,
    high INTEGER NOT NULL,
    kind TEXT NOT NULL,
    item_id INTEGER,
    quantity TEXT NOT NULL DEFAULT '',
    label TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '',
    mods TEXT NOT NULL DEFAULT '[]',
    one_of INTEGER NOT NULL DEFAULT 0,
    target TEXT
);
CREATE INDEX idx_loot_rows_table ON loot_rows(table_id, low);

INSERT INTO loot_tables (id, name, category, sourcebook_id, page, dice, note, sort) VALUES"""]
out.append(",\n".join("(" + ", ".join(q(v) for v in (*t, i)) + ")" for i, t in enumerate(tables, 1)) + ";\n")
order = {t[0]: i for i, t in enumerate(tables)}
rows.sort(key=lambda r: (order[r[0]], r[1]))
for a in range(0, len(rows), 200):
    out.append("INSERT INTO loot_rows (table_id, low, high, kind, item_id, quantity, label, note, mods, one_of, target) VALUES")
    out.append(",\n".join("(" + ", ".join(q(v) for v in r) + ")" for r in rows[a:a + 200]) + ";\n")
out.append("-- The tables these replace: melee and thrown weapons held the food table's ids, and\n-- food, foraging and beverages had a few wrong rows.")
OLD = [n for (n,) in db.execute("SELECT name FROM sqlite_master WHERE type = 'table' AND (name LIKE 'core\\_%loot%' ESCAPE '\\' OR name = 'wanderer_publications_loot') ORDER BY name")]
out += [f"DROP TABLE IF EXISTS {n};" for n in OLD]
out.append("""
-- Two misspelled magazines.
UPDATE consumables SET name = 'Tales of a Junktown Jerky Vendor' WHERE name = 'Tales of a Junktown Jerkey Vendor' AND sourcebook_id = 1;
UPDATE consumables SET name = 'True Police Stories' WHERE name = 'True Police Stores' AND sourcebook_id = 1;""")
print("\n".join(out))
print(len(tables), "tables", len(rows), "rows; replaces", OLD, file=sys.stderr)
