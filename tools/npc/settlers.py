# Settler's Guide NPCs (sourcebook 3, 0030): settlers, Minutemen, NCR and
# the Railroad. "Melee" in a character's test is Melee Weapons.
from core_creatures import atk, ab
from core_factions import L

P = []
def ch(**k): P.append(k)

def unarmed(tn, dmg): return atk("Unarmed Strike", "STR", "Unarmed", tn, dmg, "Physical")
def gun_bash(tn, dmg): return atk("Gun Bash", "STR", "Melee Weapons", tn, dmg, "Physical", ["Stun"], ["Two-Handed"])
def pistol10(tn): return atk("10mm Pistol", "AGI", "Small Guns", tn, 4, "Physical", qualities=["Close Quarters", "Reliable"], rng="C", rate=2)
def pipe_gun(tn, unreliable=True): return atk("Pipe Gun", "AGI", "Small Guns", tn, 3, "Physical", qualities=["Close Quarters"] + (["Unreliable"] if unreliable else []), rng="C", rate=2)
def pistol44(tn): return atk(".44 Pistol", "AGI", "Small Guns", tn, 6, "Physical", ["Vicious"], ["Close Quarters"], "C", 1)
def combat_rifle(tn): return atk("Combat Rifle", "AGI", "Small Guns", tn, 5, "Physical", qualities=["Two-Handed"], rng="M", rate=2)
def combat_knife(tn, dmg): return atk("Combat Knife", "STR", "Melee Weapons", tn, dmg, "Physical", ["Piercing 1"])
def let_rip(who, gun, rate, total): return ab("Let Rip", f"Once per combat, {who} may 'let rip' with a volley from their {gun}. This adds the weapon's Fire Rate of {rate} to the weapon's damage for a single attack (for {total}CD total).")
ARMOR1 = L((0, 0), (1, 1), (1, 1), (1, 1))
NONE = None
def contacts(who, they="they", their="their"): return ab("Railroad Contacts", f"{who} has connections with Railroad operatives. {they.capitalize()} can pass along coded messages to other Railroad contacts, written or verbal, without arousing suspicion by making a CHA + Speech test with a difficulty of 2. If successful, {they} can pass along {their} message without being discovered.")

S, M, N, R = "Settlers", "Minutemen", "NCR", "Railroad"

ch(name="Carpenter", lvl=4, type=1, keywords=["Human"], xp=31, family=S,
   special=[6, 5, 5, 5, 8, 4, 4],
   skills={"athletics": 2, "barter": 2, "meleeWeapons": 3, "repair": 4, "science": 1, "smallGuns": 1, "survival": 2, "unarmed": 1},
   tags=["Melee Weapons", "Repair"],
   health=9, initiative=9, defense=1, carry=230, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARMOR1,
   attacks=[unarmed(7, 2), atk("Lead Pipe", "STR", "Melee Weapons", 9, 4, "Physical"), pistol10(5)],
   abilities=[ab("Carpentry", "If tasked with building structures or furnishing at a settlement (see Chapter 2: Settlements, p.34), the carpenter can reduce time to build by 1 day (to a minimum of 1). They may only work on one project at a time. If the carpenter aids repair tests related to carpentry, they reduce the difficulty of the test by 1 (to a minimum of 1)."),
              let_rip("the Carpenter", "10mm Pistol", 1, 6)],
   items=["Road Leathers", "Lead Pipe", "10mm Pistol", "Wealth 1"],
   description="Most wastelanders can hammer a nail, but having the knowledge to build stable structures and furnishings is an essential skill for any settlement wanting to survive long-term in the wasteland. A talented carpenter can be the difference between a rundown settlement that constantly needs costly repairs and a comfortable homestead that requires minimal long-term upkeep.")

