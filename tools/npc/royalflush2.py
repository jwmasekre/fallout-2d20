# Royal Flush questbook NPCs part 2 (sourcebook 7, 0042). Assaultron and
# Laser Turret 3-Shot reprint the core blocks (the turret prints Guns 8) and
# aren't added again.
from core_creatures import IMM, atk, ab, little
from core_factions import L
from royalflush import ua, PRISTINE

C = []
def cr(**k): C.append(k)
P = []
def ch(**k): P.append(k)
GR, FI = "Grinners", "Fiends"
def let_rip(who, gun, rate, total, extra=""): return ab("Let Rip", f"Once per combat, {who} may 'let rip' with a volley from their {gun}. This adds the weapon's Fire Rate of {rate} to the weapon's damage for a single attack (for {total}CD total){extra}.")
GRIN = ab("Rictus Grin", "Grinners enjoy killing up close and personal. When they make an attack against an enemy within Close range, they may re-roll one d20 without spending Luck.")
FIEND_DR = L((3, 2), (2, 2), (2, 2), (2, 2))
ROBOT = lambda who: ab("Robot", f"{who} is a Robot and cannot use food, drink, or other consumables. It cannot heal naturally, and the Medicine skill has no effect on it. Instead, it must be repaired.")
YAO_IMM = lambda who: ab("Immune (Radiation)", f"{who} cannot suffer damage or effects from its listed immunities.")

ch(name="Grinner Raider", lvl=5, type=1, keywords=["Human", "Raider"], xp=38, family=GR,
   special=[7, 5, 6, 4, 5, 7, 4],
   skills={"lockpick": 1, "medicine": 1, "meleeWeapons": 3, "science": 1, "smallGuns": 3, "survival": 1, "unarmed": 2}, tags=["Melee Weapons", "Small Guns"],
   health=11, initiative=12, defense=1, carry=220, melee_bonus=1, luck=None,
   phys=2, enrg=2, rads=1, pois=0, loc=L((2, 0, 0), (2, 2, 1), (1, 1, 1), (1, 1, 1)),
   attacks=[ua(9, 3), atk("Submachine Gun", "AGI", "Small Guns", 10, 3, "Physical", ["Burst"], ["Inaccurate", "Two-Handed"], "C", 3),
            atk("Tire Iron", "STR", "Melee Weapons", 10, 4, "Physical")],
   abilities=[let_rip("a Grinner", "submachine gun", 3, 6, " and allows use of the Burst quality without spending ammo"), GRIN],
   items=["Submachine gun", "8+4CD .45 rounds", "switchblade", "Tough clothing", "Sturdy Raider Chest Piece", "Army Helmet", "Wealth 1"],
   description="The ordinary rank-and-file of the Grinners are tougher and better-armed than the majority of wasteland Raiders. They've also picked up a few tricks for cracking into secure locations, as that's where the best loot is")

ch(name="Grinner Veteran", lvl=7, type=2, keywords=["Human", "Raider"], xp=120, family=GR,
   special=[7, 7, 7, 7, 6, 7, 5],
   skills={"athletics": 2, "explosives": 1, "medicine": 1, "meleeWeapons": 4, "smallGuns": 4, "sneak": 1, "speech": 2, "survival": 3, "unarmed": 2}, tags=["Melee Weapons", "Small Guns", "Survival"],
   health=21, initiative=17, defense=1, carry=220, melee_bonus=1, luck=None,
   phys=3, enrg=3, rads=1, pois=0, loc=L((2, 0, 0), (3, 3, 1), (1, 1, 1), (1, 1, 1)),
   attacks=[ua(9, 3), atk("Combat Rifle", "AGI", "Small Guns", 11, 5, "Physical", qualities=["Two-Handed"], rng="M", rate=2),
            atk("Machete", "STR", "Melee Weapons", 11, 4, "Physical", ["Piercing 1"]),
            atk("Frag Grenade", "PER", "Explosives", 8, 6, "Physical", qualities=["Blast", "Thrown"], rng="M")],
   abilities=[let_rip("a Grinner Veteran", "Combat Rifle", 2, 7), GRIN,
              ab("Violent Orders", "Grinner Veterans hold their positions through violence rather than respect, issuing orders through thrown rocks, barely missed shots, and other means. As a minor action, a Grinner Veteran may deal 2CD Physical damage to a Raider of a lower level within Medium range to order that Raider to make a minor action. Alternatively, they may spend a major action and deal 3CD physical damage to order that Raider to make a major action instead.")],
   items=["Combat Rifle", "10+6CD .45 rounds", "Machete", "Frag Grenade", "Tough clothing", "Heavy Raider Chest Piece", "Army Helmet", "Wealth 2"],
   description="Rictus's veterans have served with him for several years and match some of his militaristic countenance. Armed according to their station, Veterans issue orders from the front, as eager for blood as they are for victory.")

