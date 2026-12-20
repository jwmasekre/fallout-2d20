# New Vegas NPCs part 2 (sourcebook 6, 0040): the Strip, robots, tribes and
# super mutants.
from core_creatures import IMM, atk, ab
from core_factions import L

C = []
def cr(**k): C.append(k)
P = []
def ch(**k): P.append(k)
def let_rip(who, gun, rate, total, extra=""): return ab("Let Rip", f"Once per combat, {who} may 'let rip' with their {gun}, adding the weapon's fire rate of {rate} to the damage for one attack (for a total of {total}CD damage){extra}.")
FAM = "The Three Families"
FAM_TEXT = "When Mr. House united the tribes of New Vegas, they took on new names to match their new digs. The Chairmen, Omertas, and White Gloves are each a unique blend of old-world Vegas style and new-Wasteland chic. Each family tends to their own matters while keeping an eye (and occasional) hand in those of their rivals. Granted autonomy by the man in the Lucky 38, the Families look out for their own."
TRIBES = "Tribes of the Mojave"
TRIBES_TEXT = "Tribes are the status quo of Wasteland life, an abandonment of governmental powers to rely only on those closest to you. Though the term brings imagery of wild survivors living in the Wasteland, the tribes of the Mojave are organized, equipped, and set in their ways."
SM = "Super Mutants"
SM_TEXT = "Few are willing to separate the actions of the Unity from those of the Super Mutants that now roam the Mojave, and the chances of them doing so are slim to none. This leaves the old soldiers of the Master with few options: fight to fit in, or fight to survive."
RB = "Securitrons"
SCALPING = lambda who: ab("Still Be Scalping People for Giggles", f"Despite their slick appearance, the Chairmen remember where they come from. Bladed weapons used by {who} gain the Debilitating quality.")
RAZOR = atk("Straight Razor", "STR", "Melee Weapons", 10, 3, "Physical", ["Vicious"], ["Concealed", "Debilitating"])
SMG9 = atk("9mm Submachine Gun", "BODY", "Guns", 11, 3, "Physical")
GATLING = lambda attr, skill, tn: atk("X-25 Gatling Laser", attr, skill, tn, 3, "Energy", ["Piercing 1"], rng="M", rate=3)
IMMUNE_ALL = lambda who, pron="his": ab("Immune (Radiation, Poison, Disease, Hunger, Thirst, Suffocation)", f"{who} cannot suffer damage or effects from {pron} listed immunities.")
SEC_LET_RIP = lambda who: ab("Let Rip", f"Once per combat, {who} may 'let rip' with a volley from one of their weapons. This adds the weapon's Fire Rate to the weapon's damage for a single attack. 9mm Submachine Gun: 6CD. X-25 Gatling Laser: 6CD.")
def securitron(who, pron, extra):
    return ab("Securitron", f"{who} is a Robot and cannot use food, drink, or other consumables. {pron} cannot heal naturally, and the Medicine skill has no effect on {'it' if pron == 'It' else 'him'}. {'It' if pron == 'It' else who} must be repaired. {extra}")

