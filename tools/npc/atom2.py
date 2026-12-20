# Winter of Atom questbook NPCs, part 2 (sourcebook 5, 0037). The Yao Guai
# reprint is its own entry (HP 46). Repeated pages are one entry; the
# Children of Atom Fanatic (Shotgun) and Minuteman Rifleman are already in 0036.
from core_creatures import IMM, atk, ab
from core_factions import L

C = []
def cr(**k): C.append(k)
P = []
def ch(**k): P.append(k)
COA, GH, SM = "Children of Atom", "Ghouls", "Super Mutants"
ARM1 = L((0, 0), (1, 1), (1, 1), (1, 1))
ARM3 = L((0, 0), (3, 3), (3, 3), (3, 3))
def rad_res(who, n, how="moderately high"): return ab("Rad Resistant", f"{who} can survive {how} radioactivity for prolonged periods. They have Radiation DR {n}.")
def imm_rad(who): return ab("Immunities", f"{who} is immune to Radiation damage and its effects.")
def imm_both(who): return ab("Immunities", f"{who} is immune to Poison and Radiation damage and their effects.")
ROBOT_DIS = lambda who: ab("Immunities", f"{who} is immune to Poison and Radiation damage and their effects. Also, they are immune to all diseases.")
GAMMA = lambda tn: atk("Gamma Gun", "PER", "Energy Weapons", tn, 3, "Radiation", ["Piercing 1", "Stun"], ["Blast", "Inaccurate"], "M")
MACHETE = lambda tn, d=4: atk("Machete", "STR", "Melee Weapons", tn, d, "Physical", ["Piercing 1"])
PLASMA = atk("Agitated Recoil Compensated Plasma Gun", "PER", "Energy Weapons", 12, 7, "Physical/Energy", ["Vicious"], ["Close Quarters", "Two-Handed"], "C", 2)
RIPPER = atk("Curved Ripper", "STR", "Melee Weapons", 14, 7, "Physical", ["Piercing 1", "Vicious"], note="you can spend 2 AP to disarm the target, knocking one held weapon away")
SHOCK = ab("Shock Trooper", "The shock trooper gains the Close Quarters quality with all ranged weapons and the Piercing effect with all melee weapons.")
DEADSHOT = ab("Deadshot", "Once per combat, the guard can increase the difficulty of their next ranged attack by 1. If they hit, they double the number of CD rolled to determine damage.")
RADIATION_PULSE = lambda who, n: ab("Radiation Pulse", f"Once per combat, {who} may spend a major action to unleash a radiation pulse, inflicting {n}CD Radiation damage to all creatures within Close range. Any defeated ghoul within range is restored to 1 HP and returns to the fight during the next round.")
MONSTROUS = lambda who, she="it": ab("Monstrous", f"When {who} misses with an attack, {she} immediately makes the same attack as a free action without increasing the test's difficulty. The new attack must target a creature in the same Range that {she} has not attacked yet this turn. Additionally, {she} only suffers a Critical Hit if an attack inflicts 14+ damage (after damage resistance) in a single hit, rather than the normal 5+.")

# --- characters ---------------------------------------------------------
ch(name="Neighborhood Watch", lvl=6, type=1, keywords=["Human"], xp=45,
   special=[5, 5, 7, 6, 5, 6, 4],
   skills={"barter": 1, "energyWeapons": 3, "meleeWeapons": 1, "repair": 1, "sneak": 2, "speech": 3, "survival": 4}, tags=[],
   health=13, initiative=11, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=0, enrg=0, rads=0, pois=0, dr_note="Rad. and Poison DR are printed \"0/Immune\": Immune when the watch member is a ghoul.",
   attacks=[atk("Muzzled Submachine Gun", "AGI", "Small Guns", 10, 3, "Physical", ["Burst"], ["Two-Handed"], "C", 4),
            atk("Heavy Lead Pipe", "STR", "Melee Weapons", 9, 5, "Physical")],
   abilities=[ab("Ghoul Immunity", "Neighborhood Watch members are often ghouls, though not always. Ghouls are immune to Poison and Radiation damage and their effects. Also, they are immune to all diseases."),
              ab("Let Rip", "Once per combat, the Neighborhood Watch may 'let rip' with a volley from their Muzzled Submachine Gun, adding the weapon's Fire Rate of 4 to the weapon's damage for a single attack (for 7CD total).")],
   items=["Three-Piece Suits and Fedora (Formal Clothing)", "Heavy Lead Pipe", "Muzzled Submachine Gun", "5+10CD .45 Rounds", "2CD Bobby Pins", "Wealth 2"], description=None)