ch(name="Border Patrol Guard", lvl=6, type=1, keywords=["Human"], xp=45,
   special=[6, 6, 6, 5, 4, 7, 4],
   skills={"athletics": 2, "lockpick": 1, "meleeWeapons": 2, "repair": 2, "smallGuns": 3, "speech": 1, "survival": 3}, tags=["Small Guns", "Survival"],
   health=12, initiative=13, defense=1, carry=200, melee_bonus=0, luck=0,
   phys=2, enrg=2, rads=0, pois=0, loc=L((0, 0), (2, 2), (1, 2), (2, 2)),
   attacks=[ua(6), atk("Pristine Combat Knife", "STR", "Melee Weapons", 8, 3, "Physical", ["Piercing 1"], ["Reliable"]),
            atk("Submachine Gun", "AGI", "Small Guns", 10, 3, "Physical", qualities=["Inaccurate", "Two-Handed", "Reliable"], rng="C", rate=3)],
   abilities=[let_rip("the Border Patrol Guard", "Submachine Gun", 3, 6, " and allows them to use the weapons Burst quality without expending ammunition")],
   options=[PRISTINE],
   items=["Pristine Submachine Gun", ".45 Ammunition 8+4CD", "Pristine Combat Knife", "Combat Armor (Torso, Arms, Legs)", "MarCo keys", "Wealth 2"], description=None)

ch(name="Cho Dae", lvl=10, type=2, keywords=["Human"], xp=148,
   special=[5, 8, 6, 10, 8, 5, 5],
   skills={"barter": 4, "energyWeapons": 3, "explosives": 4, "repair": 1, "smallGuns": 3, "speech": 4, "survival": 3, "unarmed": 2}, tags=["Barter", "Speech", "Survival"],
   health=21, initiative=18, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=1, pois=0, loc=L((0, 0, 0), (1, 1, 1), (1, 1, 1), (1, 1, 1)),
   attacks=[ua(7), atk("Cho Dae's Plasma Pistol", "PER", "Energy Weapons", 11, 6, "Physical/Energy", ["Vicious"], rng="M", rate=2),
            atk("Nuka-Grenade", None, None, 12, 9, "Energy", ["Breaking", "Radioactive", "Vicious"], ["Blast", "Thrown"], "M")],
   abilities=[ab("Let Rip", "Once per combat, Cho Dae may 'let rip' with a volley from his Plasma Pistol. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for a total of 8CD)."),
              ab("Master Trader, Smooth Talker", "When Cho Dae makes an opposed test with Barter or Speech, he generates one automatic success in addition to any rolled.")],
   items=["Cho Dae's Plasma Pistol (Photon Agitator, Automatic Barrel)", "Nuka-Grenade", "Heavy Coat", "Formal Hat", "Grape Mentats", "Stimpak", "Wealth 6"], description=None)

ch(name="NCR Trooper", lvl=7, type=1, keywords=["Human"], xp=52, family="NCR",
   special=[5, 6, 5, 5, 6, 7, 4],
   skills={"athletics": 2, "bigGuns": 2, "medicine": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 3, "sneak": 1, "speech": 1, "survival": 2, "throwing": 1, "unarmed": 1}, tags=["Athletics", "Small Guns"],
   health=12, initiative=13, defense=1, carry=None, melee_bonus=None, luck=None,
   phys=2, enrg=2, rads=0, pois=0, loc=L((2, 2), (2, 2), (0, 1), (0, 1)),
   attacks=[ua(6), atk("Gun Bash", "STR", "Melee Weapons", 7, 3, "Physical", ["Stun"], ["Two-Handed"]),
            atk("Combat Knife", "STR", "Melee Weapons", 7, 3, "Physical", ["Piercing 1"]),
            atk("10mm Pistol", "AGI", "Small Guns", 10, 4, "Physical", qualities=["Close Quarters", "Reliable"], rng="C", rate=2),
            atk("Combat Rifle", "AGI", "Small Guns", 10, 5, "Physical", qualities=["Two-Handed"], rng="M", rate=2)],
   abilities=[let_rip("the NCR Trooper", "Combat Rifle", 2, 7)],
   items=["Military Fatigues", "Combat Armor (Helmet, Chestpiece)", "10mm Pistol", "Combat Rifle", "Combat Knife", "Wealth 2"], description=None)

