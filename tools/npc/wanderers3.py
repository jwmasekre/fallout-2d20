# Wanderer's Guide part 3 (sourcebook 4, 0034): super mutants, Enclave, Gunners.
from core_creatures import IMM, atk, ab, imm_rad, imm_poi, big, aggressive
from core_robots_mutants import imm_fear
from core_factions import L

C = []
def cr(**k): C.append(k)
P = []
def ch(**k): P.append(k)
SM, EN, GU = "Super Mutants", "Enclave", "Gunners"
def unarmed(tn, dmg): return atk("Unarmed Strike", "STR", "Unarmed", tn, dmg, "Physical")
def frag(tn): return atk("Frag Grenade", "PER", "Explosives", tn, 6, "Physical", qualities=["Blast", "Thrown"], rng="M")
def power_armor(who, strength, pronoun="They"): return ab("Power Armor", f"{who} wears Power Armor. {pronoun} use the armor's STR of {strength} instead of their own. {pronoun} are immune to damage from falling and inflict 3CD Physical damage to all creatures within Reach of their landing. {pronoun} can breathe underwater and in toxic environments.")
def chain(who, action="a major action"): return ab("Chain of Command", f"As {action}, {who} may command any Gunner of lower level to immediately perform a major action.")
def scavenging(n, caps, junk, extra=""): return ab("Scavenging", f"Upon {n}'s death the players can find several items and caps among its body. Roll {caps} for the number of caps that can be found, and {junk}CD for the number of junk items found.{extra}")
LEGEND_LOOT = " The body contains a mix of weaponry, roll twice on the ranged weapons table and twice on the melee weapons table; one of these weapons will be Legendary (p.96). There will also be 2d20 rounds of ammunition appropriate to the weapons found."
PA_DR = L((6, 5, 7), (9, 7, 9), (5, 4, 7), (5, 4, 7))

ch(name="Nightkin", lvl=9, type=1, keywords=["Mutated", "Human"], xp=67, family=SM,
   special=[8, 7, 5, 4, 5, 7, 4],
   skills={"athletics": 2, "meleeWeapons": 4, "smallGuns": 4, "sneak": 5, "unarmed": 3},
   tags=["Melee Weapons", "Sneak"],
   health=14, initiative=14, defense=1, carry=230, melee_bonus=1, luck=None,
   phys=4, enrg=4, rads=IMM, pois=IMM, loc=L((2, 2), (4, 4), (2, 2), (2, 2)),
   attacks=[atk("Bumper Sword", "STR", "Melee Weapons", 12, 7, "Physical", ["Piercing 1"], ["Recoil (7)", "Two-Handed"]),
            atk("Light Machine Gun", "AGI", "Small Guns", 11, 5, "Physical", ["Burst"], ["Inaccurate", "Recoil (8)", "Two-Handed"], rate=4)],
   abilities=[imm_rad("Nightkin"), imm_poi("Nightkin"), ab("Barbarian", "+2 to Physical and Energy damage resistance (included)."),
              ab("Stealth Boy", "Nightkin are addicted to Stealth Boys. They may spend 2 AP to activate a Stealth Boy (Fallout: The Roleplaying Game Core Rulebook, p.171) and become invisible for 3 rounds. During this time, enemies add +2 to the difficulty of all tests to spot the Nightkin. The Nightkin's Defense is also increased by +2 (to a total of 3) for the duration."),
              ab("Let Rip", "Once per combat the Nightkin may 'let rip' with a volley from their Light Machine Gun. This adds the weapons Fire Rate of 4 to the weapons damage for a single attack (for 9CD total).")],
   items=["Stealth Boy", "Bumper Sword", "Light Machine Gun", "8 + 4CD .556 ammo", "Raider Chest Piece", "Wealth 2"],
   description="The Nightkin were the ultimate creation of the Master. The perfection of his experimentations: super mutants that retained, or in some cases increased, their intelligence while being as strong as their less intelligent counterparts. Once serving as elites within the Master's army, these super mutants can be found wandering the Wasteland, alone or in groups, searching for Stealth Boys to settle their addiction. This addiction has led to permanent blue-gray discoloration of their skin and chemical-neurological changes in their brains.")

