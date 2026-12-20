# Royal Flush questbook NPCs (sourcebook 7, 0041).
from core_creatures import IMM, atk, ab
from core_factions import L

P = []
def ch(**k): P.append(k)
ARM1 = L((0, 0), (1, 1), (1, 1), (1, 1))
ARM2 = L((0, 0), (2, 2), (2, 2), (2, 2))
RAIDER_HEAVY = L((0, 0), (3, 3), (2, 2), (2, 2))
JG, MA = "Jaggers", "Mordino's Army"
def ua(tn, d=2): return atk("Unarmed Strike", "STR", "Unarmed", tn, d, "Physical")
def p10(tn): return atk("Pristine 10mm Pistol", "AGI", "Small Guns", tn, 4, "Physical", qualities=["Close Quarters", "Reliable"], rng="C")
def knife(tn): return atk("Combat Knife", "STR", "Melee Weapons", tn, 3, "Physical", ["Piercing 1"])
def pipe(tn): return atk("Pipe Gun", "AGI", "Small Guns", tn, 3, "Physical", qualities=["Close Quarters", "Unreliable"], rng="C", rate=2)
def tire(tn): return atk("Tire Iron", "STR", "Melee Weapons", tn, 4, "Physical")
def dbs(tn): return atk("Double-Barreled Shotgun", "AGI", "Small Guns", tn, 5, "Physical", ["Spread", "Vicious"], ["Inaccurate", "Two-Handed"], "C", 0)
def machete(tn): return atk("Machete", "STR", "Melee Weapons", tn, 3, "Physical", ["Piercing 1"])
def crossbow(tn): return atk("Crossbow", "AGI", "Small Guns", tn, 5, "Physical", qualities=["Suppressed", "Two-Handed", "Slow Load"])
def molotov(tn): return atk("Molotov Cocktail", "PER", "Explosives", tn, 4, "Energy", ["Persistent"], ["Blast", "Thrown"], "M")
def let_rip(who, gun, rate, total): return ab("Let Rip", f"Once per combat, {who} may 'let rip' with a volley from their {gun}. This adds the weapon's Fire Rate of {rate} to the weapon's damage for a single attack (for {total}CD total).")
def aggressive(who, she="he"): return ab("Aggressive", f"{who} is quick to act when {she} senses prey. When {who} enters a scene, immediately generate 1 Action Point. If {who} is an ally, then this goes into the group pool. If {she} is an enemy, it goes into the GM's pool.")
def ghoul(who, their="their"): return ab("Ghoul", f"{who} is healed by radiation and regains 1 HP for every 3 points of Radiation damage prevented by the Immune (Radiation) ability.")
def jet(who): return ab("Jet", f"{who} may take a dose of Jet as a minor action. Until the end of their turn, they may take an extra major action by spending 1 AP.")
PRISTINE = ab("Pristine Weapons", "Some of the weapons noted in Royal Flush are 'Pristine,' representing their 'off-the-shelf' quality. Pristine weapons gain the Reliable quality if they do not already have it and fetch a higher price (on average, 5-10 Caps more than a standard variant) to those who recognize the impressive nature of the weapon.")
JET_FUEL = ab("Jet Fuel, a Family Recipe", "In the late 2230s, the Mordino crime family rapidly grew in power due to the development of an even more addictive form of Jet. They ruthlessly exploited any who became addicted to the drug and attempted to use it to take over the mining town of Redding. The specifics of the Mordinos' Jet formula—commonly named Jet Stream—were believed to be lost when the family's fortunes collapsed in 2241. Still, the remaining drug dens under Casper Mordino's control produce sizeable quantities using a half-remembered version of the family's old formula. Jet Stream—and Jet derivatives—obtained in Silver Springs force users to roll 1 additional CD when rolling for addiction (number of doses taken +1) due to the more addictive formula used. This addiction is also harder to cure. Roll 1CD when an attempt is made to cure Jet Addiction from Mordino Jet: it is only cured if an Effect is rolled.")