ch(name="Fiend Raider", lvl=8, type=1, keywords=["Human", "Raider"], xp=60, family=FI,
   special=[7, 6, 6, 5, 4, 6, 5],
   skills={"athletics": 2, "medicine": 1, "meleeWeapons": 4, "smallGuns": 3, "survival": 3, "throwing": 1, "unarmed": 2}, tags=["Melee Weapons", "Survival"],
   health=14, initiative=12, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=2, enrg=2, rads=0, pois=0, loc=FIEND_DR,
   attacks=[ua(9, 3), atk("Spiked Lead Pipe", "STR", "Melee Weapons", 11, 5, "Physical", ["Piercing 1"]),
            atk("Double-Barrelled Shotgun", "AGI", "Small Guns", 9, 5, "Physical", ["Spread", "Vicious"], rng="M", rate=0)],
   abilities=[ab("Buff-Up!", "Once per combat, the Fiend Raider may take a dose of Buffout. For the rest of the Scene, they may re-roll 1d20 on all STR and END tests, they also increase their Max HP by +3.")],
   items=["Double-Barrelled Shotgun", "6+4CD Shotgun Shells", "Spiked Lead Pipe", "Fiend Totem", "Spike Armor", "Buffout"], description=None)

ch(name="GutSplayer", lvl=8, type=2, keywords=["Human", "Raider"], xp=120, family=FI,
   special=[9, 6, 8, 6, 6, 7, 5],
   skills={"athletics": 2, "barter": 2, "medicine": 1, "meleeWeapons": 5, "smallGuns": 4, "survival": 3, "throwing": 1, "unarmed": 2}, tags=["Melee Weapons", "Small Guns", "Survival"],
   health=21, initiative=15, defense=1, carry=240, melee_bonus=None, luck=3,
   phys=2, enrg=2, rads=0, pois=0, loc=FIEND_DR,
   attacks=[ua(9, 3), atk("The Splayer", "STR", "Melee Weapons", 14, 6, "Physical", ["Vicious"]),
            atk("Hair-Trigger 10mm Pistol", "AGI", "Small Guns", 11, 4, "Physical", qualities=["Close Quarters", "Reliable"], rng="C", rate=3)],
   abilities=[ab("Let Rip", "Once per combat, GutSplayer may 'Let Rip' with his Hair-Trigger 10mm Pistol, adding the weapons Fire Rate to his damage, for a total of 7CD.")],
   options=[ab("The Splayer", "Melee Weapon, 5CD, Vicious, Persistent, Physical, Debilitating, 9 wgt, 75 caps, rarity 2. The Splayer is a Ripper with the Extended modification, GutSplayer has further modified the chain to include several chunks of awkwardly shaped metal that help it leave excessively painful wounds—giving the weapon the Debilitating quality."),
            ab("Fiend Totem", "Headgear: Physical DR 1, Head, 2 wgt, 15 caps, rarity 3. A Fiend Totem is little more than a war-painted skull strapped to the top of a helmet, a simple statement of intent to those who look at it. A Fiend Totem can be attached to any other helmet by a Fiend or character with the Blacksmith 1 Perk. Special: a character wearing a Fiend Totem can re-roll 1d20 on CHA based skill checks to intimidate foes.")],
   items=["Modded 10mm Pistol", "8+4CD 10mm Rounds", "The Splayer", "Fiend Totem", "Spike Armor", "Buffout", "Wealth 1"], description=None)

def knuckles(tn): return atk("Knuckles", "STR", "Unarmed", tn, 3, "Physical", qualities=["Concealed"])
ch(name="Chairmen", lvl=7, type=1, keywords=["Human"], xp=52, family="The Three Families",
   special=[5, 6, 6, 6, 5, 7, 4],
   skills={"athletics": 1, "barter": 2, "smallGuns": 4, "sneak": 2, "speech": 4, "unarmed": 1}, tags=["Small Guns", "Speech"],
   health=13, initiative=13, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[knuckles(6), atk("High Capacity Submachine Gun", "AGI", "Small Guns", 11, 3, "Physical", ["Burst"], ["Two-Handed", "Inaccurate", "Unreliable"], "C", 4)],
   abilities=[ab("Aggressive", "The Chairmen are quick to action when they sense prey. When they enter a scene, immediately generate 1 Action Point for the GM's pool."),
              ab("Let Rip", "Once per combat, a Chairmen may 'Let Rip' with their Submachine Gun, adding the weapons Fire Rate to their damage, for a total of 7CD.")],
   items=["High Capacity Submachine Gun", "12+4CD .45 rounds", "Knuckles", "Formal Clothing", "Stimpak", "Wealth 2"], description=None)