ch(name="Robert House", lvl=2, type=3, keywords=["Human"], xp=51, family="The Strip",
   special=[1, 8, 1, 10, 10, 0, 10], special_note="AGI is - (0: The House)",
   skills={"barter": 5, "repair": 5, "science": 5, "speech": 5}, tags=["Barter", "Repair", "Science", "Speech"],
   health=3, initiative=8, defense=1, carry=None, melee_bonus=None, luck=10,
   phys=IMM, enrg=IMM, rads=IMM, pois=IMM, dr_note="Immune while in his life-support pod; all DR becomes 0 if it is unsealed.",
   attacks=[],
   abilities=[ab("The House", "To prolong his life, Mr. House has interred himself within a life-support device deep within the confines of the Lucky 38. Reaching his physical form requires not only access to the Lucky 38 but also bypassing significant automated defenses and terminal locks. Once bypassed, one will find the ancient body of Mr. House locked within a small hermetically sealed stasis pod, protecting him from all threats and rendering him near immortal—so long as the computer systems monitoring his vitals remain functional. Despite being kept alive, Mr. House has an AGI attribute of 0. If unsealed, all of Mr. House's Immunities are disabled, and all forms of DR change to 0."),
              ab("Immune (Radiation, Poison, Disease, Hunger, Thirst, Suffocation)", "While interred in his life-support pod, Mr. House cannot suffer damage or effects from his listed immunities."),
              ab("Bad Beat", "Mr. House has had years to plan for nearly every eventuality, and puts his considerable intellect to the task of predicting the actions of those who move against him. When an enemy spends a Luck point when Mr. House is aware of them, Mr. House may spend a Luck Point and roll 1CD. On an effect, cancel the effects of the enemy's Luck Point spend."),
              ab("House Edge", "Mr. House has integrated himself into a sizable network of digital systems, consisting of databanks, defensive matrices, and more. While in his life-support pod, Mr. House generates two automatic successes for any Science tests or skill tests made to reference information contained within his information database. In addition, he may communicate through any system attached to his network with supporting functionality as a minor action. Finally, Mr. House may issue orders to any Securitron or defense system attached to the Lucky 38's security network as a free action, and may spend a minor action to make any Securitron on the network make a major action, assisting that action with INT + Science.")],
   description="There are few players in the Mojave with as much reach as Mr. Robert House. The pre-war CEO of RobCo Industries is not only responsible for the protection of New Vegas from nuclear armageddon, but for its current flourishing. A gambler who refuses to lose, Mr. House is a figure of mystery to the people of New Vegas and beyond; reclusive, seemingly immortal, and with a horde of Securitrons at his beck and call, he's not one to underestimate. Everyone who's turned their hand against him has come up short, reinforcing the idiom that the House does, in fact, always win. With so many opinions about him on people's lips, it's curious how little House cares to hear them. He is, after all, a man with a plan, one that will see his personal state of New Vegas flourish, free of the failed administrations of governments, both past, present, and future.")

ch(name="Chairman", lvl=5, type=1, keywords=["Human"], xp=38, family=FAM, family_text=FAM_TEXT,
   special=[7, 5, 6, 6, 3, 6, 5],
   skills={"athletics": 2, "barter": 2, "meleeWeapons": 3, "science": 1, "smallGuns": 2, "speech": 2}, tags=["Melee Weapons", "Speech"],
   health=11, initiative=11, defense=1, carry=220, melee_bonus=1, luck=None,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[RAZOR, atk("10mm Submachine Gun", "AGI", "Small Guns", 8, 4, "Physical", ["Burst"], ["Inaccurate"], "C", 3)],
   abilities=[SCALPING("a Chairman"),
              ab("Respect", "Chairmen still hold to the honor traditions from their days as the Geckos, offering respect to those higher in the tribe. As a major action, a Chairman may order any lower-level member of the Chairmen within Medium range to immediately make a major action."),
              let_rip("a Chairman", "10mm SMG", 3, 7, " as well as use the weapon's Burst damage effect")],
   items=["Formal clothing", "Straight razor (Switchblade)", "10mm Submachine Gun", "8+4CD 10mm ammo", "4CD the Tops casino chips", "Wealth 2"], description=None)

ch(name="Omerta", lvl=5, type=1, keywords=["Human"], xp=38, family=FAM, family_text=FAM_TEXT,
   special=[6, 5, 6, 5, 4, 7, 5],
   skills={"athletics": 2, "barter": 2, "smallGuns": 4, "medicine": 3, "unarmed": 2}, tags=["Small Guns", "Medicine"],
   health=11, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[atk("Knuckles", "STR", "Unarmed", 8, 3, "Physical", qualities=["Concealed"]),
            atk("Sawn-off Shotgun", "AGI", "Small Guns", 11, 5, "Physical", ["Spread", "Vicious"], ["Close Quarters", "Inaccurate"], "C", 0)],
   abilities=[ab("Just a Taste", "Chems used by an Omerta on another character increase their Addictive quality by 1. If they do not have an Addictive quality, they gain Addictive 1."),
              ab("Got Dirt", "If an Omerta has incriminating information on a character, they may use Barter in place of Speech in CHA-based skill tests involving that character.")],
   items=["Formal clothing", "Knuckles", "Sawn-off Double-Barreled Shotgun", "4+2CD Shotgun shells", "2CD Gomorrah casino chips", "1 Random Chem", "Wealth 2"], description=None)