ch(name="Lindy", lvl=2, type=1, keywords=["Ghoul"], xp=17,
   special=[6, 5, 7, 4, 9, 5, 4],
   skills={"athletics": 1, "barter": 1, "meleeWeapons": 2, "repair": 1, "medicine": 4, "speech": 1, "survival": 2, "unarmed": 1}, tags=["Medicine", "Survival"],
   health=9, initiative=10, defense=1, carry=205, melee_bonus=None, luck=None,
   phys=2, enrg=None, rads=IMM, pois=None, loc=L((0, None), (2, None), (2, None), (2, None)),
   attacks=[ua(7), atk("Shovel", "STR", "Melee Weapons", 8, 3, "Physical")],
   abilities=[ab("Immune (Radiation)", "Lindy cannot suffer damage or effects from her listed immunities."), ghoul("Lindy")],
   items=["Utility Coveralls", "Shovel", "Whiskey", "Wealth 1"],
   description="Lindy is a ghoul, a particularly emaciated one, with nearly skeletal features. Locals tend to give her a wide berth, both because she's a gravedigger and because she has an offbeat sense of humor with a tendency to be alienating, leaning on gallows humor. In spite of this, she is extremely intelligent and uses humor as a deflection mechanism to keep people out of her business. Anyone who doesn't keep up with her jokes is someone")

ch(name="Young Cannibal", lvl=2, type=1, keywords=["Human"], xp=17,
   special=[6, 5, 6, 4, 5, 6, 4],
   skills={"medicine": 1, "meleeWeapons": 4, "repair": 1, "smallGuns": 2, "sneak": 1, "survival": 1, "throwing": 1, "unarmed": 2}, tags=["Melee Weapons", "Small Guns"],
   health=8, initiative=11, defense=1, carry=None, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARM1,
   attacks=[ua(8), tire(8), pipe(8)],
   abilities=[let_rip("the Young Cannibal", "Pipe Gun", 2, 5)],
   items=["Road Leathers", "Pipe Gun", "Tire Iron", "Wealth 1"], description=None)

ch(name="Crimson Caravan Guard (Hexe and Wilson)", lvl=3, type=1, keywords=["Human"], xp=24,
   special=[6, 5, 7, 4, 5, 5, 4],
   skills={"athletics": 1, "barter": 1, "medicine": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 2, "speech": 1, "survival": 2}, tags=["Small Guns", "Survival"],
   health=10, initiative=10, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARM1,
   attacks=[ua(7), machete(8), dbs(7)],
   abilities=[], items=["Road Leathers", "Machete", "Double-Barreled Shotgun", "Wealth 1"], description=None)

ch(name="False Viper", lvl=2, type=1, keywords=["Human"], xp=17,
   special=[6, 5, 6, 4, 5, 6, 4],
   skills={"medicine": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 2, "sneak": 4, "survival": 1, "unarmed": 2}, tags=["Melee Weapons", "Small Guns"],
   health=20, initiative=17, defense=1, carry=230, melee_bonus=2, luck=2,
   phys=5, enrg=5, rads=5, pois=0,
   attacks=[ua(8), knife(8), p10(8),
            atk("Hunting Rifle", "AGI", "Small Guns", 8, 6, "Physical", qualities=["Two-Handed", "Reliable"], rng="M")],
   abilities=[let_rip("the False Viper", "10mm Pistol", 2, 6)],
   options=[PRISTINE],
   items=["Road Leathers", "Combat Knife", "Pristine 10mm Pistol or Pristine Hunting Rifle (only one carries a rifle)", "Snakeskin Boots", "Vial of Rattlesnake Venom", "Wealth 1"], description=None)

ch(name="Jagger Skirmisher", lvl=6, type=2, keywords=["Human"], xp=90, family=JG,
   special=[6, 6, 6, 4, 5, 6, 4],
   skills={"medicine": 1, "meleeWeapons": 2, "pilot": 3, "repair": 1, "smallGuns": 2, "sneak": 1, "survival": 1, "throwing": 1, "unarmed": 2}, tags=["Melee Weapons", "Small Guns"],
   health=11, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARM1,
   attacks=[ua(8), p10(8), crossbow(8)],
   abilities=[], options=[PRISTINE],
   items=["Road Leathers", "Pristine 10mm Pistol (driver) or Crossbow (rider)", "Snakeskin Boots", "Vial of Rattlesnake Venom", "Wealth 1",
          "Motorcycle side saddles: a random food item (Core Rulebook p.202) and a Raiders Journal (p.84)"], description=None)