ch(name="Diamond City Security", lvl=6, type=1, keywords=["Human"], xp=45,
   special=[6, 6, 6, 5, 5, 6, 4],
   skills={"athletics": 3, "meleeWeapons": 4, "smallGuns": 4, "speech": 1, "survival": 2, "unarmed": 1}, tags=[],
   health=12, initiative=12, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0,
   attacks=[atk("Chain-Wrapped Aluminum Baseball Bat", "STR", "Melee Weapons", 10, 7, "Physical", qualities=["Two-Handed"]),
            atk("Long Barrel Quick Pipe Gun", "AGI", "Small Guns", 10, 3, "Physical", qualities=["Close Quarters"], rng="M", rate=2)],
   abilities=[ab("Home Run", "Once per combat, the Diamond City Security can swing their baseball bat with all their might, adding their Athletics skill of 3 to their target number (for a total of TN 13). Their first success generates an additional success.")],
   items=["Baseball Uniform (Tough Clothing)", "Chain-Wrapped Baseball Bat", "Long Barrel Quick Pipe Gun", "5+10CD .38 Rounds", "2x Stimpaks", "Wealth 1"], description=None)

ch(name="Mirage Security Guard", lvl=6, type=1, keywords=["Human"], xp=45,
   special=[6, 6, 6, 5, 5, 6, 4],
   skills={"athletics": 1, "barter": 1, "meleeWeapons": 5, "smallGuns": 5, "survival": 2, "unarmed": 1}, tags=[],
   health=12, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=3, enrg=3, rads=0, pois=0, loc=ARM3,
   attacks=[MACHETE(11), atk("Combat Rifle", "AGI", "Small Guns", 11, 5, "Physical", qualities=["Two-Handed"], rng="M", rate=2)],
   abilities=[DEADSHOT],
   items=["Heavy Raider Chest Piece", "Heavy Raider Leg x2", "Heavy Raider Arm x2", "Combat Rifle", "Machete", "9+4CD .45 rounds", "Wealth 1"], description=None)

ch(name="Pilgrim", lvl=6, type=1, keywords=["Human"], xp=45,
   special=[5, 6, 6, 7, 5, 5, 4],
   skills={"barter": 1, "energyWeapons": 4, "meleeWeapons": 1, "repair": 1, "sneak": 2, "speech": 2, "survival": 4}, tags=[],
   health=12, initiative=11, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=2, pois=0, loc=ARM1,
   attacks=[MACHETE(6), atk("Plasma Gun", "PER", "Energy Weapons", 10, 6, "Physical/Energy", qualities=["Close Quarters"], rng="C", rate=1)],
   abilities=[ab("Rad Resistant", "The Pilgrim can survive moderate radioactivity for prolonged periods. They have a Radiation DR of 2.")],
   items=["Tough Clothing", "Plasma Gun", "Machete", "6+3CD fusion cells", "Wealth 1"], description=None)

ch(name="Thrash", lvl=10, type=2, keywords=["Mutated", "Human"], xp=148, family=SM,
   special=[10, 8, 8, 5, 6, 5, 2],
   skills={"athletics": 2, "barter": 4, "meleeWeapons": 4, "repair": 2, "smallGuns": 2, "speech": 4, "survival": 3, "unarmed": 1}, tags=[],
   health=23, initiative=15, defense=1, carry=250, melee_bonus=2, luck=5,
   phys=3, enrg=3, rads=IMM, pois=IMM, loc=L((2, 2), (3, 3), (3, 3), (3, 3)),
   attacks=[atk("Shishkebab", "STR", "Melee Weapons", 14, 7, "Energy", ["Piercing 1"], ["Two-Handed", "Parry"])],
   abilities=[ab("Immunities and Resistances", "Thrash is immune to Radiation and Poison damage and their effects. Additionally, Thrash gains a +2 to Physical and Energy damage resistances (included)."),
              ab("Fire Tornado Strike", "Once per combat, Thrash can use a major action to go on a fiery rampage. She makes an attack with her Shishkebab against any number of targets within Close range, but increases the difficulty of the tests by 1.")],
   items=["Road Leathers", "Shishkebab", "Junk (Assorted Human Bones)", "Wealth 2"], description=None)