ch(name="White Glove", lvl=5, type=1, keywords=["Human"], xp=38, family=FAM, family_text=FAM_TEXT,
   special=[7, 4, 7, 6, 6, 4, 4],
   skills={"barter": 2, "bigGuns": 2, "meleeWeapons": 4, "speech": 3, "survival": 4}, tags=["Melee Weapons", "Survival"],
   health=12, initiative=8, defense=1, carry=220, melee_bonus=1, luck=None,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[atk("Dress Cane", "STR", "Melee Weapons", 8, 3, "Physical", qualities=["Concealed"]),
            atk("Flamer", "END", "Big Guns", 9, 3, "Energy", ["Burst", "Persistent", "Spread"], ["Debilitating", "Inaccurate", "Two-Handed"], "C", 4)],
   abilities=[ab("A Rare Delicacy", "Some White Gloves may butcher dead humans with an END + Survival test at difficulty 0. Success yields them one portion of Human Flesh, which they may consume to regain 4 HP (Irradiated 1)."),
              ab("Mask of Civility", "When performing a CHA-based skill test to deceive others, a White Glove may re-roll 1d20."),
              let_rip("a White Glove", "Flamer", 4, 7, " as well as use the weapon's Burst damage effect")],
   items=["Formal clothing", "White glove mask", "Dress cane", "Flamer", "8+4CD Flamer fuel", "4CD Ultra-luxe casino chips", "Wealth 3"], description=None)

ch(name="Benny", lvl=8, type=3, keywords=["Human"], xp=180, family=FAM, family_text=FAM_TEXT,
   special=[7, 8, 5, 9, 8, 8, 8],
   skills={"athletics": 2, "barter": 5, "meleeWeapons": 4, "lockpick": 1, "science": 1, "sneak": 2, "smallGuns": 4, "speech": 5},
   tags=["Barter", "Melee Weapons", "Small Guns", "Speech"],
   health=32, initiative=20, defense=1, carry=220, melee_bonus=1, luck=8,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[atk("Unarmed Strike", "STR", "Melee Weapons", 7, 3, "Physical"), RAZOR,
            atk("Maria", "AGI", "Small Guns", 12, 4, "Physical", qualities=["Close Quarters", "Concealed", "Reliable"], rng="C", rate=4)],
   abilities=[ab("The Game Was Rigged From the Start", "Benny tends to try and end fights before they start, getting the first—and hopefully last—shot each time. At the start of combat, Benny may spend a Luck Point to go first in initiative order. If he does, all attacks he makes that turn are considered to be Sneak Attacks (gaining the Vicious damage effect if the attack did not have it, or +2CD if it already does)."),
              SCALPING("Benny"),
              ab("Respect", "Chairmen still hold to the honor traditions from their tribal days, offering respect to those higher in the tribe. As a minor action, Benny may order any lower-level member of the Chairmen within long range to immediately make a major action.")],
   items=["Formal clothing", "Straight Razor (Switchblade)", "Maria", "6+4CD 9mm ammo", "6CD the Tops casino chips", "Wealth 3"],
   description="The leader of the Chairmen, Benny was the guy who pushed for his group of Wastelanders to take Mr. House up on his offer to become the coolest cats in town. Over time, his opinion of House has soured, leading to him plotting behind the back of Vegas' overlord. Benny is a snake in a sharp suit and will allow nothing to get in the way of his goals. Recently, Benny became very aware of his part as a small fish in a big pond. Thanks to his recent acquisition of Yes Man, he's able to take a peek behind the table and see exactly what cards the House is holding. Now he knows the game, he knows the play, and is preparing to head out and filch the last card he needs to win the whole damn pot.")

