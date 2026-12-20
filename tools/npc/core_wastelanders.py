# Core rulebook wastelanders and the intro quest (0029). The intro quest's
# Synth Strider is the core one plus Let Rip (added as an option on it), and
# its two Synth Replica pages share one stat block (the fuller one is kept).
from core_creatures import IMM, atk, ab, imm_rad, imm_poi
from core_robots_mutants import robot, imm_dis, imm_fear
from core_factions import L, chain, unarmed, let_rip, machete, molotov

C = []
def cr(**k): C.append(k)
P = []
def ch(**k): P.append(k)

def dbs(tn, dmg): return atk("Double-Barrelled Shotgun", "AGI", "Small Guns", tn, dmg, "Physical", ["Spread", "Vicious"], ["Inaccurate", "Two-Handed"], "C")
def auto_pistol(): return atk("10mm Auto Pistol", "AGI", "Small Guns", 8, 3, "Physical", ["Burst"], ["Close Quarters", "Inaccurate"], "C", 4)
ARMOR1 = L((0, 0), (1, 1), (1, 1), (1, 1))
THIRD_GEN = ab("Third-Generation Synth", "These synths can pass as human, and any attempt to inspect them reveals them to be human. Third-generation synths can only be identified after death by the recovery of their Synth Component. A third-generation synth posing as a known figure gains a bonus 2d20 to any rolls relating to impersonating the individual, including recalling knowledge and expressing their mannerisms.")
def synth_set(n): return [robot(n), imm_poi(n), imm_rad(n), imm_fear(n), imm_dis(n)]
TRADER_ABILITIES = [
    ab("Let Rip", "Once per combat, the Merchant may 'let rip' with a volley from their 10mm Auto Pistol. This adds the weapon's Fire Rate of 4 to the weapon's damage for a single attack (for 7CD total), and allows them to use the Burst damage effect without spending ammo."),
    ab("Master Trader", "When making an opposed test with Barter, the merchant generates one automatic success in addition to any they roll."),
    ab("Shopkeep", "The merchant is accompanied by a pack brahmin or is running a shop.They have 6d20 caps on their person for trade. The GM determines the goods available.")]
TRADER_SKILLS = {"barter": 4, "lockpick": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 3, "speech": 3, "survival": 2, "unarmed": 2}

# --- wastelanders --------------------------------------------------------
ch(name="Children of Atom", lvl=6, type=1, keywords=["Human"], xp=45, family="Wastelanders",
   special=[5, 5, 6, 8, 5, 5, 5],
   skills={"barter": 1, "energyWeapons": 3, "meleeWeapons": 1, "repair": 1, "sneak": 2, "speech": 3, "survival": 4},
   tags=["Survival"],
   health=14, initiative=10, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=2, pois=0, loc=L((0, 0, 2), (1, 1, 2), (1, 1, 2), (1, 1, 2)),
   attacks=[unarmed(5, 2), atk("Gamma Gun", "AGI", "Energy Weapons", 8, 3, "Radiation", ["Piercing", "Stun"], ["Blast", "Inaccurate"], "M", 1)],
   abilities=[ab("Atoms Glow", "Children of Atom are used to living in some of the most radioactive parts of the wasteland, and often seem to suffer little to no effect from the radiation. Whether this is luck, genetic disposition or truly proof of Atom's existence, they gain +2 to their Radiation DR.")],
   items=["Tough Clothing", "Gamma Gun", "2d20 Gamma Rounds", "Wealth 1"],
   description="Some claim they are religious fanatics; others see them as a cult, but either way the Children of Atom can be found across the wasteland worshiping radioactive material and its effects. They often congregate in sites that are high in radiation, even more so if there is something physical for them to worship such as the impact crater of a nuclear bomb. Strangely, the Children of Atom seem to suffer decreased effects to radiation, with some living near sources a hundred times the safe limit without suffering sickness or ghoulification. When encountered in the wasteland they often try to spread the word of Atom, but some groups can be paranoid and turn hostile towards outsiders.")