ch(name="Doctor", lvl=4, type=1, keywords=["Human"], xp=31, family=S,
   special=[5, 6, 5, 6, 8, 4, 3],
   skills={"barter": 2, "medicine": 4, "meleeWeapons": 1, "science": 3, "smallGuns": 1, "speech": 2, "survival": 2, "unarmed": 1},
   tags=["Medicine", "Science"],
   health=9, initiative=10, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[unarmed(6, 2), atk("Scalpel", "STR", "Melee Weapons", 6, 2, "Physical", qualities=["Concealed"]), pistol10(5)],
   abilities=[ab("Medical Training", "If working at a clinic, medical center, or chems store (see Chapter 2: Settlements, Stores, p.49) in a settlement the Doctor uses their INT and Medicine skills in place of the location's assumed vendor attributes. When taking the First Aid action, the Doctor reduces the difficulty by 1 (to a minimum of 1)."),
              ab("Scrubs", "By simply feeling smarter while wearing a lab coat, the doctor re-rolls 1d20 on INT based skill tests."),
              let_rip("the Doctor", "10mm Pistol", 2, 6)],
   items=["Lab Coat", "Scalpel", "10mm Pistol", "Wealth 1"],
   description="Between dangerous mutated creatures, raiders, and radiation, it's easy to pick up a few cuts and scrapes—or worse. Having a doctor on hand helps keep a settlement's population healthy. They also generate income by charging for medical services or selling surplus supplies to travelers and visitors. A doctor on call is an attractive asset for those considering making a new township their home.")

ch(name="Farmer", lvl=4, type=1, keywords=["Human"], xp=31, family=S,
   special=[6, 5, 7, 5, 5, 5, 4],
   skills={"athletics": 2, "barter": 2, "meleeWeapons": 2, "science": 2, "smallGuns": 1, "survival": 3, "unarmed": 1},
   tags=["Barter", "Survival"],
   health=11, initiative=10, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARMOR1,
   attacks=[unarmed(7, 2),
            atk("Handy Rock", "AGI", "Throwing", 7, 2, "Physical", ["Vicious"], ["Thrown"], "C"),
            atk("Hunting Rifle", "AGI", "Small Guns", 6, 6, "Physical", ["Piercing 1"], ["Two-Handed"], "M", 0)],
   abilities=[ab("Crop Farmer", "When tending to crops in a settlement, farmers may attend to an additional two crops per day."),
              ab("Animal Husbandry", "The farmer doubles the amount of items gained from a slain animal when they make a successful END + Survival tests for butchery.")],
   items=["Tough Clothing", "Handy Rock", "Hunting Rifle", "Wealth 1"],
   description="Keeping people fed is a sure way to maintain a settlement's happiness and longevity. Farmers know how to tend to the crops that grow in the wasteland's irradiated soil, rear animals, and ensure a good yield of food and materials from both. Having someone who can make the most out of a settlement's resources this way ensures residents have ample supplies with enough spare to trade.")

ch(name="Mama Murphy", lvl=6, type=3, keywords=["Human"], xp=135, family=S,
   special=[4, 10, 7, 8, 9, 6, 8],
   skills={"athletics": 1, "barter": 3, "bigGuns": 1, "lockpick": 1, "medicine": 4, "meleeWeapons": 2, "science": 1, "smallGuns": 2, "speech": 4, "survival": 3, "unarmed": 1},
   tags=["Barter", "Medicine", "Speech", "Survival"],
   health=25, initiative=20, defense=1, carry=210, melee_bonus=None, luck=8,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[unarmed(5, 2)],
   abilities=[ab("The Sight", "Once per week, Mama Murphy can induce a trance like state with the use of Jet, Buffout, Mentats, Med-X, or Psycho and describe a vision of the past, present or future (GMs choice). To request this of Mama Murphy the player must have a reputation of 4 or more with the settlement she resides in or a succeed a CHA + Speech test with a difficulty of 3, and must provide one of the listed chems. Each time Mama Murphy uses the sight after the 4th time, roll 1CD. On an Effect, she describes a final vision and then dies from an overdose of chems.")],
   options=[ab("Using Mama Murphy's Sight", "While Mama Murphy's sight might seem like an easy way for players to get more information about the goings on of the wasteland, it is wise to remember that use of the sight can eventually cause her death. Alongside this, the sight does not always give Mama Murphy a straightforward vision. Her descriptions should have a few specifics that the players might recognize—now or in the future—but cryptic enough to give a sense of mystery. In order to impress upon the players the risks and potential consequences of asking Mama Murphy to use the sight consider the following: Other settlers asking the players not to give Mama Murphy chems, fearing for her health, or worse threatening them that they'll be held responsible if something goes wrong. Loss of settlement reputation if the players are seen giving Mama Murphy doses of chems, or reputation loss if she overdoses after a vision. Consider how companions or beloved NPCs might react to the players taking advantage of such powers and how that affects their relationship. Do they believe Mama Murphy has a gift? Where do they stand morally on players encouraging her to use it? If they don't believe, do they see the players as contributing to an old woman's potentially deadly addiction?")],
   items=["Beaded Blazer (Casual Clothing)", "Wealth 1"],
   description="Mama Murphy is an older woman from the town of Quincy who fled along with Preston Garvey and other survivors of the Quincy Massacre. While little is known about her younger years, she claims to have once been a formidable fighter who earned the name \"Murphy the Madwoman,\" but much of this fighting and violent nature is unseen in her later years. What makes Mama Murphy stand out from most other wastelanders is her apparent ability as a seer. Using chems, she can induce a trance-like state where she can perceive things happening elsewhere, as well as both past and future events. While her visions are not always direct, and she is not always able to tell if she is looking into the past, present, or future, she often relays what she sees to the people closest to her to try and forewarn or protect them.")