cr(name="Securitron", lvl=7, keywords=["Robot"], xp=52, family=RB,
   body=8, mind=5, melee=2, guns=3, other=2, health=15, initiative=13, defense=1,
   phys=3, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Securitron Claws", "Body", "Melee", 10, 3, "Physical"),
            atk("9mm Submachine Gun", "Body", "Guns", 11, 3, "Physical"),
            atk("X-25 Gatling Laser", "Body", "Guns", 11, 3, "Energy", ["Piercing 1"], rng="M", rate=3, note="OR"),
            atk("Grenade Launcher", "Body", "Guns", 11, 6, "Physical", qualities=["Blast", "Inaccurate"], rng="L", rate=0)],
   abilities=[securitron("The Securitron", "It", "Securitrons possess front-facing visual sensors and move on a single tire, increasing the difficulty of skill tests to balance or remain upright by 1. They are also fitted with a CRT monitor that can display a single image, voice modulator system, a printer, and access to the Lucky 38 security network."),
              IMMUNE_ALL("The Securitron", "its"), SEC_LET_RIP("the Securitron")],
   salvage="A destroyed Securitron can be salvaged with a successful INT + Science test at difficulty 1. This yields 3CD fusion cells, 6+2CD 9mm rounds, and 2 uncommon materials.",
   description="A technological marvel, the RobCo security model 2060-B was designed with combat in mind. Its thick armor plating, in-built submachine gun, and Gatling laser are the least advanced defensive inclusions in the robot's design, with additional features locked behind internal software limitations. Used by Mr. House as a private security force, Securitrons patrol the Strip, breaking up criminal activities, dissuading roughians, and disintegrating anyone House deems a threat to HIS city. On rare occasions, Securitrons can be spotted in the Wasteland, occasionally working alongside their masters' erstwhile allies in the NCR to both strengthen their alliance and ensure their forces are pointed in the right direction. The software limitations of the Mk I OS drivers are currently the only thing preventing the Securitrons from being considered a far more serious threat, but rumour is that moves are being made that may change that.")

CRT = "He possesses front-facing visual sensors and moves on a single tire, increasing the difficulty of skill tests to balance or remain upright by 1. He is also fitted with a CRT monitor that displays the charming face of a cigarette-smoking cowboy, voice modulator system, a printer, and access to the Lucky 38 security network."
ch(name="Victor", lvl=7, type=2, keywords=["Robot"], xp=104, family=RB,
   special=[9, 7, 7, 5, 8, 5, 5],
   skills={"athletics": 3, "repair": 2, "science": 2, "smallGuns": 4, "speech": 4, "survival": 2, "unarmed": 4},
   tags=["Small Guns", "Speech", "Unarmed"],
   health=19, initiative=14, defense=1, carry=240, melee_bonus=2, luck=None,
   phys=3, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Securitron Claws", "STR", "Melee Weapons", 13, 5, "Physical"), SMG9, GATLING("PER", "Energy Weapons", 7)],
   abilities=[securitron("Victor", "He", CRT), IMMUNE_ALL("Victor"), SEC_LET_RIP("Victor")],
   salvage="Once destroyed, Victor can be salvaged with a successful INT + Science test at difficulty 1. This yields 3CD fusion cells, 6+2CD 9mm rounds, 1CD Missiles, and 2 uncommon materials.",
   description="A friendly face in Goodsprings, Victor has been a part of the frontier town since before it was founded—much to the confusion of the current residents. In truth, Victor sits at the very edge of the Lucky 38 security network's range and operates mostly free of the direct orders of Mr. House thanks to his unique programming. With the pseudo-independence he enjoys, Victor spends much of his time circling the town, making small trips into the Wasteland, and otherwise remaining separate from the townsfolk. Though unknown to those around him, and possibly Victor himself, Mr. House can still make use of the Securitron's systems at his discretion, though the link is more unstable due to distance")