ch(name="Otto \"The Schnoz\" Alderman", lvl=7, type=2, keywords=["Human"], xp=104, family="The Three Families",
   special=[5, 6, 6, 8, 6, 8, 7],
   skills={"athletics": 1, "barter": 4, "smallGuns": 4, "sneak": 3, "speech": 4, "unarmed": 3}, tags=["Barter", "Speech"],
   health=20, initiative=15, defense=1, carry=200, melee_bonus=None, luck=4,
   phys=2, enrg=2, rads=0, pois=0, loc=L((3, 3), (2, 2), (2, 2), (2, 2)), dr_note="Printed \"3, 2 (Arms, Torso, Legs)\": read as 3 on the head, 2 elsewhere.",
   attacks=[knuckles(8), atk("Modded Submachine Gun", "AGI", "Small Guns", 12, 4, "Physical", ["Burst"], ["Two-Handed", "Unreliable"], "C", 4)],
   abilities=[ab("Aggressive", "Otto is quick to action when he senses prey. When he enters a scene, immediately generate 1 Action Point for the GM's pool."),
              ab("Let Rip", "Once per combat, Otto may 'Let Rip' with his Submachine Gun, adding the weapons Fire Rate to his damage, for a total of 8CD."),
              ab("Cap Savvy", "When making a CHA based skill test where Otto may financially benefit, he may re-roll 1d20.")],
   items=["Modded Submachine Gun (High Capacity, Compensated, Hardened)", "14+6CD .45 rounds", "Knuckles", "Formal Clothing", "Formal Hat", "Stimpak", "Wealth 3"], description=None)

ch(name="Hurq", lvl=15, type=2, keywords=["Super Mutant"], xp=218, family="Super Mutants",
   special=[10, 8, 8, 5, 6, 7, 6],
   skills={"athletics": 1, "barter": 4, "smallGuns": 4, "sneak": 3, "speech": 4, "unarmed": 3}, tags=["Barter", "Speech"],
   health=29, initiative=17, defense=1, carry=250, melee_bonus=2, luck=3,
   phys=4, enrg=4, rads=IMM, pois=IMM,
   attacks=[ua(12, 4), atk("Bumper Sword", "STR", "Melee Weapons", 15, 8, "Physical", ["Piercing 1"], ["Two-Handed"]),
            atk("Bozar", "AGI", "Small Guns", 12, 4, "Physical", ["Burst"], ["Accurate", "Recoil (8)", "Two-Handed"], "M", 5)],
   abilities=[ab("Barbarian", "Hurq gains +2 Physical and Energy Damage Resistance, included in his statistics."),
              ab("Immune (Radiation, Poison)", "Hurq cannot suffer damage or effects from his listed immunities."),
              ab("Let Rip", "Once per combat, Hurq may 'let rip' with a volley from his Bozar. This adds the weapon's Fire Rate of 2 and the use of the Burst damage quality to the weapon's damage for a single attack (for 10CD total)."),
              ab("Pain Train", "Hurq may Charge as a major action. When doing so, he may move up to Medium range and make a STR + Athletics (TN 14) test with a difficulty of 2m against a target within reach. If successful, the target suffers 5CD Stun Physical damage and is knocked prone.")],
   options=[ab("Hurq's Inventory", "A gift from Boulanger after joining her cause, Hurq was gifted a Bozar, a custom-modified Light Machine Gun. The Bozar uses 5.56 ammo in a 30-round magazine and includes a short scope, but it cannot accept any other mods due to its customizations. Hurq's personal armaments also include a Bumper Sword that he keeps mounted in the driver's section of his van. Finally, Hurq carries a Marked Road Map that lists the various settlements along his route, as well as notable road hazards, and most importantly to the PCs, Boolanger's location. The map handily notes a route directly to her base in the Valley of Fire, as well as noting the Cazador nest that rests at its entrance.")],
   items=["Bozar", "Board", "Assorted Human Bones", "Wealth 3", "Welder's Visor", "Welded Raider Armor (Torso, Legs, Arms)", "Marked Road Map"], description=None)