ch(name="Resident Militia", lvl=6, type=1, keywords=["Human"], xp=45, family=S,
   special=[6, 6, 5, 5, 6, 6, 4],
   skills={"athletics": 1, "bigGuns": 1, "energyWeapons": 2, "explosives": 1, "meleeWeapons": 3, "smallGuns": 3, "sneak": 1, "survival": 1, "throwing": 1, "unarmed": 2},
   tags=["Melee Weapons", "Small Guns"],
   health=11, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARMOR1,
   attacks=[unarmed(8, 2), atk("Tire Iron", "STR", "Melee Weapons", 9, 3, "Physical"),
            atk("Long Bolt-Action Pipe Rifle", "AGI", "Small Guns", 9, 5, "Physical", ["Piercing 1"], ["Two-Handed", "Unreliable"], "M", 0)],
   abilities=[ab("Militia", "When the militia fight on the grounds of their own settlement, any tests to navigate difficult terrain and spot dangers or hazards are reduced by 1 to a minimum of 1.")],
   items=["Road Leathers", "Tire Iron", "Long Bolt-Action Pipe Rifle (Pipe Bolt-Action with Long Barrel and Full Stock)", "Wealth 1"],
   description="The core of a settlement's defense, a resident militia keeps order on the streets and trouble out. The number of active militia members greatly depends on the population size. In smaller camps and towns, there may be no formal group given this title—it is left to residents who can fight to step up when threats come knocking. This force is usually more regulated in larger townships or small cities to ensure a hierarchy and chain of command. Regardless of their training, these individuals bravely step up to protect others from danger.")

ch(name="Settlement Leader", lvl=6, type=2, keywords=["Human"], xp=90, family=S,
   special=[6, 7, 6, 8, 7, 6, 5],
   skills={"athletics": 1, "barter": 3, "bigGuns": 2, "meleeWeapons": 2, "repair": 1, "smallGuns": 2, "speech": 4, "survival": 3, "unarmed": 2},
   tags=["Barter", "Speech", "Survival"],
   health=17, initiative=15, defense=1, carry=210, melee_bonus=None, luck=3,
   phys=2, enrg=2, rads=0, pois=0, loc=L((0, 0), (2, 2), (2, 2), (2, 2)),
   attacks=[unarmed(10, 2), pistol44(8)],
   abilities=[ab("Good First Impression", "Due to their smart clothing and demeanor, the settlement leader may re-roll a single d20 on one CHA-based skill test they make each scene."),
              ab("Local Leader", "The leader is able to establish supply lines between nearby friendly settlements."),
              let_rip("the Settlement Leader", ".44 Pistol", 1, 7)],
   options=[ab("Local Leader Perks", "Depending on your needs, you may wish to increase the rank of the local leader perk of the settlement leader. Alternatively, you can grant this perk to any other NPC that has a leadership role in your chosen settlement.")],
   items=["Formal Clothing (Ballistic Weave)", ".44 Pistol", "Wealth 2"],
   description="Some settlements have one, others have several, but every settlement has at least one person working to ensure the community's best interests. Settlement leaders can be voted into their positions, assume them by force, or fall into the role unintentionally. They bear the responsibility for the settlement's people, prosperity, and dealings with the world outside its walls. The role also attracts less savory folks, who would seek to use the influence and power such a position comes with for their own selfish agendas.")