ch(name="The Master", lvl=20, type=3, keywords=["Mutated", "Human"], xp=432, family=SM,
   special=[10, 10, 10, 12, 12, 0, 8], special_note="AGI is - (0, Fully Integrated); CHA and INT include Father Hope and Superintelligent",
   skills={"barter": 5, "energyWeapons": 5, "medicine": 5, "pilot": 5, "repair": 5, "science": 5, "speech": 5},
   tags=["Barter", "Energy Weapons", "Medicine", "Pilot", "Repair", "Science", "Speech"],
   health=46, initiative=20, defense=1, carry=None, melee_bonus=None, luck=8,
   phys=10, enrg=10, rads=IMM, pois=IMM,
   attacks=[atk("Turrets", "PER", "Energy Weapons", 15, 9, "Energy", ["Piercing 1"], rng="M", rate=2),
            atk("Holy Flame", "PER", "Energy Weapons", 15, 9, "Energy", ["Persistent"])],
   abilities=[imm_rad("Master"), imm_poi("Master"),
              ab("Dark God", "The Master surrounds himself with a mix of super mutant and human servants. As a minor action, he may order a super mutant or human of lower level that is under his sway to perform a major action. The Master assists that action with CHA + Speech."),
              ab("Father Hope", "The Master's natural charisma was enhanced further by their exposure to FEV. +2 to CHA attribute (included). Speech tests against him have an increased difficulty of +3."),
              ab("Advanced FEV Mutation", "The Master's repeated exposure to the FEV allows him to absorb Radiation to heal himself. He regains HP for every point of Radiation damage inflicted on him."),
              ab("Fully Integrated", "The Master has fully integrated with a Vault-Tec computer system. As such, he has an AGI attribute of 0 but is aware of everything that happens within his domain. Sneak tests made within his Vault have an increased difficulty of +3."),
              ab("Psychic Presence", "The Master is present throughout the Vault. Generate 1 AP for every round within his Vault. If the Master is an ally, this goes into the group pool. If they are an enemy, it goes into the GM's pool."),
              ab("Weak Spot", "If an attacker chooses to target the Master's head, it ignores his DR. This does not apply against hits which hit the head due to random chance."),
              ab("Amalgamation", "The Master is an abhorrent amalgamation of machine and flesh. When rolling random hit locations anything other than a head location counts as a torso hit."),
              ab("Superintelligent", "The Master has been assimilating intelligences for many years. He gains three extra tagged skills and +2 to INT attribute (included). When the Master mutates he applies the full weight of his intellect to the threat at hand, all tests generate one automatic success.")],
   salvage="Scavengers can salvage from the Master with a successful INT + Science test with a difficulty of 2. This yields 10+5CD shots worth of fusion cells, +1CD for each AP spent, with each Effect rolled yielding 1 Uncommon material as well.",
   loot_note="Upon the Master's death the players can find several items and caps among its body. Roll 4d20 for the number of caps that can be found, and 4CD for the number of junk items found.",
   caps="4d20",
   description="Before the Master there was Richard Grey, and before him Richard Moreau, an ex-Vault dweller with a shady past. As a resident scientist and doctor at the Hub, Grey was drawn into an ill-fated expedition to Mariposa Military Base, where he was immersed in a vat of Forced Evolutionary Virus (FEV). Left for dead and in indescribable agony, Grey slowly mutated beyond all recognition. His new shambling form absorbed the forms and intellects of any creature, or computer, that got too close. Through trial and experimentation, he found that creatures exposed to the FEV exhibited increased, and delectable, intelligence. Thus began his experiments. First came the centaurs: created from dogs and rats; later came the super mutants: created from humans. Realizing he needed specimens untainted by the background FEV and radiation of the wasteland to create a new race perfectly adapted to the new world, he sent his ever-growing army of super mutants to hunt for \"prime normals.\" After exposing an untainted human to the FEV, he created another super-intellect which he subsequently assimilated. It was these debaucherous acts that truly created the Master hive mind. Through extensive experiments on test subjects from caravans crossing the wasteland, the resulting mass-produced super mutant army became the Unity. The Unity became the foundation of the Master's vision for humanity and the world, eventually recruiting unaltered humans as the faces of the Children of the Cathedral.")