ch(name="Gunner", lvl=6, type=1, keywords=["Human"], xp=45, family="Wastelanders",
   special=[5, 6, 6, 5, 5, 7, 4],
   skills={"athletics": 1, "bigGuns": 2, "energyWeapons": 3, "meleeWeapons": 3, "science": 2, "smallGuns": 3, "survival": 1},
   tags=["Energy Weapons", "Small Guns"],
   health=12, initiative=13, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=2, enrg=2, rads=0, pois=0, loc=L((0, 0), (2, 2), (1, 2), (2, 2)),
   attacks=[atk("Unarmed", "STR", "Unarmed", 5, 4, "Physical"),
            atk("Laser Gun", "AGI", "Energy Weapons", 10, 4, "Energy", ["Piercing"], rng="C", rate=2, note="OR"),
            atk("Combat Rifle", "AGI", "Small Guns", 10, 5, "Physical", qualities=["Two-Handed"], rng="M", rate=2)],
   abilities=[ab("Let Rip", "Once per combat, the Gunner may 'let rip' with a volley from their Combat Rifle or Laser Gun. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 7CD total).")],
   items=["Combat Armor Chest Piece", "Leather Leg x2", "Leather Arm x2", "Combat Rifle or Laser Gun", "Wealth 2"],
   description="The gunners are perhaps the most prolific of the wasteland's toughs aside from raiders. While they advertise as guns for hire, getting close enough to offer them the caps for a job can prove to be difficult. Often choosing destroyed overpasses as bases of operation with some choosing to use elevators to reach the upper levels and stay off the ground, the gunners are highly territorial. They defend the areas they occupy fiercely and are even known to use reprogrammed Assaultrons as part of their weapons arsenal.")

ch(name="Mercenary", lvl=6, type=1, keywords=["Human"], xp=45, family="Wastelanders",
   special=[6, 6, 6, 5, 5, 6, 4],
   skills={"athletics": 1, "bigGuns": 1, "energyWeapons": 1, "medicine": 1, "meleeWeapons": 2, "smallGuns": 3, "sneak": 2, "speech": 1, "survival": 1, "unarmed": 1},
   tags=["Melee Weapons", "Small Guns", "Sneak"],
   health=12, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=2, enrg=2, rads=0, pois=0, loc=L((0, 0), (2, 2), (2, 2), (2, 2)),
   attacks=[unarmed(7, 2),
            atk("Combat Rifle", "AGI", "Small Guns", 9, 2, "Physical", qualities=["Two-Handed"], rng="M", rate=2),
            dbs(8, 6), molotov(7, 4, "See below.")],
   abilities=[let_rip("Mercenary", "Combat Rifle", 7)],
   items=["Combat Armor Chest Piece", "Combat Armor Leg x2", "Combat Armor Arm x2", "Combat Rifle", "Wealth 2"],
   description="Like the gunners, there are many other individuals and groups whose weapons and violence can be bought for caps. Many can be found escorting merchants, protecting them from the dangers of raiders and wildlife, while some protect settlements or private individuals. You can expect to pay dearly for a well-trained mercenary who knows the area and its dangers well, but there are plenty who would just as quickly turn on you for the right number of caps.")

ch(name="Minuteman", lvl=7, type=1, keywords=["Human"], xp=39, family="Wastelanders",
   special=[6, 7, 5, 7, 5, 5, 4],
   skills={"athletics": 1, "energyWeapons": 3, "medicine": 1, "meleeWeapons": 2, "repair": 2, "smallGuns": 3, "sneak": 1, "speech": 2, "survival": 1},
   tags=["Small Guns", "Survival"],
   health=12, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARMOR1,
   attacks=[unarmed(6, 3), atk("Laser Musket", "AGI", "Energy Weapons", 8, 5, "Energy", ["Piercing"], ["Two-Handed"], "M")],
   abilities=[],
   items=["Tough Clothing", "Wealth 2"],
   description="Sometimes thought of as the people's militia, the Minutemen were once a prominent faction throughout the Commonwealth. Their influence has dwindled in recent years however but several them still do what they can to help those in need. From helping to establish settlements and then defending them from dangers, the sight of a Minute Man is always welcome.")