ch(name="Jagger Occupier", lvl=4, type=1, keywords=["Human"], xp=31, family=JG,
   special=[7, 6, 6, 4, 5, 7, 4],
   skills={"athletics": 1, "medicine": 1, "meleeWeapons": 3, "repair": 1, "smallGuns": 2, "sneak": 1, "survival": 1, "throwing": 1, "unarmed": 2}, tags=["Melee Weapons", "Small Guns"],
   health=10, initiative=13, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARM1,
   attacks=[ua(9), knife(10), p10(9), crossbow(9)],
   abilities=[ab("Let Rip", "Once per combat, the Jagger may 'let rip' with a volley from their 10mm pistol. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 6CD total). Jaggers with crossbows can't use this ability.")],
   items=["Road Leathers", "Combat Knife", "Pristine 10mm Pistol (50%) or Crossbow (50%)", "Wealth 1"],
   description="Half of the Jagger Occupiers use 10mm pistols and the other half use crossbows. All of them have combat knives and carry thin steel wires, which they use to garrote opponents who're knocked down or incapacitated.")

ch(name="Ripsaw, Jagger Leader", lvl=7, type=3, keywords=["Human"], xp=156, family=JG,
   special=[9, 7, 9, 8, 4, 8, 7],
   skills={"athletics": 2, "bigGuns": 1, "energyWeapons": 2, "explosives": 1, "meleeWeapons": 3, "pilot": 1, "repair": 1, "smallGuns": 3, "speech": 1, "survival": 2, "throwing": 1, "unarmed": 1},
   tags=["Melee Weapons", "Small Guns"],
   health=20, initiative=15, defense=1, carry=240, melee_bonus=2, luck=7,
   phys=3, enrg=3, rads=0, pois=0, loc=RAIDER_HEAVY, dr_note="Printed \"3; 2 (Arms, Legs, Torso)\": read as 3 on the torso (heavy raider chest piece), 2 on arms and legs.",
   attacks=[ua(10, 3), atk("Pristine Ripper", "STR", "Melee Weapons", 12, 6, "Physical", ["Vicious"], ["Reliable"]),
            atk("Pristine Automatic 10mm Pistol with Full Stock", "AGI", "Small Guns", 9, 3, "Physical", ["Burst"], ["Close Quarters", "Reliable", "Two-Handed"], "C", 4)],
   abilities=[aggressive("Ripsaw"),
              ab("Timber!", "When Ripsaw reduces a target enemy to 0 hit points with a Ripper melee attack, he gains 1 AP and may make an additional Major Action. This can trigger multiple times in a turn.")],
   items=["Heavy Raider Chest Piece", "Sturdy Raider Leg x2", "Heavy Raider Arm x2", "Pristine Ripper", "Pristine Automatic 10mm Pistol with Full Stock", "60 rounds of 10mm ammunition"],
   description="Ripsaw has one very annoying personal foible that should come up if he winds up in conversation with the PCs: He insists on calling the town \"Tahoey.\" He states that the signage wouldn't have the final E if there was no reason for it in the name and insists that the locals must be wrong in their pronunciation. He plans to declare himself the Lumberking of Tahoey once his position is sufficiently entrenched to force the NCR to negotiate with him. Unfortunately for him, his strategy and long-range planning aren't very solid, and while he's managed to capture Tahoe, he lacks the means to hold it against the NCR in the long term. Most of his plans have succeeded due to luck and intimidation rather than solid strategy.")