cr(name="Ancient Super Mutant Behemoth", lvl=21, type=3, keywords=["Mutated", "Human"], xp=453, family=SM,
   body=12, mind=6, melee=5, guns=5, other=5, health=162, initiative=25, defense=1,
   phys=10, enrg=8, rads=IMM, pois=9,
   attacks=[atk("Gargantuan Club", "Body", "Melee", 17, 12, "Physical", ["Vicious", "Breaking"]),
            atk("Boulder Throw", "Body", "Guns", 17, 10, "Physical", ["Vicious", "Stun"], ["Thrown"], "M")],
   abilities=[imm_rad("ancient behemoth"), imm_fear("ancient behemoth"), aggressive("ancient behemoth"), big("ancient super mutant behemoth"),
              ab("Mutant Strength", "The ancient super mutant behemoth's strength has mutated far beyond most other creatures in the Wasteland. It generates 1 automatic success on any BODY test and +1CD on any Melee attack (included)."),
              ab("Destructive", "Ancient super mutant behemoths are enormous creatures, laying waste to anything in their path, never more so than when enraged and in pain, lashing out at everything within reach. The ancient super mutant behemoth may spend 2 AP to destroy any piece of cover within reach. When the ancient super mutant behemoth drops to half health it mutates. When this creature mutates, its Gargantuan Club gains the Arc damage effect.")],
   inventory=[scavenging("an ancient super mutant behemoth", "5d20", 4, LEGEND_LOOT)], caps="5d20",
   options=[ab("Glowing Behemoths", "Exploring the Glowing Sea? Have wastelanders taken out one too many super mutant behemoths? Not quite ready for the ancient super mutant behemoth to make an appearance? Consider applying the Glowing template (see p. 143) for a more challenging variant of the super mutant behemoth.")],
   description="Feared even by super mutant behemoths, an ancient super mutant behemoth is one of the deadliest creatures to roam the Wasteland. Having survived through a mixture of brute strength and animalistic cunning, these goliaths mutated far beyond any of their kin. They are the undisputed masters of wherever they chose to make their lair, whether surrounded by a gang of lowly super mutants in an old military base or out in the wilderness, they take what they like and only a fool would try to stop them.")

cr(name="Swan", lvl=18, type=3, keywords=["Mutated", "Human"], xp=390, family=SM,
   body=12, mind=6, melee=5, guns=4, other=4, health=144, initiative=20, defense=1,
   phys=9, enrg=7, rads=IMM, pois=10,
   attacks=[atk("Anchor", "Body", "Melee", 17, 11, "Physical", ["Vicious", "Breaking"]),
            atk("Boulder Throw", "Body", "Guns", 16, 9, "Physical", ["Vicious", "Stun"], ["Thrown"], "M")],
   abilities=[ab("Immune to Radiation", "Swan reduces all Radiation damage suffered to 0 and cannot suffer any damage or effects from radiation."),
              ab("Immune to Fear", "Swan cannot be intimidated or threatened in any way and will weather ignore or attack anyone who attempts to threaten or intimidate him."),
              ab("Big", "Swan is bigger than most characters. He receives an additional +1 health point per Level, but his Defense is reduced by 1, to a minimum of 1. Further, he only suffers a critical hit if an attack inflicts 7+ damage (after damage resistance) in a single hit, rather than the normal 5+."),
              ab("Hull Shield", "Swan has the prow of a small boat strapped to one arm. This counts as a piece of cover providing +1 Cover Dice."),
              ab("Charge", "As a major action, Swan may move to within reach of any creature within Medium range and attack with his Anchor. This does not count as a Move action though it follows all other movement rules."),
              ab("A Swan on the Pond", "Swan spends much of their time submerged in Swan's Pond with only his armor above the surface, appearing as a broken boat. It takes a PER + Survival test, difficulty 2, to spot Swan. If undetected, Swan will happily stay submerged, only emerging and attacking if provoked."),
              ab("Territorial", "Swan is incredibly territorial and does not take kindly to being disturbed. While within his territory, he may re-roll 1d20 on all PER tests. When Swan mutates, he will stop at nothing to protect what's his, the AP cost to buy additional d20s is reduced by 1.")],
   inventory=[scavenging("Swan", "4d20", 4, LEGEND_LOOT)], caps="4d20",
   description="Edgar Swann was a low-level Institute employee who was caught stealing cigarettes. All he had to do to atone for his crime was allow himself to be isolated for a month while recording his observations. But this simple punishment turned into a nightmare as, unbeknownst to Swann; he had been infected with FEV. The first two weeks seemed successful, with Swann experiencing increased intelligence and muscle mass. But by the third week, his body betrayed him, becoming unstable and mutating beyond control. His worst fears were realized as he was exiled from the Institute, as so many failed experiments had been before him. He took refuge at Boston Common before losing his last shred of humanity and becoming one of, if not the first super mutant behemoth in the Commonwealth. He can still be found there today, wearing armor formed from broken swan boats and wielding a giant anchor. His only memory is his name which he roars when disturbed, \"SWAAAAANNN!!!\"")