ch(name="Railroad Agent", lvl=7, type=1, keywords=["Human"], xp=39, family="Wastelanders",
   special=[5, 7, 6, 6, 6, 5, 4],
   skills={"barter": 1, "energyWeapons": 1, "lockpick": 2, "medicine": 1, "meleeWeapons": 1, "repair": 1, "science": 2, "smallGuns": 2, "sneak": 3, "speech": 1, "survival": 2},
   tags=["Small Guns", "Sneak"],
   health=13, initiative=12, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARMOR1,
   attacks=[unarmed(5, 2), atk("Hunting Rifle", "AGI", "Small Guns", 7, 6, "Energy", ["Piercing"], ["Two-Handed"], "M")],
   abilities=[ab("Railroad Agent", "When working undercover, the Railroad agent gains a bonus d20 in any Speech tests where deception is involved.")],
   items=["Tough Clothing", "Wealth 2"],
   description="The underground faction of the Railroad seeks to liberate third-generation synths from the Institutes control. Railroad agents often work undercover, acting and dressing as discreetly as possible. They rarely act in the open, preferring to resort to subterfuge to carry out their mission. Despite this, they have no issue in taking up arms against those who might stand in their way, or stand with their enemies, such as the Brotherhood of Steel.")

ch(name="Institute Scientist", lvl=7, type=1, keywords=["Human"], xp=39, family="Wastelanders",
   special=[4, 8, 5, 5, 8, 5, 4],
   skills={"energyWeapons": 2, "medicine": 4, "repair": 4, "science": 5, "speech": 3},
   tags=["Medicine", "Science"],
   health=12, initiative=12, defense=1, carry=190, melee_bonus=None, luck=None,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[unarmed(4, 2), atk("Institute Laser", "AGI", "Energy Weapons", 10, 4, "Energy", ["Vicious", "Burst"], ["Close Quarters", "Inaccurate"], rate=3)],
   abilities=[ab("Lab Coat", "Between the utility of the design, and simply feeling smarter while wearing one, a lab coat allows you to re-roll a single d20 on one INT based skill test you make each scene.")],
   items=["Lab Coat", "Institute Laser", "2d20 Fusion Cells"],
   description="Most of the human individuals who reside within the Institute are scientists with varying backgrounds and fields of specialty. They can oversee projects that require knowledge of everything from robotics, biology, synthetic tissue creation, physics and genetics to name just a few and are the Institute's best resource for improving and developing technology.")

ch(name="Trader / Caravan Merchant", lvl=4, type=2, keywords=["Human"], xp=62, family="Wastelanders",
   special=[5, 6, 6, 9, 8, 5, 5], skills=TRADER_SKILLS, tags=["Barter", "Speech", "Survival"],
   health=15, initiative=13, defense=1, carry=200, melee_bonus=None, luck=3,
   phys=1, enrg=2, rads=0, pois=0, loc=L((0, 0), (1, 2), (1, 2), (1, 2)),
   attacks=[unarmed(7, 2), auto_pistol(), dbs(8, 6), molotov(7, 4, "See below.")],
   abilities=TRADER_ABILITIES, caps="6d20",
   items=["Drifter Outfit", "10mm Auto Pistol", "Wealth 6"],
   description="Traders and merchant caravans can be found in almost every large settlement and traveling most major highways routes across the wasteland. In settlements some set up permanent shops for patrons to visit, using abandoned buildings or makeshift stalls to sell their wares. Some merchants prefer to travel from place to place, trading and buying at each stop and occasionally on the way to the passing traveler. Merchants rarely travel alone however, using brahmin as beasts of burden and employing mercenaries as guards. Even traders with permanent stalls often employ some form of security or have a trusty weapon tucked away for emergencies.")