ch(name="Skookum, Reluctant Jagger", lvl=6, type=1, keywords=["Human"], xp=45, family=JG,
   special=[6, 6, 6, 5, 5, 6, 4],
   skills={"athletics": 2, "energyWeapons": 2, "meleeWeapons": 3, "repair": 1, "smallGuns": 3, "survival": 2, "throwing": 1, "unarmed": 1}, tags=["Melee Weapons", "Small Guns"],
   health=12, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=3, enrg=3, rads=0, pois=0, loc=RAIDER_HEAVY, dr_note="Printed \"3; 2 (Arms, Legs, Torso)\": read as 3 on the torso, 2 on arms and legs.",
   attacks=[ua(7), atk("Pristine 10mm Pistol", "AGI", "Small Guns", 9, 4, "Physical", qualities=["Close Quarters", "Concealed", "Reliable"], rng="C", rate=2)],
   abilities=[aggressive("Skookum", "she")],
   items=["Heavy Raider Chest Piece", "Sturdy Raider Leg x2", "Heavy Raider Arm x2", "Pristine 10mm pistol with 24 rounds of ammunition"], description=None)

ch(name="Ellen, Maxy and Pei Pei", lvl=5, type=1, keywords=["Super Mutant"], xp=38, family="Super Mutants",
   special=[9, 5, 7, 4, 4, 4, 4],
   skills={"bigGuns": 1, "meleeWeapons": 4, "smallGuns": 3, "survival": 2, "unarmed": 2}, tags=["Melee Weapons", "Survival"],
   health=12, initiative=10, defense=1, carry=240, melee_bonus=2, luck=None,
   phys=2, enrg=2, rads=0, pois=0,
   attacks=[ua(11, 4), atk("Board", "STR", "Melee Weapons", 13, 6, "Physical", qualities=["Two-Handed"]),
            atk("Pipe Bolt-Action Rifle", "AGI", "Small Guns", 8, 5, "Physical", ["Piercing 1"], ["Two-Handed", "Unreliable"], "M", 0)],
   abilities=[ab("Barbarian", "Ellen, Maxy and Pei Pei each have +2 Physical and Energy Damage Resistance, already included above."),
              ab("Immunities (Poison, Radiation)", "Ellen, Maxy and Pei Pei cannot suffer damage or effects from their listed immunities."),
              ab("Veterans of Unity", "Ellen, Maxy and Pei Pei are each veterans of the Unity and have been trained to rely on one another. When they are introduced to a Scene they have a group pool of 3 AP that any of them can spend.")],
   items=["Board (each)", "Pipe Bolt-Action Rifle (each)", "Shared: 23 caps, six chunks of radscorpion meat, two ribeye steaks, a golf club, one frag grenade, and two Common Materials"],
   description="Three super mutants who share one stat block.")

ch(name="'Benny' Benson White", lvl=1, type=1, keywords=["Human"], xp=10,
   special=[4, 6, 4, 7, 5, 6, 3],
   skills={"athletics": 2, "barter": 2, "repair": 3, "speech": 2, "throwing": 2, "unarmed": 1}, tags=["Speech", "Throwing"],
   health=5, initiative=12, defense=1, carry=170, melee_bonus=None, luck=None,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[ua(5), atk("Weighted Rubber Chicken", "STR", "Melee Weapons", 4, 2, "Physical"),
            atk("Juggling Pins", "AGI", "Throwing", 8, 3, "Physical")],
   abilities=[], items=["Weighted rubber chicken", "3 juggling pins", "spring-loaded plastic flowers", "lapel squirter", "clown suit", "Wealth 1"], description=None)

ch(name="Gun-Toting Goon", lvl=2, type=1, keywords=["Human"], xp=17,
   special=[6, 5, 6, 4, 5, 6, 4],
   skills={"medicine": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 2, "sneak": 1, "survival": 1, "throwing": 1, "unarmed": 2}, tags=["Melee Weapons", "Small Guns"],
   health=8, initiative=11, defense=1, carry=210, melee_bonus=0, luck=0,
   phys=1, enrg=1, rads=0, pois=0, loc=ARM1,
   attacks=[ua(8), tire(8), pipe(8)],
   abilities=[let_rip("the Gun-toting Goon", "Pipe Gun", 2, 5)],
   items=["Road Leathers", "Pipe Gun", "Tire Iron", "Wealth 1"], description=None)

