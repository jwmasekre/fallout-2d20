# Settler's Guide NPCs, part 2 (sourcebook 3, 0031): Institute, caravans and
# traders, robots and turrets.
from core_creatures import IMM, atk, ab, imm_rad, imm_poi, little, keen, aggressive
from core_robots_mutants import robot, imm_dis
from core_factions import L
from settlers import unarmed, pistol10, pistol44, combat_rifle, let_rip

C = []
def cr(**k): C.append(k)
P = []
def ch(**k): P.append(k)

I, T, RB, TU = "Institute", "Caravans and Traders", "Robots", "Turrets"
def robot_set(n): return [robot(n), imm_poi(n), imm_rad(n), imm_dis(n)]
def night_vision(n): return ab("Night Vision", f"The {n} can see in complete darkness. It ignores all difficulty increases caused by dim light or darkness, and they may attempt skill tests that would normally be impossible in darkness.")
def self_destruct(n): return ab("Self-Destruct", f"If the {n} has both its arms or legs injured, or it has been reduced to half or fewer of its maximum HP, it will move towards the nearest enemy and use its major action to self-destruct. This self-destruct is an attack centered upon itself and destroys the {n} after it attempts this attack.")
def access(who): return ab("Institute Access", f"{who} can make use of teleporter technology to enter and leave the Institute as a major action.")
TRADE_PERKS = ab("Trade Perks", "Many of the NPCs in this section are traders and have perks granting them the ability to install higher grade modifications. You may need to increase or decrease the ranks of these perks to appropriately fit the NPC into your game to scale with the level of your player characters, and control the amount of modifications they have access to. Additionally, NPCs ignore the usual level requirements and restrictions for perks, but still require the listed minimum S.P.E.C.I.A.L attributes.")
def sal(n, yields): return f"Scavengers can salvage from a destroyed {n} with a successful INT + Science test with a difficulty of 1. This yields {yields}"

# --- characters ---------------------------------------------------------
ch(name="Institute Agent", lvl=7, type=2, keywords=["Human"], xp=104, family=I,
   special=[6, 7, 7, 6, 8, 7, 5],
   skills={"athletics": 1, "barter": 1, "energyWeapons": 3, "explosives": 1, "lockpick": 1, "meleeWeapons": 2, "pilot": 1, "repair": 1, "science": 4, "smallGuns": 2, "sneak": 1, "speech": 2},
   tags=["Energy Weapons", "Science", "Speech"],
   health=19, initiative=16, defense=1, carry=210, melee_bonus=None, luck=3,
   phys=0, enrg=0, rads=IMM, pois=0,
   attacks=[unarmed(6, 2), atk("Institute Laser", "PER", "Energy Weapons", 10, 3, "Energy", ["Burst"], ["Close Quarters", "Inaccurate"], "C", 3)],
   abilities=[access("The Institute Agent"),
              ab("Let Rip", "Once per combat, the Institute Agent may 'let rip' with a volley from their Institute Laser. This adds the weapon's Fire Rate of 3 to the weapon's damage for a single attack (for 6CD total). In addition, when they do this, they may hit additional targets with the Burst quality without spending ammo.")],
   items=["Teleportation Device", "Hazmat Suit", "Institute Laser", "Wealth 3"],
   description="Agents are the privileged few who get to undertake missions for the Institute above ground. Rarely seen in the Commonwealth, they usually accompany third parties the organization sometimes hires, or are themselves accompanied by hired mercenaries. Because these agents are generally skilled scientists and technicians, they are only used in the field when necessary—usually on high-profile missions where using a synth poses too much of a risk.")

ch(name="Institute Worker", lvl=4, type=1, keywords=["Human"], xp=31, family=I,
   special=[6, 5, 6, 5, 6, 5, 4],
   skills={"athletics": 2, "energyWeapons": 2, "medicine": 2, "repair": 3, "science": 2, "speech": 2, "unarmed": 1},
   tags=["Repair", "Science"],
   health=10, initiative=10, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[unarmed(7, 2)], abilities=[],
   items=["Institute Jumper (Casual Clothing)", "Wealth 1"],
   description="Workers are the synths and humans who provide most of the Institute's less skilled labor. They are treated as well as needed to keep them alive and healthy but are otherwise undervalued and replaced easily when required. Workers, especially synth workers, are often criticized by their higher-ups for low productivity or mistakes, sometimes leading to punishment of becoming unwilling test subjects in the Institute's experiments.")