ch(name="Augustus Autumn", lvl=16, type=3, keywords=["Human"], xp=348, family=EN,
   special=[8, 10, 7, 10, 6, 6, 10],
   skills={"athletics": 2, "barter": 5, "bigGuns": 2, "energyWeapons": 5, "smallGuns": 5, "speech": 5, "unarmed": 2},
   tags=["Barter", "Energy Weapons", "Small Guns", "Speech"],
   health=43, initiative=20, defense=1, carry=230, melee_bonus=1, luck=10,
   phys=3, enrg=3, rads=1, pois=0,
   attacks=[atk("Unarmed", "STR", "Unarmed", 10, 3, "Physical"),
            atk("Rapid Laser Pistol", "PER", "Energy Weapons", 15, 4, "Energy", ["Piercing 1"], ["Close Quarters"], "C", 5),
            atk("Powerful 10mm Pistol", "AGI", "Small Guns", 11, 6, "Physical", qualities=["Close Quarters", "Reliable"], rng="C", rate=2)],
   abilities=[ab("Action Packed", "Augustus Autumn is driven and motivated and takes matters into his own hands. Augustus Autumn begins each scene with a personal pool of 4 AP, which he may spend instead of drawing from other scores."),
              ab("Let Rip", "Once per combat, Augustus Autumn may 'let rip' with a volley from his Laser Pistol. This adds the weapon's Fire Rate of 5 to the weapon's damage for a single attack (for 9CD total)."),
              ab("Sharp", "Once per scene, Augustus Autumn generates an automatic critical success on any INT or CHA skill test."),
              ab("Tyrant", "More severe than a boss, chief, or alpha, Augustus utterly dominates others of its kind nearby. Augustus typically accompanied by one or more Human Enclave members. There is one extra creature if it is the same level as Augustus, two extra creatures if they are one or two levels lower, or three extra creatures if they are three or more levels lower. When Augustus is reduced to half of his maximum HP, this ability mutates, and additional creatures arrive as reinforcements; the type and number of reinforcements is the same as the number of extra creatures noted above.")],
   items=["Rapid Laser Pistol", "Powerful 10mm Pistol", "Sharp Ballistic Weave Heavy Coat", "Wealth 5"],
   description="Augustus Autumn is the commanding officer of the Capital Wasteland Enclave, a position handed down to him by his father. A smaller contingent of the Enclave, consisting of older high-ranking officials, has become separated from the organization as a whole. He alone knows the secrets behind President Eden and, unlike his father, distrusts the ZAX AI unit. Despite this distrust, he still works alongside them, commanding the rank-and-file soldiers of the Enclave, being the sole communication between Eden and the troops and scientists. Under his command, the Enclave restarted secret programs to develop weapons and technology, including the impressive hellfire armor. Despite his station, Augustus is a relatively moderate individual fighting towards his own ideas of freedom and progress for the American people, standing in contrast with the Enclave's plans to eradicate all mutant life. His organization's members respect him and follow his orders with trust and conviction, believing themselves to be the last of the Enclave.")

ch(name="Enclave Hellfire Trooper", lvl=14, type=1, keywords=["Human"], xp=102, family=EN,
   special=[10, 7, 10, 3, 4, 4, 4], special_note="STR 13 in power armor",
   skills={"athletics": 4, "bigGuns": 5, "energyWeapons": 1, "meleeWeapons": 1, "repair": 2, "science": 2, "smallGuns": 2, "unarmed": 5},
   tags=["Big Guns", "Unarmed"],
   health=24, health_note="Power armor: 10 Head, 19 Body, 10 Arm, 10 Leg", initiative=11, defense=1, carry=250, melee_bonus=3, luck=None,
   phys=9, enrg=10, rads=9, pois=0, loc=L((6, 5, 9), (9, 10, 9), (5, 4, 9), (5, 4, 9)),
   attacks=[atk("Unarmed", "STR", "Unarmed", 18, 5, "Physical"),
            atk("Heavy Incinerator", "END", "Big Guns", 15, 5, "Energy", ["Burst", "Persistent", "Spread"], ["Debilitating", "Two-Handed"], "M", 3)],
   abilities=[ab("Let Rip", "Once per combat, the hellfire trooper may 'let rip' with a volley from their Heavy Incinerator. This adds the weapons Fire Rate of 3 to the weapon's damage for a single attack (for 8CD total)."),
              ab("Power Armor", "A hellfire trooper wears enhanced Power Armor. They use the armor's STR of 13 instead of their own. They are immune to damage from falling and inflict 3CD damage to all creatures within reach of their landing. They can breathe underwater and in toxic environments.")],
   items=["Armor Frame", "Prism Shielded Motion Assist Servos T-51 B Chest", "Lead Lined T-51b Legs", "Lead Lined T-51b Arms", "Lead Lined T-51b Head", "Heavy Incinerator", "Wealth 2"],
   description="Some of the greatest fighters amongst the Enclave are nominated to become hellfire troopers. Donning a full set of Hellfire Power Armor and carrying there signature heavy flamers these elite troops bathe the battlefield in flame. Aggressive and confident they never back down from a fight, incinerating anything nearby till their last breath with unmatched tenacity. Having risen the ranks of the Enclave, these troops are looked up to with reverie and respect by their fellows on the battlefield, acting as examples of what a soldier should be. Their mere presence is sometimes enough to sway battles in the Enclave's favor, terrifying the enemy and inspiring their allies.")