ch(name="Con Artist", lvl=2, type=1, keywords=["Human"], xp=17,
   special=[6, 5, 7, 4, 5, 5, 4],
   skills={"athletics": 1, "barter": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 2, "speech": 2, "survival": 1, "unarmed": 1}, tags=["Small Guns", "Speech"],
   health=9, initiative=10, defense=1, carry=200, melee_bonus=0, luck=0,
   phys=1, enrg=1, rads=0, pois=0, loc=ARM1,
   attacks=[ua(7), machete(8), dbs(7)],
   abilities=[let_rip("the Con Artist", "Pipe Gun", 2, 5)],
   items=["Road Leathers", "Double-Barreled Shotgun", "Wealth 1"], description=None)

ch(name="Black Eye, Sheriff of Carson", lvl=6, type=2, keywords=["Ghoul"], xp=90,
   special=[6, 5, 7, 4, 9, 5, 4],
   skills={"athletics": 2, "meleeWeapons": 2, "repair": 2, "smallGuns": 4, "sneak": 1, "speech": 2, "survival": 2, "unarmed": 2}, tags=["Small Guns", "Speech", "Survival"],
   health=18, initiative=15, defense=2, carry=210, melee_bonus=0, luck=2,
   phys=6, enrg=9, rads=IMM, pois=0, loc=L((0, 0), (6, 9), (6, 9), (6, 9)),
   attacks=[ua(8), atk("Hair Trigger .357 Magnum Revolver", "AGI", "Small Guns", 13, 5, "Physical", ["Vicious"], ["Close Quarters", "Reliable"], "C")],
   abilities=[ab("Immune (Radiation, Poison)", "Black Eye cannot suffer damage or effects from their listed immunities."), ghoul("Black Eye"),
              ab("Hail of Gunfire", "Once per turn, after making an attack with their .357 Magnum Revolvers, Black Eye may spend 1 AP to make another attack with the same weapon.")],
   items=["Sturdy Leather Armor (arms, legs, chest)", "Hair Trigger .357 Magnum Revolvers (x2)", "Wealth 1"],
   description="Black Eye is of ambiguous gender, and they stopped caring about such matters a few decades back. They're a no-nonsense individual who tackles the town's problems in a terse, practical manner. The townspeople have long since learned to appreciate Black Eye's efficiency and economy of speech, and the ghoul has a strong reputation for facing down rowdies and troublemakers. Black Eye carries a pair of .357 Magnum revolvers with Hair Trigger receivers and uses them with ruthless efficiency in gunfights.")

ch(name="Mr. Bolger Tyrell", lvl=6, type=2, keywords=["Human"], xp=90,
   special=[6, 7, 6, 8, 7, 6, 5],
   skills={"athletics": 1, "barter": 3, "bigGuns": 2, "meleeWeapons": 2, "repair": 4, "smallGuns": 2, "sneak": 3, "speech": 4, "unarmed": 1}, tags=["Barter", "Sneak", "Speech"],
   health=17, initiative=15, defense=1, carry=210, melee_bonus=0, luck=3,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[ua(7), p10(8)],
   abilities=[ab("Good First Impression", "Mr. Tyrell makes an excellent first impression and may re-roll a single d20 on one CHA-based skill test they make each scene."),
              let_rip("Mr. Tyrell", "Pristine 10mm Pistol", 2, 6)],
   items=["Formal Clothing", "Pristine 10mm Pistol", "Wealth 3"], description=None)