ch(name="Yes Man", lvl=10, type=3, keywords=["Robot"], xp=222, family=RB,
   special=[9, 7, 7, 6, 10, 5, 10],
   skills={"barter": 5, "repair": 4, "science": 5, "smallGuns": 5, "speech": 5, "unarmed": 4},
   tags=["Barter", "Science", "Small Guns", "Speech"],
   health=27, initiative=16, defense=1, carry=240, melee_bonus=2, luck=None,
   phys=3, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Securitron Claws", "STR", "Melee Weapons", 9, 5, "Physical"), SMG9, GATLING("PER", "Energy Weapons", 7)],
   abilities=[securitron("Yes Man", "He", CRT), IMMUNE_ALL("Yes Man"), SEC_LET_RIP("Yes Man"),
              ab("Yes Man", "Yes Man's programming makes it impossible for him to refuse any request. All Speech skill tests against Yes Man have a difficulty of 0, though he will not obey any permanently self-destructive orders. In addition, if Yes Man is destroyed, his programming will automatically upload to another active Securitron connected to the Lucky 38 security network—replacing their statistics with his own.")],
   salvage="Once destroyed, Yes Man can be salvaged with a successful INT + Science test at difficulty 1. This yields 3CD fusion cells, 6+2CD 9mm rounds, 1CD Missiles, and 2 uncommon materials.",
   description="Benny's (pg. 118) ace in the hole, Yes Man is a reprogrammed Securitron 'repossessed' from Mr. House by Benny. Thanks to a well-placed pulse grenade, Benny was able to yank some wires and, with the help of a Follower of the Apocalypse named Emily, reprogram the Securitron into a far more helpful state. With a new program, Yes Man was created, the most personable Securitron on the Strip. With a total inability to refuse requests written into his code and full access to The Lucky 38's entire network of data, Benny is able to use Yes Man to get the lowdown on all Mr. Houses' plans and activities. Although Yes Man is—of course—all too happy to help with anything asked of him, something in the tone of his voice, the turn of his phrase, suggests that there may be a deeper plan processing behind that smiling face.")

ch(name="Boomer", lvl=10, type=1, keywords=["Human"], xp=74, family=TRIBES, family_text=TRIBES_TEXT,
   special=[6, 8, 9, 4, 6, 6, 4],
   skills={"bigGuns": 5, "explosives": 5, "pilot": 3, "smallGuns": 4, "repair": 2, "throwing": 1}, tags=["Big Guns", "Explosives"],
   health=19, initiative=14, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=2, enrg=1, rads=2, pois=0, loc=L((2, 0, 0), (2, 1, 2), (2, 1, 2), (2, 1, 2)),
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 6, 2, "Physical"),
            atk("Missile Launcher", "END", "Big Guns", 14, 11, "Physical", qualities=["Blast", "Two-Handed"], rng="L", rate=0)],
   abilities=[ab("The Biggest Boom", "If it doesn't explode, it should. If it does, the explosion can always be bigger. When attacking with a weapon possessing the Blast quality, the Boomer may re-roll up to 3CD when dealing damage."),
              ab("Flight Training", "Thanks to significant training in simulations, the Boomers have refined their skills with aircraft; even though none have actually taken to the skies yet. A Boomer may ignore the first complication generated in a scene when performing a Pilot skill test.")],
   items=["Boomer outfit", "Army helmet", "Missile Launcher", "2+1CD Missile", "Wealth 2"],
   description="Those who try to meet with the isolationist tribe of Boomers out in Nellis Air Force base tend to receive their traditional greeting: a 155mm HE shell fired at their feet. From behind the fences of their home, the Boomers have never struggled to make their opinions known to the savages beyond, so long as those opinions need to be expressed within artillery range.")