ch(name="Vault Dweller", lvl=7, type=1, keywords=["Human"], xp=52, family="Wastelanders",
   special=[5, 6, 7, 6, 6, 6, 5],
   skills={"barter": 2, "energyWeapons": 1, "medicine": 1, "meleeWeapons": 2, "repair": 2, "science": 3, "smallGuns": 3, "survival": 2, "unarmed": 1},
   tags=["Barter", "Repair", "Small Guns", "Survival"],
   health=14, initiative=10, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=2, pois=0, loc=L((0, 0, 0), (1, 1, 2), (1, 1, 2), (1, 1, 2)),
   attacks=[unarmed(7, 3), atk("10mm Pistol", "AGI", "Small Guns", 9, 4, "Physical", qualities=["Close Quarters", "Reliable"], rng="C", rate=2)],
   abilities=[ab("Vault Kid", "Your healthier start to life at the hands of trained doctors and sophisticated autodocs means you reduce the difficulty of all END tests to resist the effects of disease. You may also work with the gamemaster to determine what sort of experiment took place within your vault. Once per quest, the GM may introduce a complication which reflects the nature of the experiment you unwittingly took part in, or introduce a complication related to your early life of isolation and confinement within the vault. If the GM does this, you immediately regain one Luck point."),
              ab("Educated", "You have one additional tag skill."),
              ab("Gifted", "You choose two S.P.E.C.I.A.L attributes and increase them by +1.")],
   items=["Vault Jumpsuit", "10mm pistol", "2d20 10mm rounds", "Wealth 2"],
   description="Across the wastes some vaults house, or once housed, human populations. Those who lived within the vaults are known to the outside word as Vault Dwellers. For some it is a rare sight in the wasteland to see the striking blue of a Vault-Tec jumpsuit, with most vaults still being sealed or meeting a tragic fate at the fault of one of Vault-Tec's abominable experiments. There are some vaults in the commonwealth that will open their doors to outsiders for trade however, and not all populations suffered lasting ruin at the hands of the makers of the fallout shelters.")

ch(name="Wastelander", lvl=2, type=1, keywords=["Human"], xp=17, family="Wastelanders",
   special=[7, 6, 7, 4, 5, 6, 4],
   skills={"athletics": 1, "barter": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 2, "speech": 1, "survival": 2, "unarmed": 1},
   tags=["Small Guns", "Survival"],
   health=8, initiative=11, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARMOR1,
   attacks=[unarmed(6, 2), machete(7, 3), dbs(8, 5)],
   abilities=[],
   items=["Road Leathers", "Double-Barreled Shotgun", "Wealth"],
   description="Wastelander is the colloquial name given to the masses of individuals who roam, travel, and settle across the wasteland. Many are unextraordinary people who just seek to survive by any means necessary. Some are more competent than others when it comes to combat, while others might possess unique skills reflecting their background and life experience. They can hail from any settlement across the commonwealth and from any background.")

cr(name="Zetan", lvl=8, keywords=["Alien"], xp=38, family="Wastelanders",
   body=7, mind=5, melee=0, guns=4, other=2, health=14, initiative=12, defense=1,
   phys=1, enrg=3, rads=0, pois=0,
   attacks=[atk("Alien Blaster", "Body", "Guns", 11, 5, "Energy", qualities=["Blast", "Reliable"], rng="C", rate=2)],
   abilities=[ab("Alien", "The Zetan cannot be reasoned with or influenced by Speech tests.")],
   items=["Alien Blaster", "5d20 alien blaster rounds"],
   description="Sightings of these extra-terrestrial beings have been rare in the wasteland. The Commonwealth itself is rumored to be home to the crash site of one of these alien ships. Zetans stand shorter than the average human with yellow-green skin. They are bi-pedal and have two arms that end in three elongated fingers. Their heads are pear-shaped, with an enlarged cranium, two jet black eyes, the semblance of nostrils and sharp pointed teeth. If wounded, their blood appears to be a light green color which darkens as it dries, and damage to the cranium often reveals green colored brain matter. They carry a unique alien blaster pistol which uses a technology not found on earth.")