ch(name="Major Jean Boulanger", lvl=16, type=3, keywords=["Human"], xp=348,
   special=[7, 7, 8, 9, 9, 8, 9],
   skills={"athletics": 2, "barter": 1, "bigGuns": 6, "explosives": 2, "lockpick": 1, "medicine": 1, "pilot": 2, "repair": 5, "science": 5, "smallGuns": 2, "speech": 2, "survival": 2, "unarmed": 2},
   tags=["Big Guns", "Pilot", "Repair", "Science"],
   health=42, health_note="Power armor: 14 Head, Arms, Legs, 29 Torso", initiative=19, defense=1, carry=220, melee_bonus=1, luck=9,
   phys=10, enrg=9, rads=9, pois=3, loc=L((9, 8, 7), (10, 9, 9), (8, 7, 7), (8, 7, 7)),
   attacks=[atk("Puncturing Power Fist", "STR", "Unarmed", 13, 6, "Physical", ["Stun", "Piercing 1"], note="TN 13 with power armor"),
            atk("Tesla Cannon", "END", "Big Guns", 14, 8, "Energy", ["Arc", "Piercing 2"], ["Accurate", "Ammo-Hungry (5)", "Surge", "Two-Handed"], "M", 0)],
   abilities=[ab("Aggressive", "Boulanger is quick to action when she detects hostiles. When she enters a scene, immediately generate 1 Action Point. If she is an ally, then this goes into the group pool. If she is an enemy, it goes into the GM's pool."),
              ab("Critical Response", "When Boulanger suffers a Critical Hit, she may immediately take a Major Action at no cost."),
              ab("Cybernetic Enhancements", "Boulangerf has cutting-edge cybernetic enhancements to address injuries that she suffered in her travels. She can see in complete darkness, has +3 Poison Damage Resistance, and gains +2 to Energy and Physical Damage Resistance even when unarmored."),
              ab("Violently Stable", "Boulanger can spend 1 Action Point to avoid being knocked prone.")],
   items=["Puncturing power fist", "Tesla cannon", "T-60j \"Jingoist\" Power Armor", "Wealth 6"], description=None)

cr(name="Yao Guai Cub", lvl=4, keywords=["Mutated", "Mammal"], xp=31,
   body=7, mind=3, melee=2, guns=None, other=2, health=11, initiative=11, defense=1,
   phys=1, enrg=1, rads=IMM, pois=2,
   attacks=[atk("Claws", "Body", "Melee", 9, 4, "Physical", ["Vicious"]), atk("Bite", "Body", "Melee", 9, 5, "Physical", ["Piercing 1"])],
   abilities=[YAO_IMM("A Yao Guai Cub"), ab("Aggressive", "A Yai Guai Cub is quick to action. When a Yao Guai Cub enters a scene, generate 1 Action Point.")],
   butcher="With a successful difficulty 1 END + Survival, a Yao Guai Cub yields 1 portion of Yao Guai Meat.", description=None)

cr(name="Mother Yao Guai", lvl=14, type=2, keywords=["Mutated", "Mammal"], xp=204,
   body=11, mind=6, melee=5, guns=None, other=4, health=74, initiative=15, defense=1,
   phys=2, enrg=2, rads=IMM, pois=2,
   attacks=[atk("Claws", "Body", "Melee", 16, 9, "Physical", ["Vicious"]), atk("Bite", "Body", "Melee", 16, 10, "Physical", ["Piercing 1"])],
   abilities=[YAO_IMM("A Mother Yao Guai"),
              ab("Big", "A Mother Yao Guai is bigger than most characters; it only suffers a Critical Hit if an attack inflicts 7+ damage in a single hit."),
              ab("Aggressive", "A Mother Yao Guai is quick to action. When a Mother Yao Guai enters a scene, generate 1 Action Point.")],
   butcher="With a successful difficulty 1 END + Survival, a dead Mother Yao Guai yields 3CD portions of Yao Guai Meat and 1 Uncommon Material per effect rolled.", description=None)