ch(name="Super Mutant", lvl=5, type=1, keywords=["Mutated", "Human"], xp=38, family=SM,
   special=[9, 5, 7, 4, 4, 5, 4],
   skills={"meleeWeapons": 4, "smallGuns": 4, "survival": 3, "unarmed": 2}, tags=[],
   health=12, initiative=10, defense=1, carry=240, melee_bonus=2, luck=None,
   phys=2, enrg=2, rads=IMM, pois=IMM,
   attacks=[atk("Improvised Weapon", "STR", "Melee Weapons", 13, 6, "Physical", qualities=["Two-Handed"]),
            atk("Pipe Bolt-Action Rifle", "AGI", "Small Guns", 9, 5, "Physical", ["Piercing 1"], ["Two-Handed"], "M")],
   abilities=[ab("Immunities and Resistances", "Thrash is immune to Radiation and Poison damage and their effects. Additionally, Thrash gains a +2 to Physical and Energy damage resistances (included).")],
   items=["Pipe Bolt-Action Rifle", "assorted human bones", "6+3CD .308 ammo", "Wealth 1"], description=None)

ch(name="Mister Gutsy Patriot", lvl=8, type=2, keywords=["Robot"], xp=120, family="Mister Handy",
   special=[8, 8, 5, 6, 7, 8, 4],
   skills={"athletics": 2, "bigGuns": 4, "energyWeapons": 4, "explosives": 2, "meleeWeapons": 4, "repair": 3, "speech": 3}, tags=[],
   health=17, initiative=18, defense=1, carry=230, melee_bonus=1, luck=2,
   phys=5, enrg=5, rads=IMM, pois=IMM,
   attacks=[atk("Compressed Long Barrel Napalmer", "PER", "Big Guns", 12, 5, "Energy", ["Burst", "Persistent", "Spread"], rng="C", rate=5),
            atk("Laser Pistol", "AGI", "Energy Weapons", 12, 5, "Energy", ["Piercing 1"], ["Close Quarters"], "C", 3),
            atk("Pincer", "STR", "Melee Weapons", 12, 4, "Physical")],
   abilities=[ab("Immunities", "The Mister Gutsy Patriot is a robot that moves through jet propulsion and hovers above the ground, unaffected by difficult terrain or obstacles. It is also immune to Poison and Radiation damage and their effects, plus the effects from disease, starvation, suffocation, and thirst."),
              ab("Major General", "The Mister Gutsy Patriot attacks characters not wearing Memorial Battle Armor Plating and treats those who do wear the plating as revered war generals from the old world."),
              ab("World on Fire", "Once per combat, the Mister Gutsy Patriot burns extra fuel to unleash a wave of ripping flames from its napalmer. The attack loses the Spread effect but adds its Fire Rate to the damage (for 10CD total). Plumes of smoke cause the difficulty of attacks made against targets in the Mister Gutsy's zone to increase by 1 until the start of its next turn.")],
   options=[ab("Memorial Battle Armor Plating", "Robot armor: Physical 5, Energy 5, location All, carry weight +30, cost 300, perks Armorer 2.")],
   salvage="Scavengers can salvage from a destroyed Mister Gutsy Patriot by making a successful INT + Science test with a difficulty of 3. A success yields a Compressed Long Barrel Napalmer, Memorial Battle Armor Plating, 12+6CD flamer fuel, 2d20 fusion cells, 3CD units of Uncommon Materials with +1CD per AP spent, and each Effect rolled yields 1 Rare Material.",
   description=None)

ch(name="Robber", lvl=6, type=1, keywords=["Human"], xp=45,
   special=[6, 6, 6, 5, 5, 6, 4],
   skills={"athletics": 1, "barter": 1, "meleeWeapons": 4, "smallGuns": 5, "sneak": 2, "survival": 2}, tags=[],
   health=12, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=3, enrg=3, rads=0, pois=0, loc=ARM3,
   attacks=[MACHETE(10), atk("Double-Barreled Shotgun", "AGI", "Small Guns", 11, 6, "Physical", ["Spread", "Vicious"], ["Inaccurate", "Two-Handed"], "C")],
   abilities=[ab("Double-Tap", "Once per combat, the robber can spend a major action to make two attacks with their shotgun against the same target without spending AP or increasing the difficulty of the second attack.")],
   items=["Heavy Raider Chest Piece", "Heavy Raider Leg x2", "Heavy Raider Arm x2", "Double-Barreled Shotgun", "Machete", "6+3CD Shotgun Shells", "Wealth 1"], description=None)

