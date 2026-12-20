# Starter Set NPCs (sourcebook 8, 0043). The Raider, Dog, Feral Ghoul,
# Mirelurk Hatchling and Super Mutant reprint the core blocks and aren't added.
from core_creatures import IMM, atk, ab, imm_rad, imm_poi, big, aquatic, weak_point
from core_robots_mutants import robot, imm_dis, imm_fear
from core_factions import L, RAIDERS

C = []
def cr(**k): C.append(k)
P = []
def ch(**k): P.append(k)
def ua(tn, d=2): return atk("Unarmed Strike", "STR", "Unarmed", tn, d, "Physical")
def robot_abs(n): return [robot(n), imm_poi(n), imm_rad(n), imm_dis(n)]
HANDY = lambda n: ab("Mister Handy", f"The {n} has 360° vision, and improved sensory systems that can detect smells, chemicals, and radiation, reducing the difficulty of PER tests that rely on sight and smell by 1. It moves through jet propulsion, hovering above the ground, unaffected by difficult terrain or obstacles.")
def handy_salvage(n, ammo=""): return f"Scavengers can salvage from a destroyed {n} with a successful INT + Science test with a difficulty of 1. This yields 2d20 flamer fuel,{ammo} 2CD units of common materials with +1CD per AP spent, and each Effect yields 1 uncommon material."
FLAMER = lambda tn: atk("Flamer", "PER", "Energy Weapons", tn, 3, "Energy", ["Persistent"], rng="C", rate=1)
THIRD_GEN = ab("Third-Generation Synth", "These synths can pass as human, and any attempt to inspect them reveals them to be human. Third-Generation Synths can only be identified after death by the recovery of their Synth Component. A Third-Generation Synth posing as a known figure gains a bonus 2d20 to any rolls relating to impersonating the individual, including recalling knowledge and expressing their mannerisms.")

ch(name="Rad Rocky", lvl=2, type=2, keywords=["Human", "Raider"], xp=34, family="Raiders", family_text=RAIDERS,
   special=[7, 6, 7, 5, 6, 7, 5],
   skills={"explosives": 2, "medicine": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 2, "sneak": 1, "survival": 1, "throwing": 1, "unarmed": 2},
   tags=["Explosives", "Melee Weapons", "Small Guns"],
   health=14, initiative=15, defense=1, carry=220, melee_bonus=1, luck=3,
   phys=1, enrg=1, rads=0, pois=0, loc=L((0, 0), (1, 1), (1, 1), (0, 0)),
   attacks=[ua(9, 3), atk("Tire Iron", "STR", "Melee Weapons", 9, 3, "Physical"),
            atk("Sharpshooter's Pipe Revolver", "AGI", "Small Guns", 8, 3, "Physical", ["Piercing 1"], ["Close Quarters", "Unreliable"], "C", 1)],
   abilities=[ab("Let Rip", "Once per combat, the Rad Rocky may 'let rip' with a volley from his Pipe Gun. This adds the weapon's Fire Rate of 1 to the weapon's damage for a single attack (for 5CD total)."),
              ab("Turn and Run", "If Rad Rocky is the only remaining enemy, he will attempt to flee the battle.")],
   items=["Road Leathers", "Sharpshooter's Pipe Revolver (Sharpshooter's Grip mod)", "Tire Iron", "Wealth 1"], description=None)

ch(name="Doctor Rast", lvl=4, type=2, keywords=["Synth"], xp=62,
   special=[6, 8, 6, 6, 8, 7, 5],
   skills={"energyWeapons": 3, "lockpick": 2, "medicine": 4, "science": 2, "smallGuns": 2, "sneak": 1, "speech": 3},
   tags=["Energy Weapons", "Medicine", "Speech"],
   health=15, initiative=17, defense=1, carry=200, melee_bonus=None, luck=3,
   phys=3, enrg=3, rads=IMM, pois=IMM, dr_note="Phys. and Energy DR 3 come from his Ballistic Weave Lab Coat.",
   attacks=[ua(6), atk("Boosted Focused Institute Laser Rifle", "PER", "Energy Weapons", 11, 4, "Energy", ["Burst"], ["Concealed", "Two-Handed"], "M", 2)],
   abilities=[ab("Robot", "Doctor Rast is a robot. He is immune to the effects of starvation, thirst, suffocation. They are also immune to Poison and Radiation damage. However, machines cannot use food and drink or other consumables, they do not heal naturally, and the Medicine skill cannot be used to heal them: damage to them must be repaired (p.31)."),
              ab("Advanced Synth", "Doctor Rast appears human, and any attempt to inspect him reveals him as human. Rast can only be identified after death by the recovery of his Synth Component. Rast's Synth nature has also increased his STR, PER, and INT, and increased his DR."),
              ab("Let Rip", "Once per combat, Doctor Rast may 'let rip' with a volley from his Boosted Focused Institute Laser Rifle. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 6CD total) and allows him to use the Burst damage effect without spending ammo."),
              ab("Stimpak Supply", "Rast has enough Stimpaks to provide them to the PCs throughout the adventure, and he knows how to make more during downtime. He cannot run out of Stimpaks during the adventure. If he is killed, he will have 2+1CD Stimpaks remaining on his person."),
              ab("Hidden Armament", "Rast carries a specially modified collapsible Institute laser rifle, designed to provide a hidden weapon for infiltrators. His weapon has the Concealed quality.")],
   options=[ab("Printed variant", "A second copy of Doctor Rast lists different skills: Energy Weapons 3, Medicine 4, Melee Weapons 3, Repair 1, Small Guns 1, Speech 1, with Energy Weapons, Medicine and Melee Weapons tagged.")],
   items=["Boosted Focused Institute Laser Pistol (with Boosted Capacitor and Beam Focuser)", "Lab Coat with Ballistic Weave", "Synth Component", "a large supply of Stimpaks", "Wealth 4"], description=None)