ch(name="X6-88", lvl=13, type=3, keywords=["Synth"], xp=285, family=I,
   special=[8, 9, 10, 6, 9, 10, 4],
   skills={"athletics": 4, "energyWeapons": 4, "meleeWeapons": 3, "repair": 3, "science": 2, "smallGuns": 1, "sneak": 4, "speech": 2, "survival": 3, "throwing": 1, "unarmed": 3},
   tags=["Athletics", "Energy Weapons", "Sneak", "Survival"],
   health=31, initiative=23, defense=2, carry=230, melee_bonus=1, luck=4,
   phys=4, enrg=5, rads=IMM, pois=IMM, loc=L((0, 0), (4, 5), (4, 5), (4, 5)),
   attacks=[unarmed(11, 3),
            atk("X6-88's Institute Laser", "PER", "Energy Weapons", 13, 5, "Energy", ["Piercing 1", "Vicious", "Burst"], ["Close Quarters", "Inaccurate"], "C", 3),
            pistol10(5)],
   abilities=[ab("Third Generation Synth", "X6-88 can pass as human, and any attempt to inspect them reveals them to be human. Third Generation Synths can only be identified after death by the recovery of their Synth Component. A Third Generation Synth posing as a known figure gains a bonus 2d20 to any rolls relating to impersonating the individual, including recalling knowledge and expressing their mannerisms."),
              ab("Robot", "X6-88 is a robot. They are immune to the effects of starvation, thirst, and suffocation. They are also immune to Poison and Radiation damage. However, machines cannot use food and drink or other consumables, they do not heal naturally, and the Medicine skill cannot be used to heal them: damage to them must be repaired (Fallout: The Roleplaying Game Core Rulebook, p.34)"),
              ab("Immune to Poison", "X6-88 reduces all Poison damage suffered to 0 and cannot suffer any damage or effects from poison."),
              ab("Immune to Radiation", "X6-88 reduces all Radiation damage suffered to 0 and cannot suffer any damage or effects from radiation."),
              ab("Immune to Disease", "X6-88 is immune to the effects of all diseases, and they never suffer symptoms of disease."),
              access("X6-88")],
   items=["Courser Uniform (Heavy Synth Chest Piece, Leg Pieces and Arm Pieces)", "Patrolman Sunglasses", "Synth Component", "X6-88's Institute Laser (Institute Laser with Full Stock, Photon Agitator, Improved Barrel)", "Wealth 2"],
   description="Wearing patrolman sunglasses and a standard-issue courser uniform, X6-88 is a highly skilled Institute operative designed for the riskiest infiltration and combat missions. Dispatched from the Synth Retention Bureau to find and recover runaway synths, X6-88 is programmed to be determined, decisive, and deadly. His allegiance to the Institute is unquestionable thanks to his programming, and his robotic nature can be made obvious to some by the pattern and tempo of his speech.")

ch(name="Armorer", lvl=6, type=1, keywords=["Human"], xp=45, family=T,
   special=[6, 5, 5, 5, 7, 6, 4],
   skills={"athletics": 1, "barter": 3, "bigGuns": 1, "energyWeapons": 1, "lockpick": 1, "meleeWeapons": 1, "repair": 3, "smallGuns": 1, "speech": 2, "survival": 1},
   tags=["Barter", "Repair"],
   health=11, initiative=11, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=2, enrg=2, rads=0, pois=0, loc=L((0, 0), (2, 2), (2, 3), (2, 3)),
   attacks=[unarmed(6, 2), atk("Double-Barrel Shotgun", "AGI", "Small Guns", 7, 5, "Physical", ["Spread", "Vicious"], ["Inaccurate", "Two-Handed"], "C")],
   abilities=[ab("Armorer 2", "Unlocks up to rank 2 armor mods"),
              ab("Science! 1", "Unlocks up to rank 1 mods requiring the Science! Perk"),
              ab("Blacksmith 1", "Unlocks level 1 melee weapon mods")],
   options=[TRADE_PERKS],
   items=["Combat Chest Piece", "Sturdy Leather Legs", "Sturdy Leather Arms", "Double-Barrel Shotgun", "Wealth 2"],
   description="The wasteland is a harsh and unforgiving place to the unprotected. Armorers are the folks who ensure you're well outfitted against danger even when weapons fail. Most carry a good stock of basic armor and clothing and have the skills to patch up damage for a few caps. Specialists can offer modification or have unique skills and tools, like those needed to work on advanced tech, such as power armor.")