ch(name="Children of Atom Soldier", lvl=8, type=1, keywords=["Human"], xp=60, family=COA,
   special=[8, 5, 6, 5, 5, 5, 5],
   skills={"athletics": 2, "barter": 1, "energyWeapons": 3, "meleeWeapons": 3, "smallGuns": 3, "sneak": 2, "speech": 1, "survival": 2}, tags=[],
   health=14, initiative=10, defense=1, carry=230, melee_bonus=1, luck=None,
   phys=1, enrg=2, rads=3, pois=0, loc=L((0, 0), (1, 2), (1, 2), (1, 2)),
   attacks=[MACHETE(11), atk("Pipe Bolt-Action", "AGI", "Small Guns", 8, 5, "Physical", ["Piercing 1"], ["Unreliable"], "C")],
   abilities=[rad_res("The soldier", 3, "moderate")],
   options=[ab("Printed variant", "A second copy has Rad. DR Immune and, in place of Rad Resistant, Immunities: the Children of Atom Soldier is immune to Radiation damage and its effects.")],
   items=["Leather Chest Piece", "Leather Arm", "Leather Leg", "Tough Clothing", "Machete", "Pipe Bolt-Action", "2d20 .308 rounds", "Wealth 1"], description=None)

ch(name="Children of Atom Shock Trooper", lvl=8, type=2, keywords=["Human"], xp=120, family=COA,
   special=[9, 8, 8, 5, 5, 7, 4],
   skills={"athletics": 4, "energyWeapons": 4, "meleeWeapons": 4, "survival": 2, "throwing": 4}, tags=[],
   health=20, initiative=17, defense=1, carry=230, melee_bonus=2, luck=2,
   phys=3, enrg=4, rads=IMM, pois=0,
   attacks=[PLASMA, RIPPER,
            atk("Flashbang Grenade", "AGI", "Throwing", 11, 3, "Poison", ["Persistent", "Stun"], ["Blast", "Thrown"], "M")],
   abilities=[ab("Rad Resistant", "The Child of Atom can survive moderately high radioactivity for prolonged periods. It has Radiation DR 5."), SHOCK],
   items=["Reinforced Heavy Combat Armor (Helmet, Chest Piece, 2x Leg, 2x Arm)", "Curved Ripper", "Agitated Recoil Compensated Plasma Rifles", "10+5CD Plasma Cartridges", "2+1CD Flashbang Grenades", "Wealth 1"], description=None)

ch(name="Children of Atom Handler", lvl=6, type=2, keywords=["Human"], xp=90, family=COA,
   special=[5, 6, 6, 9, 6, 7, 6],
   skills={"barter": 1, "energyWeapons": 3, "medicine": 3, "repair": 1, "sneak": 1, "speech": 5, "survival": 4}, tags=[],
   health=18, initiative=15, defense=1, carry=200, melee_bonus=None, luck=3,
   phys=1, enrg=1, rads=5, pois=0, loc=ARM1,
   attacks=[GAMMA(9)],
   abilities=[ab("Rad Resistant", "The Child of Atom can survive moderately high radioactivity for prolonged periods. It has Radiation DR 5."),
              ab("Gigapede Whisperer", "When the handler takes the Rally action using CHA + Speech to generate AP for the GM's pool, they can also communicate with the gigapede using American Sign Language. The handler can give the gigapede a direct order, which it obeys on its next turn.")],
   items=["Tough Clothing", "Gamma Gun", "2d20 Gamma Rounds", "Wealth 1"], description=None)

ch(name="Brother Lucius", lvl=8, type=2, keywords=["Human"], xp=120, family=COA,
   special=[5, 8, 7, 6, 6, 8, 6],
   skills={"energyWeapons": 3, "explosives": 2, "lockpick": 1, "medicine": 1, "meleeWeapons": 1, "repair": 2, "sneak": 4, "speech": 2, "survival": 4}, tags=[],
   health=21, initiative=18, defense=1, carry=200, melee_bonus=None, luck=3,
   phys=1, enrg=1, rads=IMM, pois=0, loc=ARM1,
   attacks=[GAMMA(11), MACHETE(6, 3)],
   abilities=[imm_rad("Brother Lucius"),
              ab("Moving Target", "Brother Lucius is adept at navigating through the Wasteland. When he takes the Sprint action, his defense increases by +1 until the start of his next turn.")],
   items=["Tough Clothing", "Gamma Gun", "2d20 Gamma Rounds", "Pip-Boy", "Holotape", "Stimpaks x3", "BlamCo Brand Mac and Cheese", "Wealth 1"], description=None)