ch(name="Enclave Soldier", lvl=5, type=1, keywords=["Human"], xp=38, family=EN,
   special=[7, 7, 8, 3, 4, 4, 5], special_note="STR 11 in power armor",
   skills={"energyWeapons": 4, "meleeWeapons": 4, "pilot": 1, "repair": 2, "science": 2},
   tags=["Energy Weapons", "Melee Weapons"],
   health=11, health_note="Power armor: 10 Head, 19 Chest, 10 Arms, 10 Legs", initiative=11, defense=1, carry=220, melee_bonus=3, luck=None,
   phys=9, enrg=7, rads=9, pois=0, loc=PA_DR,
   attacks=[atk("Improved Laser Rifle", "PER", "Energy Weapons", 11, 5, "Energy", ["Piercing 2"], rng="C", rate=2),
            atk("Ripper", "STR", "Melee Weapons", 15, 7, "Physical", ["Vicious"])],
   abilities=[ab("Let Rip", "Once per combat, the Enclave soldier may 'let rip' with a volley from their Laser Rifle. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 6CD total)"),
              power_armor("An Enclave soldier", 11)],
   items=["Power Armor Frame", "Full Set of T-51B Power Armor", "Improved Laser Rifle", "Ripper"],
   description="These individuals make up the majority of the Enclave's forces, well-trained and provided for, they are the foundation of the strongest fighting force in the Wasteland. Having made their way through Enclave training, these soldiers are provided with power armor, laser weaponry, and a command to protect the enclave with their life. Unlike many forces found in the Wastelands, they are regimented and structured, following a clear hierarchy of command from trainees to officers. Enclave soldiers are trained in advanced tactics and cooperation working solidly as a team or as powerful independent infantry.")

ch(name="Enclave Tesla Soldier", lvl=8, type=1, keywords=["Human"], xp=52, family=EN,
   special=[7, 8, 9, 3, 4, 4, 4], special_note="STR 11 in power armor",
   skills={"bigGuns": 4, "energyWeapons": 4, "repair": 2, "science": 1, "unarmed": 4},
   tags=["Big Guns", "Energy Weapons"],
   health=17, health_note="Power armor: 10 Head, 19 Chest, 10 Arms, 10 Legs", initiative=12, defense=1, carry=260, melee_bonus=3, luck=None,
   phys=9, enrg=7, rads=9, pois=0, loc=PA_DR,
   attacks=[atk("Minigun", "END", "Big Guns", 13, 3, "Physical", ["Burst", "Spread"], ["Gatling", "Inaccurate", "Two-Handed"], "M", 5),
            atk("Gatling Laser", "END", "Big Guns", 13, 3, "Energy", ["Burst", "Piercing 1"], ["Gatling", "Inaccurate", "Two-Handed"], "M", 6),
            atk("Rocket Launcher", "END", "Big Guns", 13, 11, "Physical", qualities=["Blast", "Two-Handed"], rng="L"),
            atk("Unarmed", "STR", "Unarmed", 15, 5, "Physical")],
   abilities=[ab("Tesla Armor", "Wherever an enemy makes a melee attack against this character they suffer 4CD energy damage."),
              power_armor("The Enclave Tesla soldier", 11),
              ab("Weapon Specialist", "The Enclave Tesla carries a Minigun, a Gatling Laser, or Rocket Launcher. Whichever one they are carrying is determined by at the start of a scene."),
              ab("Let Rip", "Once per combat, the Enclave Tesla soldier may 'let rip' with a volley from their Gatling Laser or Minigun. This adds that weapon's Fire Rate to the weapon's damage for a single attack.")],
   items=["Power Suit Frame", "Full Suit of T-51 Power Armor with Tesla Chest", "Wealth 2"],
   description="Wielding a heavy weapon and sporting more advanced armor, these soldiers can be found on the battlefield or as personal guards for high-ranking members. Having received additional training in heavy weapons these troops outclass regular troopers, outputting massive damage and changing the shape of the fight. Not only does their advanced armor make them tougher, but it also complicates attacks against them, shocking anyone who would attempt to take them down in a hand-to-hand fight, making them a threat whether near or far.")