ch(name="Tinkerer", lvl=4, type=1, keywords=["Human"], xp=31, family=S,
   special=[5, 6, 5, 5, 7, 5, 4],
   skills={"barter": 1, "explosives": 1, "meleeWeapons": 1, "repair": 4, "science": 3, "smallGuns": 2, "survival": 2, "unarmed": 1},
   tags=["Repair", "Science"],
   health=9, initiative=11, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=2, enrg=0, rads=0, pois=0, loc=L((2, 2), (2, 0), (2, 0), (2, 0)),
   attacks=[unarmed(6, 2), atk("Hooked Pipe Wrench", "STR", "Melee Weapons", 6, 4, "Physical"), pipe_gun(7, False)],
   abilities=[ab("Tinkering", "When making an INT + Repair test to install a mod to armor, clothing, or weapons, the tinkerer may attempt a mod which would normally require the first rank of a perk, without having the perk itself. The difficulty of the test is increased by 2."),
              ab("Hooked Pipe Wrench", "On successful attack, spend 2 AP to disarm the opponent, knocking one held weapon away."),
              let_rip("the Tinkerer", "Pipe Gun", 2, 5)],
   items=["Utility Coveralls", "Welder's Visor", "Hooked Pipe Wrench", "Bull Barrel Pipe Gun", "Wealth 1"],
   description="Some folks love to step outside the box and see potential in the world around them, trying to build something new from the old. Tinkerers take scrap, junk, and broken items and repurpose them into something useful. Occasionally, these people may also be weaponsmiths or armorers experimenting with new modifications or chemists mixing up new concoctions of the wasteland's favorite chems.")

def commander(who, soldier): return ab("Commander", f"Once per round, {who} can use their action to grant {soldier} under their command an additional action of their choosing. If that action requires a test, the {soldier.split()[-1]} gains an additional 1d20 to the roll.")

ch(name="Minuteman General", lvl=7, type=2, keywords=["Human"], xp=104, family=M,
   special=[5, 7, 7, 7, 7, 8, 5],
   skills={"barter": 1, "bigGuns": 2, "energyWeapons": 5, "meleeWeapons": 2, "repair": 1, "smallGuns": 2, "speech": 3, "throwing": 1, "unarmed": 1},
   tags=["Energy Weapons", "Small Guns", "Speech"],
   health=19, initiative=17, defense=1, carry=200, melee_bonus=None, luck=3,
   phys=2, enrg=3, rads=0, pois=0, loc=L((0, 0), (2, 3), (2, 3), (2, 3)),
   attacks=[unarmed(6, 2), gun_bash(7, 3),
            atk("Laser Musket", "PER", "Energy Weapons", 12, 6, "Energy", ["Piercing 1"], ["Two-Handed"], "M")],
   abilities=[commander("the Minuteman General", "a Minuteman"),
              ab("Laser Musket", "Firing a Three-Crank laser musket consumes three shots of ammunition each time it is fired. You may reduce the number of shots consumed, reducing the damage by -1CD for each shot consumed fewer than normal (to a minimum of 4CD damage and 1 shot consumed.")],
   items=["Military Fatigues with Ballistic Weave", "Three-Crank Laser Musket", "Wealth 3"],
   description="A prestigious title reserved for only a select few. Minutemen generals are among the upper echelons of the militia. They have the power to control whole sections of the organization's forces and make decisions about the direction and future of the Minutemen—affecting the lives of its members and the settlements in their care in significant ways.")