ch(name="Casper Mordino", lvl=5, type=2, keywords=["Human"], xp=76, family=MA,
   special=[6, 7, 6, 8, 5, 7, 6],
   skills={"barter": 1, "medicine": 2, "meleeWeapons": 1, "science": 2, "smallGuns": 3, "speech": 4, "survival": 1, "unarmed": 1}, tags=["Science", "Small Guns", "Speech"],
   health=17, initiative=16, defense=1, carry=210, melee_bonus=0, luck=3,
   phys=2, enrg=2, rads=0, pois=3,
   attacks=[ua(7), atk("Pristine Modified .357 Magnum Revolver", "AGI", "Small Guns", 10, 5, "Physical", ["Vicious"], ["Close Quarters", "Reliable"], "M", 2),
            atk("Pristine Switchblade", "STR", "Melee Weapons", 7, 2, "Physical", ["Piercing 1"], ["Concealed", "Reliable"])],
   abilities=[ab("Blaze Away", "Twice per combat, Casper may 'let rip' with a volley from his Modified .357 Magnum Revolver. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 7CD total)."),
              ab("An Honest Threat", "When making a Barter or Speech test, Casper may re-roll 1d20 if he has a weapon in hand or an armed follower present."),
              ab("His Own Supply", "Casper has built up a tolerance to toxins and chems, giving him 3 Poison Damage Resistance. Further, due to his own abuse of Jet Fuel, he gains +1 AP at the start of each of his turns.")],
   options=[JET_FUEL],
   items=["Pristine Modified .357 Magnum Revolver (Long Barrel and Hair Trigger mods)", "6+3CD .357 Magnum rounds", "switchblade", "Formal Clothing with Ballistic Weave", "Formal Hat with Ballistic Weave", "1+1CD doses of Jet Fuel", "Wealth 8", "key to Silver Springs Airport gates"],
   description="Blunt, arrogant, and convinced he's the best person in any room he inhabits, Casper hates talking to those 'below him.' He looks for any reason to degrade others and resents interacting with his lessers. Chiefly, Casper wants to prove he is everything a mobster in the Wasteland should be and is quick to bury anything or anyone that befouls his self-image or gets in his way.")

ch(name="Bishop Ash", lvl=7, type=2, keywords=["Ghoul"], xp=76,
   special=[4, 6, 8, 8, 8, 5, 7],
   skills={"athletics": 1, "barter": 2, "medicine": 3, "repair": 1, "science": 1, "smallGuns": 1, "sneak": 1, "speech": 5, "survival": 4, "unarmed": 2}, tags=["Medicine", "Speech", "Survival"],
   health=22, initiative=13, defense=1, carry=190, melee_bonus=0, luck=4,
   phys=0, enrg=0, rads=IMM, pois=IMM,
   attacks=[ua(6), atk("Hunting Rifle", "AGI", "Small Guns", 6, 6, "Physical", qualities=["Two-Handed"], rng="M", rate=0),
            atk("Walking Cane", "STR", "Melee Weapons", 6, 3, "Physical")],
   abilities=[ghoul("Bishop Ash"),
              ab("Immune (Radiation, Poison)", "Bishop Ash cannot suffer damage or effects from his listed immunities."),
              ab("Ancient and Ponderous", "Bishop Ash takes only a minor action or a major action each turn without spending AP.")],
   items=["Hunting rifle", "6+3CD .308 rounds", "walking cane", "formal clothing", "Wealth 3"],
   description="Ash is a gentle, contemplative old ghoul with a whispery, raspy voice. Time has tempered all the haste from him, leaving him calm and unhurried, almost too much so, leaving him often missing opportunities that would benefit both him and others. While generally kind and grandfatherly, he can also be condescending and dismissive of 'the young,' which, compared to him, is basically everyone. Still, he does genuinely care about his congregation, even if he's slow to act, but as far as he's concerned, most problems sort themselves out in time.")

MA_TEXT = "The forces Mordino has gathered are hired guns and violent killers, with loyalty to Mordino ensured by a steady supply of Jet."
ch(name="Mordino Family Raider", lvl=2, type=1, keywords=["Human"], xp=17, family=MA, family_text=MA_TEXT,
   special=[6, 5, 6, 4, 5, 6, 4],
   skills={"medicine": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 2, "sneak": 1, "survival": 1, "throwing": 1, "unarmed": 2}, tags=["Melee Weapons", "Small Guns"],
   health=8, initiative=11, defense=1, carry=210, melee_bonus=0, luck=4,
   phys=1, enrg=1, rads=0, pois=0, loc=ARM1,
   attacks=[ua(8), knife(8), p10(8)],
   abilities=[jet("The Mordino Family Raider"), let_rip("the Mordino Family Raider", "Pristine 10mm Pistol", 1, 5)],
   items=["Pristine 10mm Pistol", "Combat Knife", "Road Leathers", "4+2CD 10mm Rounds", "Jet", "Wealth 1"], description=None)