# --- intro quest ---------------------------------------------------------
Q = "Intro Quest"
ch(name="Ghoul", lvl=2, type=2, keywords=["Mutated", "Human"], xp=34, family=Q,
   special=[7, 7, 8, 5, 5, 7, 4],
   skills={"athletics": 1, "meleeWeapons": 2, "repair": 2, "smallGuns": 1, "sneak": 1, "survival": 3, "throwing": 2, "unarmed": 1},
   tags=["Repair", "Small Guns", "Survival"],
   health=14, initiative=16, defense=1, carry=220, melee_bonus=1, luck=2,
   phys=1, enrg=1, rads=IMM, pois=0, loc=ARMOR1,
   attacks=[unarmed(8, 3), dbs(10, 5)],
   abilities=[imm_rad("ghoul"),
              ab("Ghoul", "A ghoul is healed by radiation. They regain 1HP for every 3 points of Radiation damage inflicted upon them."),
              ab("Heedless of Harm", "The ghoul suffers 1 physical damage, ignoring all damage resistance, for each complication rolled. However, when the ghoul makes an attack and buys one or more dice by spending Action Points, they may re-roll 1d20.")],
   items=["Tough clothing", "Double-Barreled Shotgun", "Wealth 1"], description=None)

ch(name="Quartermaster", lvl=4, type=2, keywords=["Human"], xp=62, family=Q,
   special=[5, 6, 6, 9, 8, 5, 5], skills=TRADER_SKILLS, tags=["Speech", "Survival"],
   health=15, initiative=13, defense=1, carry=200, melee_bonus=None, luck=3,
   phys=1, enrg=2, rads=0, pois=0, loc=L((0, 0), (1, 2), (1, 2), (1, 2)),
   attacks=[unarmed(7, 2), auto_pistol()],
   abilities=TRADER_ABILITIES, caps="6d20",
   items=["Drifter Outfit", "10mm Auto Pistol", "Wealth 6"], description=None)

ch(name="Scavenger", lvl=2, type=1, keywords=["Human"], xp=17, family=Q,
   special=[5, 5, 6, 5, 5, 6, 4],
   skills={"athletics": 1, "barter": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 2, "speech": 1, "survival": 2, "unarmed": 2},
   tags=["Small Guns", "Survival"],
   health=8, initiative=11, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARMOR1,
   attacks=[unarmed(6, 2), machete(7, 3), dbs(8, 5)],
   abilities=[],
   items=["Road Leathers", "Double-Barreled Shotgun", "Wealth 1"], description=None)

cr(name="Synth Replica", lvl=4, keywords=["Robotic", "Synth"], xp=31, family=Q,
   body=6, mind=5, melee=2, guns=2, other=2, health=10, initiative=11, defense=1,
   phys=2, enrg=3, rads=IMM, pois=IMM, dr_note="Head, Legs, Arms: 2 Phys. DR, 3 Energy DR. Torso: 1 Phys. DR, 2 Energy DR.",
   attacks=[atk("Institute Laser", "Body", "Guns", 8, 4, "Energy", ["Vicious", "Burst"], ["Close Quarters", "Inaccurate"], "C", 3),
            atk("Shock Baton", "Body", "Melee", 8, 5, "Energy", rng="C")],
   abilities=synth_set("synth") + [THIRD_GEN,
              ab("Doppelgangers", "Some of the synth replicas are built to replicate the player characters! Replace the attacks for a doppelganger with the weapons used by the player character they are replicating. In addition, a doppelganger gains +1 Defense against any attacks made by the PC they are replicating: it's just too weird to attack someone that looks just like you.")],
   items=["Institute Laser Gun (Photon Exciter, Improved Barrel)", "Shock Baton", "3d20 Fusion Cells", "Synth Leg x2", "Synth Arm x2", "Synth Helmet x1"],
   description=None)