ch(name="King Gang Member", lvl=4, type=1, keywords=["Human"], xp=31, family=TRIBES, family_text=TRIBES_TEXT,
   special=[6, 5, 5, 6, 4, 7, 4],
   skills={"athletics": 2, "meleeWeapons": 3, "smallGuns": 3, "speech": 2, "survival": 1, "unarmed": 1}, tags=["Melee Weapons", "Small Guns"],
   health=9, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=L((0, 0), (1, 1), (1, 1), (1, 1)),
   attacks=[atk("Switchblade", "STR", "Melee Weapons", 9, 3, "Physical", ["Piercing 1"], ["Concealed", "Debilitating"]),
            atk("10mm Pistol", "AGI", "Small Guns", 10, 4, "Physical", qualities=["Close Quarters", "Reliable"], rng="C", rate=2)],
   abilities=[ab("A King in His Own Right", "The Kings believe in helping others out, so long as no one steps on anyone else. Whenever a King Assists a skill test, they may re-roll 1d20."),
              let_rip("a King", "10mm Pistol", 2, 6)],
   items=["King's outfit", "Switchblade", "10mm Pistol", "8+4CD 10mm ammo", "Wealth 1"],
   description="Freeside is a melting pot, always has been. People from all over come up short and find themselves in the ghetto. Trouble is common, but thankfully for the shook-up masses, they got lucky. Sporting the finest jailhouse rock threads, The Kings make sure that things will be all right so long as people stick together.")

ch(name="Powder Ganger", lvl=3, type=1, keywords=["Human"], xp=24, family=TRIBES, family_text=TRIBES_TEXT,
   special=[6, 7, 6, 4, 4, 6, 4],
   skills={"athletics": 2, "explosives": 3, "lockpick": 2, "meleeWeapons": 3, "sneak": 2, "smallGuns": 3}, tags=["Explosives", "Small Guns"],
   health=9, initiative=13, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 6, 2, "Physical"),
            atk("Sledgehammer", "STR", "Melee Weapons", 9, 5, "Physical"),
            atk("Single Shotgun", "AGI", "Small Guns", 9, 4, "Physical", ["Spread"], ["Two-Handed"], "M", 0),
            atk("Dynamite", "PER", "Explosives", 10, 5, "Physical", qualities=["Blast", "Thrown"], rng="M")],
   abilities=[ab("Riot!", "The Powder Ganger succeeded in the NCRCF in the same way all riots succeed, by rapidly overwhelming their foe. Whenever a Powder Ganger causes an enemy to suffer an Injury, another Powder Ganger within close range may immediately make a Move action."),
              ab("Fire in the Hole", "Once per combat, when a Powder Ganger picks a zone to attack with an explosive weapon, one Powder Ganger in that zone may immediately make a Move action into an adjacent zone.")],
   items=["Powder Ganger outfit", "Sledgehammer", "Single shotgun", "4+2CD 20. Gauge shotgun shells", "1+1CD Dynamite"],
   description="The escapees from the NCRCF, casting off their chain-gang accessories in favor of more explosive attire. Not a single group, but the name of several different gangs spreading across the Mojave under different leaders, the Powder Gangers are a new threat eager to make their presence known.")

ch(name="Marcus", lvl=20, type=3, keywords=["Super Mutant"], xp=432, family=SM, family_text=SM_TEXT,
   special=[12, 6, 12, 7, 9, 6, 6],
   skills={"athletics": 3, "bigGuns": 5, "energyWeapons": 5, "meleeWeapons": 3, "smallGuns": 3, "speech": 5, "survival": 3, "unarmed": 5},
   tags=["Big Guns", "Energy Weapons", "Speech", "Unarmed"],
   health=38, initiative=16, defense=1, carry=270, melee_bonus=3, luck=6,
   phys=9, enrg=9, rads=IMM, pois=IMM, loc=L((2, 2), (9, 9), (9, 9), (9, 9)),
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 17, 6, "Physical", ["Vicious"])],
   abilities=[ab("Action Packed", "Marcus begins each scene with a personal pool of 4 Action Points, which he may spend instead of drawing from other sources."),
              ab("Immune (Disease, Poison, Radiation)", "Marcus cannot suffer damage or effects from his listed immunities."),
              ab("Barbarian", "+2 to Physical and Energy damage resistance (included)."),
              ab("Leader of Mutants", "Marcus is a respected leader of his kind, able to fall back on his years of service with the Unity to direct the tactics of those he fights with. As a major action, Marcus can order a Super Mutant character allied to him and within Medium range to immediately perform a major action. Marcus assists that action using CHA + Speech."),
              ab("Legendary Boxer", "Marcus's proficiency in hand-to-hand combat is both known and feared. He generates one success on any Unarmed test. When he Mutates, he generates two successes instead.")],
   items=["Marcus's armor (Buttressed heavy raider armor set)", "x2 Antidote", "Wealth 3"],
   description="Mayor of Jacobstown, Marcus dreams of a Wasteland where his people are treated like any other; where the craft of the Super Mutant is known more than their violence. Though he is more than aware this is a tall ask, perhaps even an impossible one, his many years in the Wasteland have tempered his views. Marcus' ideals are a curious mixture of syncretism and those once held by the Unity; that society needs to step past conflict and war to find peace in a world that is set against them. These views have been challenged time and time again by the destructive nature of humanity, and more recently by the actions of his Nightkin cousins, but the decades haven't yet eroded his hope in people's better angels. Now he oversees Jacobstown, working with a human scientist to try and discover a cure for schizophrenia affecting many of his people, another step on the path to a better life.")