# --- creatures ------------------------------------------------------------
cr(name="Yao Guai", lvl=14, keywords=["Mutated", "Mammal"], xp=102,
   body=9, mind=6, melee=5, guns=None, other=4, health=46, initiative=15, defense=1,
   phys=2, enrg=1, rads=IMM, pois=2,
   attacks=[atk("Claws", "Body", "Melee", 14, 9, "Physical", ["Vicious"]),
            atk("Bite", "Body", "Melee", 14, 10, "Physical", ["Piercing 1"])],
   abilities=[imm_rad("The yao guai"),
              ab("Aggressive", "When the yao guai enters a scene, immediately generate 1 AP for the GM or group pool, depending on whose side it is on."),
              ab("Big", "The yao guai towers over most other characters. It receives an additional 1HP per level. Additionally, it only suffers a Critical Hit if an attack inflicts 7+ damage (after damage resistance) in a single hit, rather than the usual 5+.")],
   butcher="Butchering the yao guai's corpse requires an END + Survival test with a difficulty of 1. A success yields 2CD portions of yao guai meat. If the test results in at least one Effect, butchery also produces 2CD Common Materials.",
   description=None)

cr(name="Radiod Freak", lvl=7, type=2, keywords=["Mutated", "Feline"], xp=104,
   body=8, mind=6, melee=3, guns=None, other=3, health=30, initiative=14, defense=1,
   phys=4, enrg=2, rads=IMM, pois=2, dr_note="Phys. DR: 4 (Arms, Legs, Torso), 2 (Head).",
   attacks=[atk("Forked Tongue", "Body", "Melee", 7, 6, "Physical", ["Stun"], rng="C", note="the target must make an END + Athletics test with a difficulty of 2 or be knocked prone"),
            atk("Claws", "Body", "Melee", 11, 4, "Physical", ["Piercing 1"], note="or 8CD Piercing Physical damage against prone targets"),
            atk("Bite", "Body", "Melee", 11, 7, "Physical", ["Vicious"])],
   abilities=[ab("Immunities", "The brahmin is immune to Radiation damage and its effects."),
              ab("Mutant Rage", "The first time each round the radiod freak takes damage, it can immediately make an attack as a free action."),
              ab("Juggernaut", "The first time each round that the radiod freak misses with an attack, it immediately makes a different attack as a free action without increasing the test's difficulty. Additionally, it only suffers a Critical Hit if an attack inflicts 7+ damage (after damage resistance) in a single hit, rather than the usual 5+."),
              ab("Low Light Hunter", "The radiod freak's vision is vulnerable to light but particularly keen in the dark. In dark areas, reduce the difficulty of its tests by 1 (to a minimum of 1). In a brightly lit area—or if a character uses a minor action to shine light at its eyes—increase the difficulty of its tests by 1 instead.")],
   butcher="Butchering the radiod freak's corpse requires an END + Survival test with a difficulty of 1. A success yields 2CD portions of radiod freak meat (comparable to mirelurk meat). If the test results in at least one Effect, butchery also produces 2CD Rare Materials.",
   description=None)