ch(name="Frank Horrigan", lvl=21, type=3, keywords=["Super Mutant", "Robot"], xp=432, family=EN,
   special=[13, 10, 10, 9, 3, 9, 8],
   skills={"athletics": 5, "bigGuns": 5, "energyWeapons": 5, "explosives": 2, "medicine": 1, "meleeWeapons": 5, "smallGuns": 3, "survival": 1, "throwing": 2, "unarmed": 3},
   tags=["Athletics", "Big Guns", "Energy Weapons", "Melee Weapons"],
   health=66, health_note="Power armor: 12 Head, 24 Torso, 12 Arms, 12 Legs", initiative=23, defense=1, carry=250, melee_bonus=3, luck=8,
   phys=10, enrg=10, rads=IMM, pois=IMM, loc=L((9, 9), (10, 10), (6, 6), (9, 9)),
   attacks=[atk("Agitated Recoil Compensated Tactical Targeting Plasma Rifle", "PER", "Energy Weapons", 15, 10, "Physical/Energy", ["Vicious"], ["Two-Handed"], "C", 3),
            atk("Big Bad Knife", "STR", "Melee Weapons", 17, 11, "Physical", ["Vicious"], ["Two-Handed"])],
   abilities=[ab("Big", "Frank Horrigan is bigger than most characters, towering over them. He receives an additional +1 health point per Level, but his Defense decreases by 1, to a minimum of 1. Further, he only suffers a critical hit if an attack inflicts 7+ damage (after damage resistance) in a single hit, rather than the normal 5+."),
              ab("Integrated Armor", "Frank Horrigan has become bonded with a suit of Power Armor, his STR is increased to 13 and he can breathe underwater and in toxic environments. They are immune to damage from falling and inflict 3CD Physical damage to all creatures within reach of their landing."),
              ab("Big Hands", "Frank Horrigan may wield Two-Handed weapons with one hand."),
              ab("Let Rip", "Once per combat, Frank Horrigan may 'let rip' a volley from his Plasma Rifle. This adds the weapon's Fire Rate of 3 to the weapon's damage for a single attack (for 13CD total)."),
              ab("Immune to Radiation", "Frank Horrigan reduces all Radiation damage suffered to 0 and cannot suffer any damage or effects from radiation."),
              ab("Immune to Poison", "Frank Horrigan reduces all Poison damage suffered to 0 and cannot suffer any damage or effects from poison."),
              ab("Stim Pump", "At the end of each of his turns, Frank Horrigan heals 3 health points."),
              ab("Legendary Damage", "Genetically modified for combat, Frank Horrigan is a master of his craft. His Plasma Rifle inflicts +3CD damage (included) and may use Let Rip once more per scene. When Frank Horrigan is reduced to below half of his maximum HP, he mutates, and his attacks become faster. While mutated, Frank Horrigan may spend 1 AP to make an additional major action to attack with his Plasma Rifle, and he does not suffer any increase in difficulty. In addition, he regains one use of Let Rip.")],
   items=["Agitated Recoil Compensated Tactical Targeting Plasma Rifle", "Big Bad Knife (Mutant Slayer's Combat Knife)"],
   description="Frank Horrigan was once a simple man, serving as a personal bodyguard to President Dick Richardson. This was not to last forever, as he was eventually demoted to patrol the Wastelands after an episode of psychosis. During a routine patrol, he came into contact with the FEV and the Enclave took notice. Moved to their oil rig headquarters for testing and observation, Frank Horrigan was kept inoculated and unconscious as he transformed. Already a man of impressive physique, stature, and low intellect, the FEV took to him naturally. Mixing this with the genetic tapering and enhancements of the Enclave, what came out of hibernation was more monster than man. Now fused to experimental power armor and having grown to a colossal size, Frank is unlike anything the Wasteland has seen. The Enclave preying on his low intelligence and prior allegiance to the president conditioned him to become their lap dog. An unforeseen result of his transformation was the genetic instability it has caused, and now, without the constant feed of stabilizers and drugs his armor provides, he would die. Strangely, Franky does not consider himself a mutant, often referring to others as \"muties\". This is not a mindset shared by his allies, who are so scared of this freak that they often blankly refuse to take part in any mission to which he is assigned. Frank is a violent man choosing guns and steel to resolve his problems over words, a decision he often comes to with alarming speed.")