ch(name="Supreme Commander Tabitha", lvl=20, type=2, keywords=["Super Mutant"], xp=288, family=SM, family_text=SM_TEXT,
   special=[12, 8, 10, 6, 3, 8, 5],
   skills={"athletics": 3, "bigGuns": 3, "explosives": 3, "meleeWeapons": 5, "sneak": 5, "smallGuns": 5, "speech": 3, "survival": 2},
   tags=["Melee Weapons", "Sneak", "Small Guns"],
   health=35, initiative=18, defense=1, carry=270, melee_bonus=3, luck=3,
   phys=6, enrg=6, rads=IMM, pois=IMM, loc=L((2, 2), (6, 6), (2, 2), (2, 2)),
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 17, 6, "Physical", ["Vicious"]),
            atk("Tabitha's Super Sledge", "STR", "Melee Weapons", 17, 12, "Physical", ["Breaking"], ["Two-Handed"])],
   abilities=[ab("Aggressive", "Tabitha is quick to action when she finds a target. When Tabitha enters a scene, immediately generate 1 AP. If Tabitha is an ally, then this goes into the group pool. If she is an enemy, it goes into the GM's pool."),
              ab("Immune (Poison, Radiation)", "Tabitha cannot suffer damage or effects from her listed immunities."),
              ab("Barbarian", "+2 to Physical and Energy damage resistance (included)."),
              ab("Stealth Boy", "Tabitha is addicted to Stealth Boys. She may spend 2 AP to activate one and become invisible for 3 rounds. During this time, enemies add +2 to the difficulty of all tests to spot Tabitha, and her attacks gain the Vicious damage effect. Her defense is also increased by +2 for the duration."),
              ab("Unhinged Killer", "Tabitha's unchecked rage and history of combat make her a deeply dangerous combatant up close. She deals an additional +3CD damage with her Super Sledge. When she Mutates, Tabitha attacks faster and may purchase the Additional Major Action AP spend for 1 AP instead of 2. As long as that major action is used to attack with her Super Sledge, she does not suffer the increase in difficulty for this attack.")],
   items=["Tabitha's outfit (Hardened raider chest piece)", "Tabitha's Super Sledge", "Black Mountain keys", "Stealth boy", "Wealth 3"],
   description="A Nightkin who once served under the Master, Tabitha has fallen victim to the mental degeneration common to her kind. Her personality is split between her own and that of 'Rhonda', who is a self-protective delusion named after her currently damaged Mr. Handy companion. After the Unity's collapse, Tabitha took to wandering the Wasteland, leaping to the defense of any Super Mutant she found suffering persecution at the hands of humans. This has bought her, and then cemented, the loyalty of many second-generation mutants. It was during these travels that Tabitha came into contact with the Mr. Handy Rhonda, a robot she grew close to and came to consider a friend. The eventual loss of that companion was one of many blows that fractured her mind. After settling into Black Mountain alongside Marcus, the advanced state of her illness, combined with a reinforced hatred of humanity, caused a split between the two, splintering the settlement. Now, suffering from delusions of grandeur, Tabitha loudly proclaims both her and the State of Utobitha's importance and superiority over the airwaves, ordering that any humans entering the Black Mountain are to be killed on sight.")