ch(name="Minuteman Recruit", lvl=4, type=1, keywords=["Human"], xp=31, family=M,
   special=[6, 6, 5, 6, 5, 5, 4],
   skills={"athletics": 1, "energyWeapons": 2, "medicine": 1, "meleeWeapons": 1, "repair": 1, "smallGuns": 2, "sneak": 1, "speech": 1, "survival": 2, "unarmed": 1},
   tags=["Small Guns", "Survival"],
   health=9, initiative=11, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARMOR1,
   attacks=[unarmed(7, 2), atk("Laser Pistol", "PER", "Energy Weapons", 8, 4, "Energy", ["Piercing 1"], ["Close Quarters"], "C", 2)],
   abilities=[let_rip("the Minuteman Recruit", "Laser Pistol", 2, 6)],
   items=["Minuteman Outfit (Tough Clothing)", "Laser Pistol", "Wealth 1"],
   description="Minutemen come from all walks of life. Some already have ample combat experience and are used to the dangers of the wasteland, while others are inspired by the militia's vision of a better Commonwealth, volunteering despite having little in the way of training or skill. Recruits are outfitted with a uniform and a weapon, and are trained under the instruction of veteran Minutemen.")

ch(name="Minuteman Veteran", lvl=7, type=1, keywords=["Human"], xp=52, family=M,
   special=[6, 6, 5, 6, 5, 7, 4],
   skills={"athletics": 1, "energyWeapons": 4, "medicine": 1, "meleeWeapons": 1, "repair": 1, "smallGuns": 2, "sneak": 1, "speech": 2, "survival": 2, "unarmed": 1},
   tags=["Energy Weapons", "Small Guns"],
   health=12, initiative=13, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARMOR1,
   attacks=[unarmed(7, 2), gun_bash(7, 3),
            atk("Laser Musket", "PER", "Energy Weapons", 10, 5, "Energy", ["Piercing 1"], ["Two-Handed"], "M")],
   abilities=[ab("Laser Musket", "Firing a laser musket consumes two shots of ammunition each time it is fired. Each capacitor mod for the laser musket increases the damage and the number of shots consumed. You may reduce the number of shots consumed, reducing the damage by -1CD for each shot consumed fewer than normal (to a minimum of 4CD damage and 1 shot consumed.")],
   items=["Minuteman Outfit (Tough Clothing)", "Laser Musket", "Wealth 1"],
   description="Their time serving the community allows veterans of the militia a chance to form strong bonds and relationships within their organization and the locales they frequent. Veteran Minutemen are likely to have traveled the Commonwealth extensively—at least between the settlements they are sent to protect—and are involved in training and onboarding recruits.")

ch(name="Preston Garvey", lvl=7, type=3, keywords=["Human"], xp=156, family=M,
   special=[6, 9, 7, 9, 7, 8, 7],
   skills={"athletics": 1, "barter": 1, "energyWeapons": 5, "medicine": 1, "meleeWeapons": 1, "repair": 1, "smallGuns": 3, "sneak": 2, "speech": 4, "survival": 2, "unarmed": 1},
   tags=["Energy Weapons", "Small Guns", "Speech", "Survival"],
   health=28, initiative=21, defense=1, carry=210, melee_bonus=None, luck=7,
   phys=2, enrg=3, rads=0, pois=0, loc=L((0, 0), (2, 3), (2, 3), (2, 3)),
   attacks=[unarmed(7, 2), gun_bash(7, 3),
            atk("Preston's Laser Musket", "PER", "Energy Weapons", 13, 6, "Energy", ["Piercing 1", "Spread"], ["Accurate", "Two-Handed"], "L")],
   abilities=[ab("Preston's Laser Musket", "Firing Preston's laser musket consumes three shots of ammunition each time it is fired. You may reduce the number of shots consumed, reducing the damage by -1CD each time to a minimum of 4CD damage and 1 shot consumed. Preston's Laser Musket is modded with a Beam Focuser, a Short Scope, and a Three-crank Capacitor.")],
   items=["Colonial Duster Outfit (Military Fatigues with Ballistic Weave)", "Minuteman Hat (Formal Hat)", "Preston's Laser Musket", "Wealth 2"],
   description="Preston Garvey is the leader of the volunteer militia group known as the Minutemen. One of the few remaining Minutemen left after the Quincy Massacre, Preston is well known to many settlements he works to defend and bring into the Minutemen's fold. He is determined and values the lives of those under his command and the safety of the Commonwealth's settlements above all else. He is keen to recruit those of a like mind with the bravery to defend the Commonwealth's residents against threats, regardless of their origin.")