cr(name="Protectron Deputy D3N-Z3L", lvl=8, type=2, keywords=["Robot"], xp=120,
   body=6, mind=8, melee=3, guns=4, other=3, health=28, initiative=14, defense=1,
   phys=4, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Claws", "Body", "Melee", 9, 3, "Physical"),
            atk("Arm Lasers", "Body", "Guns", 10, 3, "Energy", ["Burst", "Piercing 1"], rng="C", rate=4),
            atk("Tear Gas Launcher", "Body", "Guns", 10, 4, "Poison", ["Persistent", "Stun", "Spread"], ["Blast", "Inaccurate"], "M")],
   abilities=[ab("Immunities", "Protectron Deputy D3N-Z3L is a robot. It is immune to Poison and Radiation damage and their effects, plus the effects from disease, starvation, suffocation, and thirst."),
              ab("Arm Lasers", "If one of the Protectron's arms suffers an injury, the Fire Rate of its Arm Lasers decreases by 2."),
              ab("Cease and Desist", "Once per combat, the Protectron can activate its anti-riot subroutine. He attacks with his Tear Gas Launcher, and then with his Improved Arm Lasers, without spending AP or increasing the test's difficulty. Add CD equal to the Arm Laser's current Fire Rate to the damage.")],
   salvage="Scavengers can salvage from Protectron D3N-Z3L with a successful INT + Survival test with a difficulty of 1. A success yields 2CD units of uncommon materials with +1CD per AP spent, and each Effect yields 1 Rare Material. Tear Gas Launcher, 1+5CD tear gas canisters.",
   description=None)

cr(name="Frost Feral Ghoul", lvl=6, rank="Minion Creature", keywords=["Mutated", "Human"], xp=15, family=GH,
   body=6, mind=5, melee=3, guns=0, other=2, health=1, initiative=11, defense=1,
   phys=2, enrg=2, rads=IMM, pois=IMM,
   attacks=[atk("Frozen Claws", "Body", "Melee", 9, 3, "Physical", ["Piercing 1"], note="the target's Defense is reduced by 1 (to a minimum of 0) until the start of their next turn. If you spend 1 AP after this attack hits, add the Stun effect")],
   abilities=[ab("Immunities", "The ghoul is immune to Poison and Radiation damage and their effects. Also, they are immune to all diseases."),
              ab("Frozen Feral", "Due to its severely frozen joints, the ghoul only moves one zone when it takes the Sprint action. Because of its unintelligent nature, it cannot communicate or be influenced by Speech tests. Driven by feral instinct, the ghoul moves towards and attacks the nearest enemy, bright light, or loud noise."),
              ab("Play Dead", "The ghoul often lies inert, waiting to ambush unsuspecting passers-by. A character must succeed on a PER + Survival test with a difficulty of 2 to spot a ghoul playing dead.")],
   description=None)

cr(name="Children of Atom Protectron", lvl=9, rank="Minion Creature", keywords=["Robot"], xp=22, family=COA,
   body=7, mind=6, melee=4, guns=4, other=2, health=1, initiative=13, defense=1,
   phys=4, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Arm Lasers", "Body", "Guns", 11, 5, "Energy", ["Piercing 1"], rng="C"),
            atk("Crush, Kill, Destroy", "Body", "Melee", 11, 5, "Physical", ["Burst"])],
   abilities=[ROBOT_DIS("The Protectron"),
              ab("Final Glorious Division", "When the Protectron is defeated, it explodes, showering the nearby area with its fusion core's radiation. All creatures within Reach range take 5 Radiation damage.")],
   description=None)

cr(name="Gigapede", lvl=18, type=3, rank="Legendary Character", keywords=["Mutated", "Centipede"], xp=390,
   body=12, mind=9, melee=3, guns=None, other=2, health=90, initiative=21, defense=1,
   phys=7, enrg=5, rads=IMM, pois=IMM, dr_note="Phys. DR: 7 (Arms, Legs, Torso), 5 (Head). Energy DR: 5 (Arms, Legs, Torso), 3 (Head).",
   attacks=[atk("Mandibles", "Body", "Melee", 15, 10, "Physical", ["Piercing 1"], ["Debilitating"]),
            atk("Caustic Radio-Spittle", "Body", "Melee", 14, 6, "Poison", ["Radioactive", "Burst"], rng="M")],
   abilities=[imm_both("The gigapede"), MONSTROUS("the gigapede"),
              ab("Toss", "When the gigapede hits a creature with its mandibles, you can spend 2 AP to throw them up to Medium range away from the gigapede, inflicting 3CD Stun Physical damage."),
              ab("Burrow", "The gigapede can tunnel under the ground to strike at attackers. Burrowing into the ground takes a major action, and while burrowing, the gigapede is not visible and cannot be targeted by attacks. It burrows two zones as a major action, moving underneath existing zones. When the gigapede emerges from the ground with a minor action, it inflicts +2CD on all attacks until the end of its turn.")],
   butcher="Butchering the gigapede's corpse requires an END + Survival test with a difficulty of 1. A success yields 4CD portions of gigapede meat (comparable to Queen Mirelurk meat). If the test results in at least one Effect, butchery also produces 4+4CD Uncommon Materials and 2+2CD Rare Materials.",
   description=None)