ch(name="Caravan Boss", lvl=9, type=2, keywords=["Human"], xp=134, family=T,
   special=[6, 7, 6, 9, 8, 6, 5],
   skills={"barter": 5, "lockpick": 1, "medicine": 1, "meleeWeapons": 2, "repair": 1, "science": 1, "smallGuns": 3, "sneak": 1, "speech": 5, "survival": 2, "unarmed": 1},
   tags=["Barter", "Small Guns", "Speech"],
   health=20, initiative=15, defense=1, carry=210, melee_bonus=None, luck=3,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[unarmed(7, 2), pistol44(9)],
   abilities=[ab("Adept Negotiator", "When making an Opposed Barter skill test, the Caravan Boss may re-roll 1d20."),
              let_rip("the Caravan Guard", ".44 Pistol", 1, 7)],
   options=[ab("Trader Inventories", "Merchants that travel the wastes can carry a multitude of different stock items but tend to specialize depending on their skillset. Generally, merchants sell junk, food, and beverages readily, and most will carry a small number of weapons, armor, and ammo—but armorers, weaponsmiths, doctors, or chem dealers can have rarer stuff depending on their specialty. To reflect this specialization, when you make an Availability roll (CD equal to the bartering character's LCK, Fallout: The Roleplaying Game Core Rulebook, p.85) you could treat the items available in one or two certain categories as one Rarity rating higher than the roll. Bear in mind that means better gear can be acquired by players at lower levels if they have the caps to buy them.")],
   items=["Formal Clothing", ".44 Pistol", "Wealth 3"],
   description="Organized trade caravans and their routes are usually owned and managed by a Caravan Boss. These savvy business owners know their value and strike a delicate balance between profitability and public duty.")

ch(name="Caravan Guard", lvl=5, type=1, keywords=["Human"], xp=60, family=T,
   special=[6, 7, 5, 5, 5, 7, 4],
   skills={"athletics": 2, "bigGuns": 1, "energyWeapons": 1, "medicine": 1, "meleeWeapons": 1, "smallGuns": 3, "sneak": 1, "survival": 1, "throwing": 1, "unarmed": 2},
   tags=["Small Guns", "Unarmed"],
   health=10, initiative=14, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=2, enrg=1, rads=0, pois=0,
   attacks=[unarmed(8, 2), combat_rifle(10),
            atk("Combat Shotgun", "AGI", "Small Guns", 10, 5, "Physical", ["Spread"], ["Inaccurate", "Two-Handed"], "C", 2)],
   abilities=[let_rip("the Caravan Guard", "Combat Rifle or Combat Shotgun", 2, 7),
              ab("Bodyguard", "If a Caravan Guard's ally is successfully attacked while within Reach, they may immediately spend 2 AP to take the damage instead of the original target")],
   items=["Metal Chest Piece", "Metal Legs", "Metal Arms", "Metal Helmet", "Combat Rifle or Combat Shotgun", "Wealth 2"],
   description="Caravan Guards are either provided by a Caravan Boss as part of a trader's agreement or hired in as mercenaries by the traders themselves. As experienced fighters, Caravan Guards are hyper-vigilant and are always well outfitted to deal with the dangers of the wastes. The more experienced the guard, the higher the cap cost for their services.")

ch(name="Chem Dealer", lvl=3, type=1, keywords=["Human"], xp=24, family=T,
   special=[5, 5, 5, 6, 7, 5, 4],
   skills={"barter": 2, "lockpick": 1, "medicine": 1, "meleeWeapons": 1, "science": 2, "smallGuns": 2, "speech": 2, "survival": 1, "unarmed": 1},
   tags=["Barter", "Science"],
   health=8, initiative=10, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=2, rads=0, pois=0, loc=L((0, 0), (1, 2), (1, 2), (1, 2)),
   attacks=[unarmed(6, 2), atk("Switchblade", "STR", "Melee Weapons", 6, 2, "Physical", ["Piercing 1"], ["Concealed"]), pistol10(7)],
   abilities=[ab("Chem Expert", "The Chem Dealer can craft any chem that requires the Chemist perk. Additionally, they can craft chems that last twice as long, although they charge twice as much for such a specialty."),
              let_rip("the Chem Dealer", "10mm Pistol", 2, 6)],
   items=["Drifter Outfit", "Switchblade", "10mm Pistol", "Wealth 2"],
   description="Chems are a hot commodity in the wasteland. While some are needed, bought, and sold by medical professionals to care for the sick and wounded, others are exchanged under the table as part of criminal enterprises. Many chem dealers are just traders selling surplus medical gear and the occasional recreational chem, but some aim to get their customers hooked on the wasteland's most addictive substances to ensure repeat business and a steady supply of caps.")