ch(name="Mister Gutsy", lvl=7, type=2, keywords=["Robot"], xp=104, family="Mister Handy",
   special=[6, 8, 6, 6, 8, 7, 5],
   skills={"energyWeapons": 4, "meleeWeapons": 3, "repair": 1, "smallGuns": 4, "speech": 1},
   tags=["Energy Weapons", "Melee Weapons", "Small Guns"],
   health=18, initiative=17, defense=1, carry=150, melee_bonus=None, luck=3,
   phys=2, enrg=2, rads=IMM, pois=IMM,
   attacks=[atk("Pincer", "STR", "Melee Weapons", 9, 4, "Physical", rng="C"),
            atk("10mm Auto Pistol", "AGI", "Small Guns", 11, 5, "Physical", ["Burst"], ["Close Quarters", "Reliable"], "C", 4),
            FLAMER(12)],
   abilities=robot_abs("Mister Gutsy") + [HANDY("Mister Gutsy"),
              ab("Mister Gutsy", "These robots are built for warfare. Attacks from a Mister Gutsy gain 1CD damage and have Mister Gutsy Plating as standard armor. Additionally, if a character attempts a speech test to question, reason with, or give the Mister Gutsy orders the difficulty of the test increases by 2 if the character is not in military uniform.")],
   salvage=handy_salvage("Mister Gutsy", " 2d20 10mm ammunition,"), description=None)

ch(name="Miss Nanny Clara", lvl=6, type=2, keywords=["Robot"], xp=90, family="Mister Handy",
   special=[6, 7, 5, 5, 7, 6, 4],
   skills={"energyWeapons": 3, "medicine": 4, "meleeWeapons": 3, "repair": 1, "smallGuns": 1, "speech": 1},
   tags=["Energy Weapons", "Medicine", "Melee Weapons"],
   health=15, initiative=15, defense=1, carry=150, melee_bonus=None, luck=2,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=[atk("Pincer", "STR", "Melee Weapons", 9, 3, "Physical", rng="C"),
            atk("Buzzsaw", "STR", "Melee Weapons", 9, 3, "Physical", ["Piercing 1"], rng="C"),
            FLAMER(10)],
   abilities=robot_abs("Miss Nanny") + [ab("Miss Nanny", "The Miss Nanny has 360° vision, and improved sensory systems that can detect smells, chemicals, and radiation, reducing the difficulty of PER tests that rely on sight and smell by 1. It moves through jet propulsion, hovering above the ground, unaffected by difficult terrain or obstacles.")],
   salvage=handy_salvage("Miss Nanny"), description=None)

ch(name="Diamond City Security", lvl=6, type=1, keywords=["Human"], xp=45,
   special=[6, 7, 6, 5, 4, 6, 4],
   skills={"athletics": 1, "bigGuns": 1, "energyWeapons": 2, "medicine": 1, "meleeWeapons": 3, "smallGuns": 3, "speech": 2, "survival": 1, "unarmed": 2},
   tags=["Melee Weapons", "Small Guns", "Speech"],
   health=12, initiative=13, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=2, enrg=2, rads=0, pois=0, loc=L((1, 1), (2, 2), (2, 1), (0, 0)),
   attacks=[ua(8), atk("Baseball Bat", "STR", "Melee Weapons", 9, 4, "Physical", qualities=["Two-Handed"]),
            atk("Auto Pipe Rifle", "AGI", "Small Guns", 9, 2, "Physical", ["Burst"], ["Two-Handed", "Unreliable"], "M", 4)],
   abilities=[ab("Let Rip", "Once per combat, the Diamond City Guard may 'let rip' with a volley from their Auto Pipe Rifle. This adds the weapon's Fire Rate of 4 to the weapon's damage for a single attack (for 6CD total) and allows them to use the Burst damage effect without spending ammo.")],
   items=["Casual Clothing", "DC Guard Helmet", "DC Guard Pads", "DC Guard Arms x2", "Baseball Bat", "Auto Pipe Rifle (Pipe Gun with Automatic Receiver, Long Barrel, and Standard Stock)", "2x Stimpaks", "Wealth 2"], description=None)