cr(name="Children of Atom Sentry Bot", lvl=15, type=2, keywords=["Robot"], xp=219, family=COA,
   body=12, mind=6, melee=3, guns=3, other=3, health=52, initiative=18, defense=1,
   phys=6, enrg=5, rads=IMM, pois=IMM,
   attacks=[atk("Atomic Chain Gun", "Body", "Guns", 15, 8, "Physical", ["Piercing 1", "Radioactive", "Burst"], rng="M"),
            atk("Unarmed", "Body", "Melee", 15, 8, "Physical", ["Vicious"]),
            atk("Self-Destruct", "Body", "Melee", 15, 12, "Physical", qualities=["Blast"], rng="R")],
   abilities=[ROBOT_DIS("The Sentry Bot"),
              ab("Keen Sense", "The Sentry Bot can attempt to detect creatures or objects within by reducing the difficulty of PER tests by 1 (to a minimum of 1)."),
              ab("Aggressive", "When the Sentry Bot enters a scene, it generates 1 AP for the group pool or GM—depending on the bot's current loyalty."),
              ab("No Place Like Robot Heaven", "The Sentry Bot's reprogramming by the Children of Atom makes it resilient to hacking. Attempts to hack or reprogram it require an INT + Science test with a difficulty of 4."),
              ab("Self-Destruct", "If both the Sentry Bot's arms are injured—or if it is reduced to 26 HP or fewer—it moves to the nearest enemy and uses its major action to self-destruct on its next turn. The attack is centered on itself and destroys the Sentry Bot.")],
   salvage="Scavengers can salvage from a destroyed Sentry Bot by making an INT + Science test with a difficulty of 1. A success yields a fusion core and 3CD units of Rare Materials.",
   description=None)

cr(name="Sister Dawn", lvl=36, type=3, keywords=["Mutated", "Human"], xp=768, family=GH,
   body=12, mind=12, melee=4, guns=None, other=4, health=144, initiative=24, defense=1,
   phys=10, enrg=10, rads=IMM, pois=IMM,
   attacks=[atk("Unarmed", "Body", "Melee", 16, 12, "Physical", ["Breaking", "Radioactive"]),
            atk("Radioactive Bile Spray", "Body", "Other", 16, 8, "Poison", ["Burst", "Vicious", "Radioactive"], rng="C"),
            atk("Debris Throw", "Body", "Guns", 12, 9, "Physical", ["Stun", "Vicious"], ["Thrown"], "M")],
   abilities=[imm_both("Sister Dawn"),
              ab("Powerful Glowing One", "Sister Dawn regains 1HP for every point of Radiation damage inflicted upon her. Creatures that begin their turn within Reach of her suffer 4CD Radiation damage."),
              MONSTROUS("Sister Dawn", "she"), ab("Radiation Pulse", "Once per combat, Sister Dawn may spend a major action to unleash a radiation pulse, inflicting 10CD Radiation damage to anyone within Close range. Any defeated ghoul within range is restored to 1 HP and immediately returns to the fight."),
              ab("Spawn Glowing Ones", "Whenever Sister Dawn's torso is hit with an attack that adds the Piercing effect, the GM can spend 2 AP to add a glowing one that claws its way out from the wound. It joins combat during the next round."),
              ab("Weak Underbelly", "Sister Dawn's belly is soft and vulnerable. Attacks that hit her torso ignore her Physical and Energy DR.")],
   junk="2CD Junk items", description=None)

cr(name="Glowing One", lvl=9, keywords=["Mutated", "Human"], xp=67, family=GH,
   body=8, mind=5, melee=5, guns=None, other=3, health=17, initiative=13, defense=1,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=[atk("Unarmed", "Body", "Melee", 13, 7, "Physical", ["Radioactive"])],
   abilities=[ab("Immunities", "A glowing one is immune to Poison and Radiation damage and their effects."),
              ab("Glowing Ghoul", "A glowing one literally glows with radiation. It regains 1 HP for every 3 points of Radiation damage inflicted upon it. Creatures that begin their turn within Reach of it are inflicted with 2CD Radiation damage."),
              RADIATION_PULSE("a glowing one", 5)],
   junk="2CD Junk items", description=None)