ch(name="Weaponsmith", lvl=7, type=1, keywords=["Human"], xp=52, family=T,
   special=[6, 5, 5, 6, 6, 7, 4],
   skills={"barter": 1, "bigGuns": 2, "energyWeapons": 2, "explosives": 1, "meleeWeapons": 2, "repair": 3, "science": 2, "smallGuns": 2, "speech": 2},
   tags=["Repair", "Small Guns"],
   health=11, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=2, enrg=1, rads=0, pois=0, loc=L((0, 0), (2, 1), (2, 1), (2, 3)),
   attacks=[unarmed(6, 2),
            atk("Powerful Assault Rifle", "AGI", "Small Guns", 9, 7, "Physical", ["Burst"], ["Two-Handed"], "M", 2),
            atk("Ripper", "STR", "Melee Weapons", 8, 4, "Physical", ["Vicious"])],
   abilities=[ab("Gun Nut 2", "Unlocks up to rank 2 weapon mods"),
              ab("Science! 1", "Unlocks up to rank 1 mods requiring the Science! perk"),
              ab("Blacksmith 2", "Unlocks up to rank 2 melee weapon mods"),
              ab("Plenty of Ammo", "Twice per combat, the Weaponsmith may 'let rip' with a volley from their Powerful Assault Rifle. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 9CD total).")],
   options=[TRADE_PERKS],
   items=["Metal Chest Piece", "Metal Arms", "Sturdy Leather Legs", "Powerful Assault Rifle (Powerful Receiver)", "Ripper", "Wealth 2"],
   description="Weapons are a staple for anyone looking to protect themselves, their settlements, or their business. Weaponsmiths aren't just traders who supply weapons and ammunition, but also specialize in building custom weapons or modifying existing ones. Such a skill usually comes with a cost, but for those without the skills needed to install complicated mods, the cost is worth it for an easy upgrade.")

ch(name="Scavenger", lvl=3, type=1, keywords=["Human"], xp=24, family=T,
   special=[5, 6, 5, 6, 5, 6, 4],
   skills={"barter": 3, "lockpick": 3, "meleeWeapons": 1, "repair": 1, "science": 1, "speech": 3, "survival": 1, "unarmed": 1},
   tags=["Barter", "Lockpick"],
   health=8, initiative=12, defense=1, carry=205, melee_bonus=None, luck=None,
   phys=2, enrg=0, rads=0, pois=0, loc=L((0, 0), (2, 0), (2, 0), (2, 0)),
   attacks=[unarmed(6, 2), pistol10(6), atk("Tire Iron", "STR", "Melee Weapons", 6, 3, "Physical")],
   abilities=[ab("Scrapper 1", "The scavenger can salvage uncommon component materials as well as common ones with 1 rank in this perk."),
              ab("Utility Coveralls", "Increases carry weight by +5."),
              ab("Salvager", "When rolling to salvage materials from the remains of a robot or other machine, any time you roll a CD to determine the amount of materials found, roll an additional CD."),
              let_rip("the Scavenger", "10mm Pistol", 2, 6)],
   items=["Utility Coveralls", "10mm Pistol", "Tire Iron", "Wealth 1"],
   description="Items and supplies from the ruins of pre-War America don't find their way to traders on their own. Scavengers are an essential part of the trade pipeline. They pick over the ruins for what others leave behind and things that remain hidden from the pre-War world and have a keen eye for spotting valuable things among piles of scrap. These items get sold to traders and caravans who carry them across the wasteland as they travel and trade.")