ch(name="Commonwealth Merchant", lvl=4, type=2, keywords=["Human"], xp=62,
   special=[5, 6, 6, 9, 8, 5, 5],
   skills={"barter": 4, "lockpick": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 3, "speech": 2, "survival": 1, "unarmed": 2},
   tags=["Barter", "Small Guns", "Speech"],
   health=15, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=2, rads=0, pois=0, loc=L((0, 0), (1, 2), (1, 2), (1, 2)),
   attacks=[ua(7), atk("10mm Auto Pistol", "AGI", "Small Guns", 8, 3, "Physical", ["Burst"], ["Close Quarters", "Inaccurate"], "C", 4)],
   abilities=[ab("Let Rip", "Once per combat, the Merchant may 'let rip' with a volley from their 10mm Auto Pistol. This adds the weapon's Fire Rate of 4 to the weapon's damage for a single attack (for 7CD total) and allows them to use the Burst damage effect without spending ammo."),
              ab("Master Trader", "When making an opposed test with Barter, the merchant generates one automatic success in addition to any they roll."),
              ab("Shopkeep", "The merchant is running a shop. They have 6d20 caps on their person for trade. The GM determines the goods available.")],
   caps="6d20", items=["Drifter Outfit", "10mm Auto Pistol", "Wealth 6"], description=None)

cr(name="Synth Replica", lvl=4, keywords=["Robotic", "Synth"], xp=31, family="Synths",
   body=6, mind=5, melee=2, guns=2, other=2, health=10, initiative=11, defense=1,
   phys=2, enrg=3, rads=IMM, pois=IMM, dr_note="Head, Legs, Arms: 2 Phys. DR, 3 Energy DR. Torso: 1 Phys. DR, 2 Energy DR.",
   attacks=[atk("Auto Pipe Gun", "Body", "Small Guns", 8, 2, "Physical", ["Burst"], ["Two-Handed", "Unreliable"], "M", 4),
            atk("Shock Baton", "Body", "Melee Weapons", 8, 5, "Energy", rng="C")],
   abilities=[ab("Robot", "The synth is a robot. They are immune to the effects of starvation, thirst, suffocation. They are also immune to Poison and Radiation damage. However, machines cannot use food and drink or other consumables, they do not heal naturally, and the Medicine skill cannot be used to heal them: damage to them must be repaired (p.31)."),
              imm_fear("synth"), imm_dis("synth"), THIRD_GEN],
   items=["Auto Pipe Rifle", "Shock Baton", "3d20 Fusion Cells", "Synth Component"], description=None)

cr(name="Mirelurk Queen, Wounded", lvl=9, type=2, keywords=["Mutated", "Crustacean"], xp=67, family="Mirelurks",
   body=12, mind=6, melee=3, guns=None, other=3, health=28, initiative=18, defense=1, defense_note="2 if aiming at the face",
   phys=5, enrg=3, rads=IMM, pois=9, dr_note="Phys. DR: 5 (Torso, Legs, Arms), 2 (Face).",
   attacks=[atk("Pincers", "Body", "Melee", 15, 7, "Physical", ["Vicious"]),
            atk("Acid Spray", "Body", "Melee", 15, 5, "Radiation", ["Piercing 1"])],
   abilities=[ab("Hatchling Spawn", "Once per round the GM may spend 4 AP as a major action to spawn a group of 4 mirelurk hatchlings. If this action is taken, the mirelurk queen may not make an attack as a major action in the same round."),
              imm_rad("mirelurk queen"), imm_fear("mirelurk queen"), weak_point("mirelurk queen"), aquatic("mirelurk queen"), big("mirelurk queen")],
   options=[ab("Wounded", "The queen's HP is printed 28/50: she starts the encounter at 28 HP out of a maximum of 50.")],
   inventory=[ab("Scavenging", "Upon the mirelurk queen's death the players can find several items and caps among its body and lair. Roll 4d20 for the number of caps that can be found. Roll 4CD to determine the number of junk items found. The lair or body may also contain up to three weapons, and 3d20 rounds of ammunition appropriate to the weapons found, at the GM's discretion.")],
   caps="4d20",
   butcher="Scavengers can butcher a dead mirelurk queen with a successful END + Survival test with a difficulty of 0. This yields 5 portions of queen mirelurk meat.",
   description=None)