ch(name="Gunner Conscript", lvl=4, type=1, keywords=["Human"], xp=31, family=GU,
   special=[5, 6, 6, 5, 5, 6, 4],
   skills={"athletics": 1, "bigGuns": 1, "energyWeapons": 3, "meleeWeapons": 2, "repair": 1, "science": 1, "smallGuns": 3, "survival": 1},
   tags=["Energy Weapons", "Small Guns"],
   health=10, initiative=12, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=2, enrg=2, rads=0, pois=0, loc=L((0, 0), (2, 2), (0, 1), (0, 1)),
   attacks=[atk("Submachine Gun", "AGI", "Small Guns", 9, 3, "Physical", ["Burst"], ["Inaccurate", "Two-Handed"], "C", 3)],
   abilities=[ab("Let Rip", "Once per combat the Gunner conscript may 'let rip' with a volley from their Submachine Gun. This adds the weapon's Fire Rate of 3 to the weapon's damage for a single attack (for 6CD total).")],
   items=["Combat Armor Chest Piece", "Military Fatigues", "Gunner Bandanna", "Submachine Gun", "8+4CD .45 Ammo", "Wealth 1"],
   description="Despite being the lowest rung of this militaristic gang, Gunner conscripts have a better chance of survival than your average raider with better equipment and some form of basic training. If a Gunner conscript shows a modicum of sense, they might just survive long enough to climb the ranks.")

ch(name="Gunner Sergeant", lvl=9, type=1, keywords=["Human"], xp=67, family=GU,
   special=[5, 7, 6, 6, 5, 7, 4],
   skills={"athletics": 3, "energyWeapons": 4, "explosives": 2, "medicine": 3, "smallGuns": 4, "survival": 2},
   tags=["Energy Weapons", "Small Guns"],
   health=15, initiative=14, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=3, enrg=3, rads=0, pois=0, loc=L((4, 4), (3, 3), (3, 3), (3, 3)),
   attacks=[atk("Powerful Combat Rifle", "AGI", "Small Guns", 11, 7, "Physical", qualities=["Two-Handed"], rng="M", rate=2),
            atk("Improved Laser Gun", "PER", "Energy Weapons", 11, 5, "Energy", ["Piercing 1"], ["Close Quarters"], "C", 2),
            frag(9)],
   abilities=[ab("Blood Type Tattoo", "All Gunners have their blood type tattooed on their foreheads to allow for quick battlefield care. When taking the First Aid action on another Gunner, the Gunner Sergeant heals 4 HP, in addition to any other effects. Any AP spent to heal additional HP heals twice as much, 2 HP per AP spent rather than 1."),
              ab("Prepared", "Gunner Sergeants are prepared for any eventuality and therefore have both a Powerful Combat Rifle and an Improved Laser Gun."),
              chain("the Gunner sergeant"),
              ab("Let Rip", "Once per combat, the Gunner conscript may 'let rip' with a volley from their Combat Rifle or Laser Gun. This adds the weapons' Fire Rate of 2 to the weapon's damage for a single attack (for 9CD total for the Combat Rifle or for 8CD total for the Laser Gun).")],
   items=["Sturdy Combat Armor Legs, Chest and Arms", "Heavy Combat Helmet", "Military Fatigues", "Powerful Combat Rifle", "8+4CD .45 Ammo", "Improved Laser Gun", "14 + 7CD Fusion Cells", "Gunner Bandanna", "Frag Grenade", "Wealth 2"],
   description="Climbing the ranks of the Gunners comes with several benefits, better arms, better armor, and more opportunities. Gunner sergeants can frequently be seen around the Commonwealth leading groups of rank-and-file Gunners on scavenging missions searching for more pre-War tech and fortifiable locations.")