ch(name="Alice McLafferty", lvl=9, type=3, keywords=["Human"], xp=201, family=T,
   special=[5, 9, 6, 10, 9, 7, 8],
   skills={"barter": 5, "energyWeapons": 3, "lockpick": 1, "meleeWeapons": 2, "repair": 2, "smallGuns": 1, "sneak": 3, "speech": 5, "survival": 3, "unarmed": 1},
   tags=["Barter", "Repair", "Sneak", "Speech"],
   health=31, initiative=20, defense=1, carry=200, melee_bonus=None, luck=8,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[unarmed(6, 2), atk("Laser Gun", "PER", "Energy Weapons", 12, 4, "Energy", ["Piercing 1"], ["Close Quarters"], "C", 2)],
   abilities=[ab("Adept Negotiator", "Alice reduces the difficulty of opposed tests related to negotiations and business deals by 1 to a minimum of one."),
              ab("Let Rip", "Once per combat, Alice may 'let rip' with a volley from her Laser Gun. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 6CD total)."),
              ab("Friend of the NCR", "Alice McLafferty reduces the difficulty of any CHA test against NCR characters by 1 due to her political connections."),
              ab("Renowned Caravan Boss", "Once per scene Alice gains a bonus 1d20 when making tests relating to building business connections, business deals, or intimidating others using her position and status.")],
   items=["Grimy Pre-War Business Wear (Formal Clothing)", "Laser Gun", "Wealth 4"],
   description="Head of the Crimson Caravan Company in New California, Alice McLafferty is one of the wasteland's most successful business owners. Her ruthlessness in business stretches to more than just being savvy with money. McLafferty often employs underhand tactics—paying mercenaries to hassle and threaten other merchant outfits— as well as involving herself in the Mojave's political front to gain favor, ensuring that new tariffs and policies benefit the Crimson Caravan Company while leaving the competition struggling. She's also not against playing both sides of any conflict to maximize profit and favors to keep business booming.")

ch(name="Ada", lvl=7, type=3, keywords=["Robot"], xp=156, family=RB,
   special=[9, 8, 8, 6, 8, 9, 5],
   skills={"athletics": 2, "bigGuns": 1, "energyWeapons": 3, "meleeWeapons": 2, "repair": 3, "science": 2, "sneak": 2, "speech": 1, "survival": 1, "unarmed": 5},
   tags=["Athletics", "Energy Weapons", "Repair", "Unarmed"],
   health=25, initiative=21, defense=2, carry=240, melee_bonus=2, luck=5,
   phys=3, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Assaultron Claw", "STR", "Unarmed", 14, 11, "Physical"),
            atk("Laser", "PER", "Energy Weapons", 12, 9, "Energy", ["Vicious"], rng="L")],
   abilities=[ab("Robot", "ADA is a robot. She is immune to the effects of starvation, thirst, and suffocation. She is also immune to Poison and Radiation damage. However, she cannot use food and drink or other consumables, does not heal naturally, and the Medicine skill cannot be used to heal her: damage must be repaired (Fallout: The Roleplaying Game Core Rulebook, p.34)."),
              ab("Immune to Poison", "ADA reduces all Poison damage suffered to 0 and cannot suffer any damage or effects from poison."),
              ab("Immune to Radiation", "ADA reduces all Radiation damage suffered to 0 and cannot suffer any damage or effects from radiation."),
              ab("Immune to Disease", "ADA is immune to the effects of all diseases, and will never suffer the symptoms of any disease."),
              ab("Keen Senses", "One or more of the ADA's senses are especially keen; she can attempt to detect creatures or objects which characters normally cannot, and she reduces the difficulty of all other PER tests by 1 (to a minimum of 0)."),
              ab("Night Vision", "ADA can see in complete darkness. She ignores all difficulty increases caused by dim light or darkness, and she may attempt skill tests that would normally be impossible in darkness."),
              ab("Robotics Expert 2", "ADA's unique construction and experience grants her the Robotics Expert perk at rank 2.")],
   salvage="Scavengers can salvage from ADA with a successful INT + Science test with a difficulty of 1. This yields 3CD fusion cells, 2CD common materials (+1 per AP spent), and each Effect rolled yields 1 uncommon material.",
   description="Ada is an Assaultron model robot who has been heavily modified by a trader named Jackson. His experience in mechanical repair allowed him to change Ada's base Assaultron shell and mechanics. She speaks with a female voice and has a unique bright blue appearance to her outer armor. Her right arm has been replaced with a sentry bot arm, and her legs are those of a Protectron. After the Mechanist attacked Jackson's caravan on multiple occasions, Ada was left as the only survivor—leaving the Assaultron seeking to eliminate the robots that turned on her friend and companion.")