NCR_ARMOR = L((2, 2), (2, 2), (0, 1), (0, 1))
def ncr_let_rip(who): return ab("Let Rip", f"Once per combat, the {who} may 'let rip' with a volley from either their 10mm Pistol or their Combat Rifle. In either case, this adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 6CD total for the 10mm Pistol, or for 7CD for the Combat Rifle).")

ch(name="NCR Recruit", lvl=6, type=1, keywords=["Human"], xp=45, family=N,
   special=[6, 6, 5, 6, 5, 5, 4],
   skills={"athletics": 1, "energyWeapons": 2, "medicine": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 3, "sneak": 1, "speech": 1, "survival": 1, "unarmed": 1},
   tags=["Small Guns", "Survival"],
   health=11, initiative=11, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=0, enrg=1, rads=0, pois=0, loc=L((2, 0), (0, 1), (0, 1), (0, 1)),
   attacks=[unarmed(7, 2), pistol10(8), gun_bash(8, 3),
            atk("Hunting Rifle", "AGI", "Small Guns", 8, 6, "Physical", ["Piercing 1"], ["Two-Handed"], "M", 0)],
   abilities=[let_rip("the NCR Recruit", "10mm Pistol", 2, 6)],
   items=["Military Fatigues", "Army Helmet", "10mm Pistol", "Combat Rifle", "Wealth 1"],
   description="With the NCR's ever-growing expansion, young recruits from all backgrounds join and fill the army's ranks. Often inexperienced, their training aims to teach them discipline, control and prepares them to face the dangers of the wasteland and to uphold the NCR's values when patrolling their territory.")

ch(name="NCR Sergeant", lvl=7, type=2, keywords=["Human"], xp=104, family=N,
   special=[7, 6, 7, 7, 6, 8, 5],
   skills={"athletics": 2, "bigGuns": 4, "meleeWeapons": 2, "smallGuns": 4, "speech": 2, "survival": 1, "throwing": 2, "unarmed": 2},
   tags=["Small Guns", "Speech", "Unarmed"],
   health=19, initiative=16, defense=1, carry=220, melee_bonus=1, luck=3,
   phys=2, enrg=2, rads=0, pois=0, loc=NCR_ARMOR,
   attacks=[unarmed(9, 3), pistol10(12), gun_bash(9, 4), combat_rifle(12), combat_knife(9, 4)],
   abilities=[commander("the NCR sergeant", "an NCR soldier"), ncr_let_rip("NCR Sergeant")],
   items=["NCR Sergeant Uniform (Military Fatigues)", "Combat Armor Helmet", "Combat Armor Chest Piece", "10mm Pistol", "Combat Rifle", "Combat Knife", "Wealth 3"],
   description="Commanders of small garrisons of troops or forward operating bases, sergeants occupy the middle ground in the NCR's hierarchy—senior enough to have a small company of soldiers under their command but not enough to avoid fieldwork, patrols, and certainly not enough to have the authority to command larger bases of operation.")