ch(name="Mordino Family Mercenary", lvl=6, type=1, keywords=["Human"], xp=45, family=MA, family_text=MA_TEXT,
   special=[6, 6, 6, 5, 5, 6, 4],
   skills={"athletics": 1, "bigGuns": 1, "energyWeapons": 1, "medicine": 2, "meleeWeapons": 2, "smallGuns": 3, "sneak": 2, "speech": 1, "survival": 1, "unarmed": 1}, tags=["Melee Weapons", "Small Guns", "Sneak"],
   health=12, initiative=12, defense=1, carry=210, melee_bonus=0, luck=None,
   phys=2, enrg=2, rads=0, pois=0, loc=ARM2,
   attacks=[ua(7), knife(8), p10(9), molotov(6)],
   abilities=[jet("The Mordino Family Mercenary"), let_rip("the Mordino Family Mercenary", "Pristine 10mm Pistol", 1, 5)],
   items=["Pristine 10mm Pistol", "Combat Knife", "Molotov Cocktail", "Combat Armor (Chest, Leg x2, Arm x2)", "6+4CD 10mm Rounds", "Jet x2", "Wealth 2"], description=None)

ch(name="Mordino Family 'Officer'", lvl=7, type=1, keywords=["Human"], xp=52, family=MA, family_text=MA_TEXT,
   special=[7, 6, 7, 4, 5, 6, 4],
   skills={"athletics": 1, "energyWeapons": 1, "meleeWeapons": 3, "repair": 1, "science": 1, "smallGuns": 2, "sneak": 1, "survival": 2, "throwing": 1, "unarmed": 1}, tags=["Melee Weapons", "Small Guns"],
   health=14, initiative=12, defense=1, carry=230, melee_bonus=1, luck=None,
   phys=2, enrg=2, rads=0, pois=0, loc=ARM2,
   attacks=[ua(8), knife(8), atk("Pristine 10mm Pistol", "AGI", "Small Guns", 7, 4, "Physical", qualities=["Close Quarters", "Reliable"], rng="C"), molotov(7)],
   abilities=[ab("Psycho Jet", "As a minor action, the Mordino Family 'Officer' may take a dose of Psycho Jet. Until the end of their turn, they add +2CD damage to all attacks, and they gain +4 physical DR until the start of their next turn. They immediately gain 4AP, which is lost if not spent this turn."),
              ab("Let Rip", "Twice per combat, the Mordino Family 'Officer' may 'let rip' with a volley from their Pristine 10mm Pistol. This adds the weapon's Fire Rate of 1 to the weapon's damage for a single attack (for 5CD total).")],
   items=["Pristine 10mm Pistol", "Combat Knife", "Molotov Cocktail", "Road Leathers", "Casual Hat", "Combat Armor (Chest, Leg x2, Arm x2)", "8+6CD 10mm Rounds", "Psycho Jet x2", "Wealth 2"], description=None)