# --- creatures ------------------------------------------------------------
cr(name="Robobrain", lvl=10, keywords=["Robot"], xp=74, family=RB,
   body=6, mind=7, melee=2, guns=4, other=3, health=16, initiative=13, defense=1,
   phys=3, enrg=1, rads=IMM, pois=IMM, dr_note="Arms, Legs, Torso: 3 Phys. DR. Head: 2 Phys. DR.",
   attacks=[atk("Smoke Claws", "Body", "Guns", 10, 4, "Poison", ["Persistent"], ["Blast", "Inaccurate"], "M"),
            atk("Mesmatron", "Body", "Guns", 10, 3, "Energy", ["Stun"], rng="M"),
            atk("Tesla Gun", "Body", "Guns", 10, 4, "Energy", ["Arc"], rng="M")],
   abilities=robot_set("Robobrain") + [keen("Robobrain"), night_vision("Robobrain")],
   options=[ab("Robobrain Configurations", "The Robobrain stat block listed here which includes the Tesla Gun is just one variation of the standard configuration. Alternatively, you can forego the Tesla Gun, replacing it instead with a second smoke claw. You can also use the Automatron rules on p.76 to customize the Robobrain—or any of the other robots in this section.")],
   salvage=sal("Robobrain", "3CD fusion cells, +1CD per AP spent, and each Effect rolled yields 1 uncommon material."),
   description=None)

ASSAULTRON = robot_set("Assaultron") + [keen("Assaultron"), self_destruct("Assaultron"), night_vision("Assaultron")]
cr(name="Assaultron Invader", lvl=15, keywords=["Robot"], xp=109, family=RB,
   body=10, mind=6, melee=6, guns=5, other=5, health=25, initiative=16, defense=1,
   phys=3, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Electro Claws", "Body", "Melee", 16, 9, "Energy", ["Stun"]),
            atk("Laser", "Body", "Guns", 15, 9, "Energy", ["Vicious"], rng="L"),
            atk("Self Destruct", "Body", "Guns", 15, 6, "Physical", qualities=["Blast"])],
   abilities=ASSAULTRON,
   salvage=sal("Assaultron Invader", "3CD fusion cells, +1CD per AP spent, and each Effect rolled yields 1 uncommon material."),
   description="Like its base model, the Invader has a laser cannon mounted within its head, capable of disintegrating combatants instantly and making devastating melee attacks with its clawed hands. In addition to its standard weaponry, the Assaultron Invader has an upgrade to its offensive capacities in the form of electrified clawed hands that can quickly incapacitate an enemy.")

cr(name="Assaultron Dominator", lvl=17, type=2, keywords=["Robot"], xp=123, family=RB,
   body=11, mind=8, melee=8, guns=6, other=5, health=54, initiative=19, defense=1,
   phys=4, enrg=4, rads=IMM, pois=IMM,
   attacks=[atk("Blade Arms", "Body", "Melee", 19, 12, "Physical", ["Piercing 1", "Vicious"]),
            atk("Laser", "Body", "Guns", 17, 9, "Energy", ["Vicious"], rng="L"),
            atk("Self Destruct", "Body", "Guns", 17, 6, "Physical", qualities=["Blast"])],
   abilities=ASSAULTRON + [ab("Stealth", "As a minor action, the Assaulton can activate its stealth tech, rendering it invisible until it makes an attack. Difficulty to spot the assaultron is increased by +2, and its defense increases by 2 while invisible. The stealth ends when it makes an attack, suffers damage, or at the end of its next turn.")],
   salvage=sal("Assaultron Invader", "1 rare material, 3CD fusion cells, +1CD per AP spent, and each Effect rolled yields 1 uncommon material."),
   description="Easily one of the deadlier Assaultron models, the Dominator lives up to its name. Alongside the standard head-mounted laser, the Dominator also has bladed arms. It aims towards its target's torso with both blades, then extends its arms outwards, quickly ending most fights against unprepared individuals. What makes it truly threatening, however, is its stealth tech. Able to become invisible, similar to the effects of a Stealth Boy, the Dominator can disorientate targets and sneak up on them quickly.")