ch(name="NCR Trooper", lvl=7, type=1, keywords=["Human"], xp=52, family=N,
   special=[5, 6, 5, 5, 6, 7, 4],
   skills={"athletics": 2, "bigGuns": 2, "medicine": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 3, "sneak": 1, "speech": 1, "survival": 2, "throwing": 1, "unarmed": 1},
   tags=["Athletics", "Small Guns"],
   health=12, initiative=13, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=2, enrg=2, rads=0, pois=0, loc=NCR_ARMOR,
   attacks=[unarmed(6, 2), pistol10(10), gun_bash(7, 3), combat_knife(7, 3), combat_rifle(10)],
   abilities=[ncr_let_rip("NCR Trooper")],
   items=["Military Fatigues", "Combat Armor Helmet", "Combat Armor Chest Piece", "10mm Pistol", "Combat Rifle", "Combat Knife", "Wealth 2"],
   description="Troopers make up a large portion of the NCR's forces. Experienced soldiers who sit in the middle ranks, troopers are a mix of volunteers and conscripted soldiers. Their skill in a fight is formidable, especially when they evenly match or outmatch their opposition. Even when the numbers are less favorable, their military training helps balance the odds against less well-trained opponents like raiders or mercenary gangs.")

ch(name="Craig Boone", lvl=8, type=3, keywords=["Human"], xp=180, family=N,
   special=[8, 9, 7, 7, 7, 10, 5],
   skills={"athletics": 2, "bigGuns": 1, "explosives": 1, "medicine": 1, "meleeWeapons": 3, "repair": 1, "smallGuns": 4, "speech": 2, "survival": 4, "throwing": 1, "unarmed": 3},
   tags=["Melee Weapons", "Small Guns", "Survival", "Unarmed"],
   health=25, initiative=23, defense=2, carry=230, melee_bonus=1, luck=5,
   phys=1, enrg=1, rads=0, pois=0, loc=ARMOR1,
   attacks=[unarmed(11, 3), gun_bash(11, 4),
            atk("Boone's Scoped Hunting Rifle", "AGI", "Small Guns", 14, 6, "Physical", ["Piercing 1"], ["Two-Handed", "Accurate"], "L"),
            atk("Boone's Machete", "STR", "Melee Weapons", 11, 4, "Physical", ["Piercing 1"])],
   abilities=[ab("1st Recon Sniper", "When Boone takes the Aim minor action, he may make a ranged attack at one range further than a weapon's listed range without suffering a difficulty increase. Furthermore, Boone gains a bonus 1d20 when making tests that use PER to spot hidden targets.")],
   items=["Merc Grunt Outfit (Tough Clothing)", "1st Recon Beret and Sunglasses (Casual Hat)", "Boone's Scoped Hunting Rifle (Long Scope)", "Boone's Machete", "Wealth 2"],
   description="Retired NCR First Recon sniper and night watchman of the Mojave town of Novac, Craig Boone is a skilled but troubled individual. Despite his retirement, he still wears his red First Recon beret, which marks him as a talented sniper with incredible marksmanship skills. After ending his bloody and war-torn tour with the NCR military, Boone settled down in Novac with his wife, Carla. After an attack from Caesar's Legion soldiers, Carla was kidnapped. Boone left Novac for a time to search for his wife but returned without her. Direct, opinionated, and still holding a great deal of respect for the NCR and duty, Boone is slow to trust but incredibly loyal.")

ch(name="Railroad Informant", lvl=5, type=1, keywords=["Human"], xp=38, family=R,
   special=[5, 6, 5, 7, 6, 5, 4],
   skills={"barter": 2, "lockpick": 2, "meleeWeapons": 1, "repair": 1, "science": 1, "smallGuns": 1, "sneak": 2, "speech": 3, "survival": 1, "unarmed": 1},
   tags=["Lockpick", "Speech"],
   health=10, initiative=11, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[unarmed(6, 2), pipe_gun(6)],
   abilities=[contacts("The Railroad informant"), let_rip("the Railroad informant", "Pipe Gun", 2, 5)],
   items=["Casual Clothing", "Pipe Gun", "Wealth 1"],
   description="Not everyone who works with the Railroad are fully-fledged field operatives. Some are just informants passing on information they see, hear or come across as part of their daily lives. Though anyone could offer the Railroad information if they can be trusted, it takes a perceptive person to pick up on the fine details that could provide a breakthrough in getting synths to safety.")