ch(name="Gunner Commander", lvl=12, type=2, keywords=["Human"], xp=176, family=GU,
   special=[8, 8, 6, 7, 6, 7, 6], special_note="STR 11 and carry weight 260 lbs. in power armor",
   skills={"energyWeapons": 5, "explosives": 3, "pilot": 5, "repair": 3, "smallGuns": 5, "unarmed": 3},
   tags=["Energy Weapons", "Pilot", "Small Guns"],
   health=26, health_note="Power armor: 7 Head, Arms, Legs, 14 Chest", initiative=16, defense=1, carry=220, melee_bonus=3, luck=3,
   phys=8, enrg=7, rads=9, pois=0, loc=L((6, 4, 7), (8, 7, 9), (4, 3, 7), (4, 3, 7)),
   attacks=[atk("Unarmed", "STR", "Unarmed", 14, 5, "Physical"),
            atk("Recoil Compensated Plasma Rifle", "PER", "Energy Weapons", 13, 6, "Physical/Energy", qualities=["Two-Handed"], rng="C", rate=2),
            frag(11)],
   abilities=[power_armor("The Gunner commander", 11),
              ab("Let Rip", "Once per combat, the Gunner commander may 'let rip' with a volley from their Plasma Rifle. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 8CD total)."),
              chain("the Gunner commander"),
              ab("Vertibird Experience", "The Gunner commander has experience commanding Vertibirds. They gain a bonus d20 when making a test to pilot Vertibirds.")],
   items=["Power Armor Frame", "Full Set of T-45 Power Armor", "Recoil Compensated Plasma Rifle", "10 +5CD Plasma Cartridges", "Gunner Bandanna", "Frag Grenade", "Wealth 3"],
   description="The Gunner's mercenary nature means you'll only ever find them where there is profit to be made, whether this is taking jobs for caps or stripping down pre war ruins for tech and salvage. With well maintained weapons and Power Armor the Gunner Commanders embody the military ideal of the group. They excel at small squad tactics, fortifying and holding strategic locations. No matter the job Gunner Commanders have the skills to get it done.")

# Clint: the level line wasn't in the screenshot; level, rank and XP unknown.
ch(name="Clint", lvl=None, type=2, keywords=["Human"], xp=None, family=GU,
   special=[7, 8, 8, 7, 6, 6, 7], special_note="STR 11 and carry weight 260 lbs. in power armor",
   skills={"energyWeapons": 5, "explosives": 5, "science": 3, "smallGuns": 5, "survival": 2, "throwing": 3, "unarmed": 3},
   tags=["Energy Weapons", "Explosives", "Small Guns"],
   health=29, health_note="Power armor: 9 Arms, Legs, 21 Torso", initiative=16, defense=1, carry=220, melee_bonus=3, luck=4,
   phys=9, enrg=8, rads=9, pois=0, loc=L((0, 0, 0), (9, 8, 9), (5, 4, 7), (5, 4, 7)),
   attacks=[atk("Unarmed", "STR", "Unarmed", 14, 5, "Physical"),
            atk("Good Intentions", "PER", "Energy Weapons", 13, 3, "Energy", ["Burst", "Piercing 1"], ["Two-Handed", "Accurate", "Recon"], "M", 4),
            frag(13)],
   abilities=[ab("Power Armor", "Clint wears Power Armor. He uses the armor's STR of 11 instead of his own. He is immune to damage from falling and inflict 3CD Physical damage to all creatures within Reach of their landing."),
              ab("Disciplined Let Rip", "Clint may 'let rip' with a volley from Good Intentions. This adds the weapon's Fire Rate of 4 to the weapon's damage for a single attack (for 7CD total)."),
              chain("Clint", "a minor action")],
   items=["Power Armor Frame", "T-51 Power Armor Arms and Legs", "T-60 Power Armor Torso", "Good Intentions (Improved Automatic Barrel, Gyro Compensating Lens, Marksman's Stock, Recon Scope Laser Rifle with Enraging)", "14 + 7CD Fusion cells", "Gunner bandanna", "frag grenade", "Wealth 3"],
   description="A former member of the Minutemen, Clint became disillusioned with their cause when he began to suspect they didn't have the power to bring order to the Commonwealth. At first, he neglected his duties to protect settlements that relied upon the Minutemen, but during the Quincy Massacre, he showed his true colors. Betraying the Minutemen and executing their leader, Colonel Hollis, to gain the rank of lieutenant within the Gunners. Clint's journey through the ranks to becoming one of the Gunner leaders of Quincy was paved with good intentions.")