cr(name="Mrs. Claws, the Gift Assaultron", lvl=13, keywords=["Robot"], xp=95,
   body=9, mind=6, melee=5, guns=5, other=4, health=27, initiative=20, defense=1,
   phys=4, enrg=4, rads=IMM, pois=IMM,
   attacks=[atk("Claws", "Body", "Melee", 14, 9, "Physical"), atk("Laser", "Body", "Guns", 14, 9, "Energy", ["Vicious"], rng="L"),
            atk("Self Destruct", "Body", "Guns", 14, 6, "Physical", qualities=["Blast"], note="Self-Destruct is centered on Mrs. Claws. Mrs. Claws is destroyed after this attack")],
   abilities=[ROBOT("Mrs. Claws"),
              ab("Immune (Radiation, Poison, Disease, Hunger, Thirst, Suffocation)", "Mrs. Claws cannot suffer damage or effects from its listed immunities."),
              ab("Sensor System", "Mrs. Claws has an improved sensory system that can detect smells, chemicals, and radiation. Reduce the difficulty of all PER tests that rely on sight and smell made by Mrs. Claws by 1. In addition, Mrs. Claws can see in the dark."),
              ab("Self-Destruct", "If Mrs. Claws has both its arms or legs injured, or it has been reduced to less than half of its maximum HP, it will move towards the nearest enemy and use its major action to Self-Destruct."),
              ab("Experimental Mods", "Mrs. Claws has an experimental refractive ceramo-metallic surfacing that increases its physical and energy DR by one each (to 4), a reinforced titanium frame that gives it +5 hit points (total of 27), and a fly-by-wire motion system that raises its initiative by 5.")],
   options=[ab("Reprogramming Mrs. Claws", "Characters with rank 3 of the Robotics Expert Perk (see pp. 70–71 of the Fallout: The Roleplaying Game Core Rulebook) may be able to reprogram Mrs. Claws. To do so, they must somehow disable it first. After reprogramming, a PC may spend AP to learn the following details from the robot's internal memory banks: 1 AP: An exact route to the Valley of Fire storage depot. 2 AP: A description of Boulanger's defenses at the Valley of Fire storage depot and Boulanger's plan to accelerate violence throughout the region by arming various smaller factions. 3 AP: IFF codes that allow players to override the door locks on the Valley of Fire base so that they can enter freely.")],
   salvage="Scavengers can salvage from Mrs. Claws with a successful INT + Science test with a difficulty of 2. This yields 3CD fusion cells, +1CD per AP spent, and each Effect rolled yields 1 uncommon material. They also salvage its Experimental Mods, which can be fitted to another Assaultron with an INT + Repair test at difficulty 3.",
   description="Hurq's companion was gifted to him when he joined Boulanger's cause and guards while he sleeps or distributes munitions. The Assaultron wears a red Christmas hat, placed there by a Fiend during one of Hurq's early stops. Hurq subsequently began to refer to the robot as \"Mrs. Claws\" because of the clawlike grippers of the Assaultron model. He has a vague impression that this is humorous. Mrs. Claws does not have sufficient remote connectivity to communicate back to Boulanger while away from the Valley of Fire base, but if the characters attack Hurq and Mrs. Claws escapes, its computer memory keeps perfect records of them. When it returns to the Valley of Fire base, this gives Boulanger a solid idea of their identities and capabilities.")

cr(name="Cazador", lvl=10, keywords=["Mutated", "Insect"], xp=74,
   body=8, mind=5, melee=None, guns=None, other=3, health=13, initiative=13, defense=2,
   phys=4, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Stinger", "Body", "Melee", 12, 8, "Poison", ["Persistent"])],
   abilities=[ab("Immune (Radiation, Poison)", "Cazadors cannot suffer damage or effects from their listed immunities."),
              ab("Flying", "The Cazador can move freely through the air. It can ignore most ground-level obstacles and difficult terrain effects, and it can move through \"empty\" zones above the battlefield if desired. It must spend at least one minor action each turn moving, and if it is knocked prone, it falls to the ground, suffering 3CD Stun Physical damage, +2CD for each zone above ground level it was before it fell."),
              ab("Evade", "Cazadors will home in on any threat to their nests with startling speed. If the Cazador uses the Sprint action, it increases its defense by +1 (up to a total of 3) until the start of its next turn."),
              ab("Potent Sting", "Cazador stings are amongst the deadliest in the wastelands. Whenever the Cazador hits with its Stinger, it is treated as if one Effect is rolled. Any additional Effects rolled are counted as normal."),
              little("Cazador")],
   butcher="Scavengers can butcher a dead Cazador with a successful END + Survival test, with a difficulty of 1. This yields 1CD Cazador egg; if an effect is rolled, this also yields 1 Cazador stinger.",
   description=None)