ch(name="Railroad Spy", lvl=6, type=2, keywords=["Human"], xp=90, family=R,
   special=[5, 7, 6, 8, 7, 7, 5],
   skills={"athletics": 1, "lockpick": 3, "medicine": 1, "meleeWeapons": 2, "smallGuns": 2, "sneak": 3, "speech": 3, "survival": 2, "throwing": 1, "unarmed": 1},
   tags=["Lockpick", "Sneak", "Speech"],
   health=17, initiative=16, defense=1, carry=200, melee_bonus=None, luck=3,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[unarmed(6, 2), pistol44(9)],
   abilities=[contacts("The Railroad Spy"),
              ab("Railroad Spy", "The Railroad spy has access to a number of fully fleshed out cover identities equal to half their Charisma stat. Each cover identity includes a fake name, an appropriate set of clothing, weapons, tools, and other items in order to fit their cover story. They can move between these cover identities at any time providing they have access to their supplies. Recognizing a Railroad spy when they are undercover as one of their cover identities requires a successful PER or INT + Sneak test with a difficulty of 3."),
              let_rip("the Railroad spy", ".44 Pistol", 1, 7)],
   options=[ab("Spy Inventories", "Spies, by nature, take on the role best suited to their mission needs. The Railroad Spy stat block here is intended as a base line. When creating a Railroad Spy NPC, it is recommended that you customize the stat block with the weapons, clothing, and gear based on the role the spy is undertaking at the time. If you intend to have a Railroad Spy NPC regularly interact with your players, it is recommended that you spend some time preparing notes on their cover identities and the equipment related to each for ease of use.")],
   items=["Casual Clothing", ".44 Pistol", "Wealth 1"],
   description="The Railroad's spies are key players in any operation. While picking up information from informants is helpful, placing your operatives exactly where you want to uncover or cover up information, or strike at your enemy is invaluable. The Railroad's spies blend in well wherever they are placed and take their roles seriously. They can stay undercover for long periods and adopt new identities as easily as changing their clothes.")

ch(name="Deacon", lvl=8, type=3, keywords=["Human"], xp=180, family=R,
   special=[6, 9, 6, 9, 10, 8, 5],
   skills={"athletics": 2, "barter": 2, "lockpick": 3, "meleeWeapons": 1, "repair": 2, "science": 2, "smallGuns": 1, "sneak": 5, "speech": 4, "survival": 2, "unarmed": 2},
   tags=["Lockpick", "Sneak", "Speech", "Survival"],
   health=24, initiative=21, defense=1, carry=210, melee_bonus=None, luck=5,
   phys=1, enrg=1, rads=0, pois=0, loc=ARMOR1,
   attacks=[unarmed(8, 2), pipe_gun(9)],
   abilities=[contacts("Deacon", "he", "the"),
              ab("Master Railroad Spy", "Deacon has access to a number of cover identities equal to his Charisma stat. Each cover identity includes a fake name, an appropriate set of clothing, weapons, tools, and other items in order to fit their cover story. He can move between these cover identities at any time providing he has access to his supplies. Recognising Deacon as himself when he is undercover as one of his cover identities requires a successful PER or INT + Sneak test with a difficulty of 5."),
              ab("Let Rip", "Once per combat, Deacon may 'let rip' with a volley from his Pipe Gun. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 5CD total).")],
   options=[ab("Deacon's Inventory", "Deacon, like other Railroad spies, has access to several cover identities, complete with clothing, weapons and equipment to match. When using Deacon in your campaigns, it is recommended that you customize his inventory to suit the cover identity he is using when the players meet him. Deacon is presented in this stat block as himself, without the use of a cover identity.")],
   items=["Casual Clothing", "Road Leathers", "Pipe Gun", "1 Stimpak", "Wealth 2"],
   description="A man shrouded in mystery, Deacon's true past before he joined the Railroad is up for debate—even he admits he is dishonest, and the stories he tells differ. In some, he claims he helped found the Railroad; in others, he alludes to being its true leader. It's even possible Deacon is not his real name. What is known for sure is after a life of crime and running with an anti-synth gang in his younger years, Deacon's wife was revealed to be a synth. After killing his former gang members for attacking the couple, Deacon found himself joining the Railroad and the rest is history. He is a skilled combatant and an even better spy, able to instantly take on new identities and shadow people of interest over long periods reporting back to HQ on his observations.")