ch(name="Jessie Pedigrue (Synth Replica)", lvl=4, type=2, keywords=["Human"], xp=62, family=Q,
   special=[6, 7, 7, 6, 6, 7, 5],
   skills={"athletics": 2, "energyWeapons": 3, "meleeWeapons": 2, "repair": 1, "science": 3, "sneak": 1, "speech": 2, "survival": 1, "unarmed": 1},
   tags=["Energy Weapons", "Science", "Speech"],
   health=16, initiative=16, defense=1, carry=210, melee_bonus=None, luck=3,
   phys=1, enrg=1, rads=IMM, pois=IMM, loc=ARMOR1,
   attacks=[unarmed(7, 2), atk("Stun Baton", "STR", "Melee Weapons", 8, 6, "Energy", ["Stun"]),
            atk("Modified Institute Laser Pistol", "PER", "Energy Weapons", 10, 3, "Energy", ["Burst", "Vicious"], ["Close Quarters", "Inaccurate"], "C", 3)],
   abilities=synth_set("synth") + [THIRD_GEN,
              ab("Let Rip", "Once per combat, the synth may 'let rip' with a volley from their Institute Laser Pistol. This adds the weapon's Fire Rate of 3 to the weapon's damage for a single attack (for 6CD total) and allows them to use the Burst damage effect without spending ammo.")],
   items=["Tough Clothing", "Modified Institute Laser Pistol (Photon Exciter)", "Wealth 2"],
   description=None)

cr(name="Incomplete Synth", lvl=2, keywords=["Robotic", "Synth"], xp=31, family=Q,
   body=5, mind=4, melee=2, guns=1, other=1, health=8, initiative=9, defense=1,
   phys=0, enrg=0, rads=IMM, pois=IMM,
   attacks=[atk("Unarmed", "Body", "Melee", 7, 2, "Physical", rng="C")],
   abilities=synth_set("synth"),
   salvage="Salvaging an incomplete synth yields 2CD uncommon materials.", description=None)

ch(name="Chief Scientist", lvl=2, type=2, keywords=["Human"], xp=34, family=Q,
   special=[5, 7, 6, 6, 8, 5, 6],
   skills={"barter": 1, "energyWeapons": 1, "explosives": 1, "medicine": 2, "repair": 2, "science": 4, "sneak": 1, "speech": 1, "survival": 1},
   tags=["Energy Weapons", "Repair", "Science"],
   health=14, initiative=14, defense=1, carry=200, melee_bonus=None, luck=3,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[unarmed(5, 2), atk("Institute Laser Pistol", "PER", "Energy Weapons", 9, 3, "Energy", ["Burst"], ["Close Quarters", "Inaccurate"], "C")],
   abilities=[ab("Let Rip", "Once per combat, the chief scientist may 'let rip' with a volley from their Institute Laser Pistol. This adds the weapon's Fire Rate of 3 to the weapon's damage for a single attack (for 6CD total) and allows them to use the Burst damage effect without spending ammo."),
              ab("Protect Me!", "When attacked while at least one robotic synth is within the same zone, the chief scientist may spend 1 Luck point to increase their Defence by +2 against that attack.")],
   items=["Labcoat", "Institute Laser Pistol", "Robot Repair Kit", "Stimpak", "Dose of Mentats", "Wealth 3"], description=None)

# The intro quest's Synth Strider: same block plus Let Rip.
STRIDER_OPTIONS = [ab("Let Rip (intro quest)", "Once per combat, the synth strider may 'let rip' with a volley from their Institute Laser. This adds the weapon's Fire Rate of 3 to the weapon's damage for a single attack (for 9CD total) and allows them to use the Burst damage effect without spending ammo.")]

# Sidebar "Not Just Smoothskins": any NPC character can be a ghoul.
GHOUL_VARIANT = "Not Just Smoothskins: any NPC character can be a ghoul. Replace the Human keyword with the Ghoul keyword, add Immune to Radiation, and add Ghoul (a ghoul is healed by radiation; they regain 1HP for every 3 points of Radiation damage inflicted upon them)."