ch(name="Ms. Smith", lvl=7, type=1, keywords=["Robot"], xp=52, family="Mister Handy",
   special=[6, 8, 5, 7, 7, 7, 5],
   skills={"bigGuns": 2, "medicine": 3, "meleeWeapons": 3, "repair": 1, "smallGuns": 1, "speech": 3}, tags=["Medicine", "Melee Weapons", "Speech"],
   health=16, initiative=17, defense=1, carry=150, melee_bonus=1, luck=None,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=[atk("Pincer", "STR", "Melee Weapons", 9, 2, "Physical"),
            atk("Buzzsaw", "STR", "Melee Weapons", 9, 3, "Physical", ["Piercing 1"]),
            atk("Flamer", "END", "Big Guns", 7, 3, "Energy", ["Persistent"])],
   abilities=[ab("Robot", "Ms. Smith is a Robot and cannot use food, drink, or other consumables. She cannot heal naturally, and the Medicine skill has no effect on her. She must be repaired."),
              ab("Immune (Radiation, Poison, Disease, Hunger, Thirst, Suffocation)", "Ms. Smith cannot suffer damage or effects from her listed immunities."),
              ab("Miss Nanny", "Ms. Smith has 360' vision and an improved sensory system that can detect smells, chemicals, and radiation. Reduce the difficulty of all PER tests that rely on sight and smell made by Ms. Smith by 1. She is unaffected by difficult terrain and obstacles.")],
   salvage="On a successful INT + Science test of 1, Ms. Smith can be salvaged for 2d20 Flamer Fuel, 2CD common materials, and 1 uncommon material for each effect rolled.",
   description=None)

ch(name="'Rictus' Vaughn, the Raider-Baron of Hawthorne", lvl=11, type=3, keywords=["Human", "Raider"], xp=243,
   special=[7, 7, 9, 10, 7, 7, 8], special_note="STR 11 and melee bonus +3CD in power armor",
   skills={"bigGuns": 5, "energyWeapons": 3, "explosives": 2, "medicine": 3, "meleeWeapons": 4, "repair": 1, "science": 1, "smallGuns": 3, "sneak": 1, "speech": 3, "survival": 4, "unarmed": 2},
   tags=["Big Guns", "Melee Weapons", "Small Guns", "Speech"],
   health=36, health_note="Power armor: 7 Head, 7 Arms, 7 Legs, 10 Torso", initiative=18, defense=1, carry=220, melee_bonus=1, luck=8,
   phys=8, enrg=6, rads=9, pois=0, loc=L((6, 4, 7), (8, 6, 9), (4, 3, 7), (4, 3, 7)),
   attacks=[ua(13, 5),
            atk(".50 Cal Machine Gun", "END", "Big Guns", 14, 7, "Physical", ["Burst"], ["Two-Handed", "Recoil (9)"], "M", 3),
            atk("Staggering Sledgehammer", "STR", "Melee Weapons", 15, 8, "Physical", ["Stun"]),
            atk("Frag Grenade", "PER", "Explosives", 9, 6, "Physical", qualities=["Blast", "Thrown"], rng="M")],
   abilities=[ab("Let Rip", "Once per combat, Vaughn may 'let rip' with a volley from his .50 Cal Machine Gun. This adds the weapon's Fire Rate of 3 to the weapon's damage for a single attack (for 10CD total) and allows him to use the Burst damage effect without spending ammo."),
              ab("Power Armor", "Vaughn is wearing a salvaged suit of Raider Power Armor. He uses the armor's STR of 11 instead of his own. He is immune to falling damage and inflicts 3CD physical damage to all creatures within Reach of his landing. He can breathe underwater and in toxic environments."),
              ab("Raider-Baron", "Vaughn leads the Raiders in Hawthorne, and he has a jury-rigged speaker system on his armor. He may take a minor action to order a Raider of lower level within Long range to perform a minor action. Alternatively, he may take a major action to order another Raider within Long range to take a major action.")],
   items=[".50 Cal Machine Gun", "4+2CD .50 rounds", "Staggering Sledgehammer", "Raider Power Armor (Head, Torso, Arms, Legs)", "3 Frag Grenades", "Wealth 5"],
   description="Vaughn's crude manner of speech belies a limited but surprising intellect, one born from countless hours poring through pre-War military history books. Now in Hawthorne, he spends much of his time staring at the museum exhibits, partly searching for some hidden secret that will open the army depot, partly because he's genuinely interested in the history of warfare. Often quoting—or misquoting—historical figures and great military leaders while talking, Vaughn believes himself to be a great thinker despite his violent tendencies. With no qualms about inflicting violence on anyone who displeases him, he believes absolutely that might makes right and that strong men should be willing to kill for their beliefs and ambitions.")