cr(name="Annihilator Sentry Bot", lvl=17, type=2, keywords=["Robot"], xp=246, family=RB,
   body=11, mind=6, melee=4, guns=5, other=4, health=58, initiative=17, defense=2,
   phys=7, enrg=6, rads=IMM, pois=IMM,
   attacks=[atk("Chain Gun", "Body", "Guns", 16, 7, "Physical", ["Burst", "Spread"], ["Gatling"], "M", 5),
            atk("Unarmed", "Body", "Melee", 15, 8, "Physical", ["Vicious"]),
            atk("Mortar Launchers", "Body", "Guns", 16, 11, "Physical", ["Piercing 1"], ["Blast"], "L")],
   abilities=robot_set("Annihilator sentry bot") + [
       ab("Upgraded Keen Senses", "One or more of the Annihilator sentry bot's senses are especially keen; they can attempt to detect creatures or objects which characters normally cannot, and they reduce the difficulty of all other PER tests by 2 (to a minimum of 0)."),
       ab("Self-Destruct", "If the Annihilator sentry bot has both its arms injured, or it has been reduced to half or fewer of its maximum HP, it will move towards the nearest enemy and use its major action to self-destruct. This self-destruct is an attack centered upon itself and destroys the Annihilator sentry bot after it attempts this attack."),
       aggressive("Sentry bot"),
       ab("Let Rip", "Once per combat, the Annihilator Sentry Bot may 'let rip' with a volley from its Chain Gun. Due to the Gatling quality, this adds twice the weapon's Fire Rate of 5 to the weapon's damage for a single attack (for 17CD total). Further, it may hit additional targets with the Burst quality without spending ammo.")],
   salvage=sal("Sentry bot", "1 fusion core, 1 rare material, 3CD units of common materials with +1CD per AP spent, and each Effect rolled yields 1 uncommon material."),
   description="As the name suggests, the Annihilator model of the sentry bot is capable of even more devastating damage than its base model counterpart. It is a formidable foe with armor better at resisting both regular projectile and energy weapons and an increased sensory perception. This model of the sentry bot is also equipped with mortar launchers which can make short work of targets at long-range, or flush them out of cover to be targeted with its primary weapons.")

def turret(name, lvl, xp, body, mind, guns, hp, init, df, phys, enrg, gun, extra, yields, desc):
    n = name.split(" (")[0].lower()
    cr(name=name, lvl=lvl, keywords=["Robot"], xp=xp, family=TU,
       body=body, mind=mind, melee=0, guns=guns, other=0, health=hp, initiative=init, defense=df,
       phys=phys, enrg=enrg, rads=IMM, pois=IMM, attacks=[gun], abilities=robot_set(n) + extra,
       salvage=sal(n, yields), description=desc)

turret("Tesla Turret (Wall Mounted)", 8, 60, 7, 5, 6, 11, 12, 2, 1, 1,
       atk("High Voltage Bolt", "Body", "Guns", 13, 5, "Energy", ["Arc", "Stun"], rng="M"),
       [little("Tesla turret"), ab("Tesla Arc", "The Tesla turret must be able to see its target for its first attack against, but may choose to attack the same target in subsequent turns even if it is in cover, and within Medium range.")],
       "2CD uncommon materials.",
       "These small wall-mounted turrets fire jolts of high voltage electricity. Unlike regular laser or machine gun turrets, once the Tesla turret is aware of an enemy within range, it can continue to target them without having a direct line of sight by arcing its bolts of electrical energy around obstacles and cover.")
turret("Shotgun Turret", 5, 38, 6, 5, 3, 11, 11, 1, 2, 1,
       atk("Shotgun", "Body", "Guns", 9, 5, "Physical", ["Spread"], rng="C"), [],
       "3d20 shotgun rounds and 2CD uncommon materials.",
       "Shotgun turrets are free-standing floor-based systems that fire shotgun shells. They cause a large amount of damage at short range, but like a shotgun, they lose impact at long range. These turrets are most commonly found as a short-range defense at settlements.")
turret("Missile Turret", 10, 74, 7, 6, 5, 17, 13, 1, 2, 1,
       atk("Missile Launcher", "Body", "Guns", 12, 11, "Physical", qualities=["Blast"], rng="L"), [],
       "3 missiles, 2CD uncommon materials and 1CD rare materials.",
       "A free-standing turret mounted with a quad barrel missile launcher, missile turrets can attack threats at a significant range with a devastating amount of damage. Using it in populated areas is risky, as bad placement can lead to unintended collateral damage.")
