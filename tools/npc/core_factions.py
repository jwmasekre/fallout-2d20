# Core rulebook synths, turrets, Brotherhood of Steel and raiders (0028).
# A location the book leaves out of a DR entry has 0 there.
from core_creatures import IMM, atk, ab, imm_rad, imm_poi, little, aggressive
from core_robots_mutants import robot, imm_dis, imm_fear, salvage

def L(head, torso, arms, legs):
    """(phys, energy, rad) per location -> the generator's loc dict"""
    return {"head": head, "torso": torso, "la": arms, "ra": arms, "ll": legs, "rl": legs}

def turret_robot(n): return ab("Robot", f"The {n} is a robot. It is immune to the effects of starvation, thirst, and suffocation. It is also immune to Poison and Radiation damage. However, machines cannot use food and drink or other consumables, they do not heal naturally, and the Medicine skill cannot be used to heal them: damage to them must be repaired (p.34).")
def turret_set(n): return [turret_robot(n), imm_poi(n), imm_rad(n), imm_dis(n)]
def synth_set(n): return [robot(n), imm_poi(n), imm_rad(n), imm_fear(n), imm_dis(n)]

C = []
def cr(**k): C.append(k)

cr(name="Synth", lvl=4, keywords=["Robotic", "Synth"], xp=31, family="Synths",
   body=6, mind=5, melee=2, guns=2, other=2, health=10, initiative=11, defense=1,
   phys=2, enrg=3, rads=IMM, pois=IMM, dr_note="Head, Legs, Arms: 2 Phys. DR, 3 Energy DR. Torso: 1 Phys. DR, 2 Energy DR.",
   attacks=[atk("Institute Laser", "Body", "Guns", 8, 4, "Energy", ["Vicious", "Burst"], rng="M", rate=3),
            atk("Shock Baton", "Body", "Melee", 8, 5, "Energy", rng="C")],
   abilities=synth_set("synth"),
   items=["Institute Laser Gun (Photon Exciter, Improved Barrel)", "Shock Baton", "3d20 Fusion Cells", "Synth Leg x2", "Synth Arm x2", "Synth Helmet"],
   description="These first-generation synths are usually encountered in packs of four or more in Institute-controlled or -protected areas areas. They resemble humans in form and shape only, with most not even possessing synthetic skin, instead they appear like terrifying robotic caricatures, with mechanical parts where organs would be, and metal frames for bones. While intelligent and combat capable, they do not possess the higher sentience of third-generation synths.")

STURDY = ["Institute Laser Gun (Boosted Photon Agitator, Long Barrel, Short Scope)", "Shock Baton", "3d20 Fusion Cells",
          "Sturdy Synth Helmet", "Sturdy Synth Chest piece", "Sturdy Synth Leg x2", "Sturdy Synth Arm x2"]
cr(name="Synth Strider", lvl=7, keywords=["Robotic", "Synth"], xp=52, family="Synths",
   body=6, mind=6, melee=4, guns=4, other=3, health=13, initiative=12, defense=1,
   phys=3, enrg=4, rads=IMM, pois=IMM,
   attacks=[atk("Institute Laser", "Body", "Guns", 10, 6, "Energy", ["Vicious", "Burst"], rng="M", rate=3),
            atk("Shock Baton", "Body", "Melee", 10, 5, "Energy", rng="C")],
   abilities=synth_set("synth strider"), items=STURDY,
   description="Synth striders are similar to ordinary synths in that they too do not possess the same sentience as those of the third generation and can also be found protecting Institute assets and locations. Striders however are second generation synths and resemble a human more than their first-generation counterparts. Often they have at least partial covering of their mechanical organs and limbs with what appears to be an early attempt at synthetic skin, though for many synths this has aged poorly and is missing in places to expose the robotics beneath. Synth striders also have faces which more closely resemble a human face, with some having near complete facial features, though they seem to lack hair. They are stronger and hardier than first-generation synths and are more capable in a fight.")

cr(name="Synth Trooper", lvl=16, keywords=["Robotic", "Synth"], xp=52, family="Synths",
   body=10, mind=6, melee=5, guns=5, other=5, health=26, initiative=16, defense=1,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=[atk("Institute Laser", "Body", "Guns", 15, 6, "Energy", ["Vicious", "Burst"], rng="M", rate=3),
            atk("Shock Baton", "Body", "Melee", 15, 5, "Energy", rng="C")],
   abilities=[robot("synth trooper"), imm_poi("synth trooper"), imm_rad("synth trooper"), imm_dis("synth trooper"),
              imm_fear("synth trooper"), aggressive("synth trooper")],
   items=STURDY,
   description="Used as the standard 'soldier' for the Institute, synth troopers are second-generation synths who are built to withstand heavy combat. While they share many similarities to other second-generation synths, such as having a full 'skin' covering and vaguely complete human features, they do not look human in the way third-generation synths do. They do however, have significant upgrades to their ability to use both ranged and melee weapons, and also wear armor which is built onto their bodies, making them significantly more durable in combat. Often one or more troopers can be in groups with other synths and synth striders, carrying Institute weaponry.")

TURRETS = "Used by the U.S. military as automated security and by some private institutions to provide protection against trespassers, turrets can be found anywhere from government buildings, military bases and have even been repurposed and reprogrammed to defend settlement outposts and raider camps. All turrets, whether they are free-standing or wall-mounted feature enhanced targeting cards within their circuitry for precision shooting as well as biometric scanners, allowing them to distinguish friend from foe."
def turret(name, lvl, xp, body, guns, hp, init, df, phys, enrg, gun, wall, ammo, desc):
    n = "laser turret" if "Laser" in name else "machine gun turret"
    abilities = turret_set(n) + ([little(n)] if wall else [])
    cr(name=name, lvl=lvl, keywords=["Robot"], xp=xp, family="Turrets", family_text=TURRETS,
       body=body, mind=5, melee=None, guns=guns, other=None, health=hp, initiative=init, defense=df,
       phys=phys, enrg=enrg, rads=IMM, pois=IMM, attacks=[gun], abilities=abilities,
       salvage=salvage(n, f"3d20 {ammo}. Salvage also yields 2CD uncommon materials."), description=desc)

def mg(tn, dmg, stun=True): return atk("Machine Gun", "Body", "Guns", tn, dmg, "Physical", (["Stun"] if stun else []) + ["Burst"], rng="M", rate=3)
def lg(tn, dmg): return atk("Laser Gun", "Body", "Guns", tn, dmg, "Energy", ["Piercing", "Burst"], rng="M", rate=3)

turret("Machine Gun Turret Mk I", 5, 38, 6, 3, 11, 11, 1, 1, 1, mg(9, 5), False, "5.56mm rounds",
       "This automated turret is a free-standing unit that can be placed on any flat, level surface which has enough room for its tripod base. The heavy armor that the turret is constructed with is often painted a dark green color and sometimes still bears the original decals labeling them as MK I models. Turrets are a formidable deterrent, firing 5.56mm rounds at a rapid pace with immense precision thanks to the advanced targeting system. These systems can be hacked and reprogrammed if the turret is connected to a terminal.")
turret("Machine Gun Turret Mk III", 10, 74, 8, 4, 18, 13, 1, 2, 1, mg(12, 7), False, "5.56mm rounds",
       "An improvement over the MK I model, the MK III was built to be much hardier, featuring improved armor plating and the use of high powered 5.56mm rounds. As with the MK I models, they also feature a dark green paint job, a tripod base, and the same enhanced targeting systems.")
turret("Machine Gun Turret Mk V", 14, 102, 9, 5, 23, 15, 1, 4, 2, mg(14, 9), False, "5.56mm rounds",
       "The MK V version of the machine gun turret is like its predecessors in many ways. These turrets however were designed to not only pepper their targets with bullets, but also to stun them as well, making them more susceptible to the heavy fire. MK V turrets use incendiary 5.56mm ammunition and can be spotted by their darker grey-green paint scheme.")
turret("Machine Gun Turret (Wall Mount)", 5, 38, 6, 3, 9, 11, 2, 1, 1, mg(9, 5, False), True, "10mm rounds",
       "Wall-mounted machine gun turrets are much smaller than their free-standing counterparts. They are housed in small semi-spherical cases which can be attached to walls or ceilings and if placed well can blend in with their environment easily. These smaller turrets fire 10mm ammunition but make up for their smaller bullet size with the high spread nature of their attacks and the likely hood of there being several in a single area. Although they have a small form factor, these turrets feature the same advanced targeting technology and biometric scanners as free-standing turrets.")
turret("Machine Gun Turret 3 Shot (Wall Mount)", 10, 74, 8, 5, 13, 13, 2, 2, 1, mg(13, 5, False), True, "10mm rounds",
       "The three-shot version of the wall-mounted machine gun turret is capable of an increased rate of fire, acting like a smaller wall mounted mini gun. It also fires 10mm ammunition but its ability to fire three rounds at once leads to an increased damage to its targets especially at close range.")
turret("Laser Turret (Wall Mount)", 5, 38, 6, 3, 9, 11, 2, 1, 2, lg(9, 4), True, "fusion cells",
       "Laser turrets have no free-standing equivalent but have a similar construction to wall-mounted machine gun turrets. Instead of firing 10mm rounds, laser turrets fire an energy beam similar to those found in laser pistols and rifles. This variant fires a single laser repeatedly in rapid succession. Like other turrets, they guard vaults, office buildings and military bases.")
turret("Laser Turret 3-Shot (Wall Mount)", 10, 74, 8, 5, 13, 13, 2, 2, 2, lg(13, 7), True, "fusion cells",
       "A variant on the standard laser turret, this 3-shot model fires rapidly enough that its speed almost match that of a Gatling laser though what they gain in damage they lose in accuracy. The spread of this weapon is greater than its single shot counterpart, making it capable of hitting several targets in a single burst.")

# --- characters ---------------------------------------------------------
P = []
def ch(**k): P.append(k)

ch(name="Synth Courser", lvl=11, type=2, keywords=["Robotic", "Synth"], xp=162, family="Synths",
   special=[7, 8, 8, 6, 8, 7, 4],
   skills={"energyWeapons": 4, "lockpick": 2, "meleeWeapons": 3, "repair": 3, "science": 4, "sneak": 4, "speech": 3, "unarmed": 2},
   tags=["Energy Weapons", "Melee Weapons", "Science", "Sneak"],
   health=23, initiative=17, defense=2, carry=220, melee_bonus=1, luck=2,
   phys=4, enrg=5, rads=IMM, pois=IMM,
   loc=L((2, 2), (4, 5), (4, 5), (4, 5)),
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 9, 2, "Physical"),
            atk("Institute Laser", "AGI", "Energy Weapons", 11, 6, "Energy", ["Vicious", "Burst"], ["Two-Handed"], "M", 4)],
   abilities=synth_set("synth courser") + [
       ab("Institute Access", "The synth courser can make use of the teleporter technology used by the Institute to enter and leave the Institute as needed."),
       ab("Third-Generation Synth", "These synths can pass as human, and any attempt to inspect them reveals them to be human. Third-generation synths can only be identified after death by the recovery of their Synth Component. A Third-generation synth posing as a known figure gains a bonus 2d20 to any rolls relating to impersonating the individual, including recalling knowledge and expressing their mannerisms.")],
   items=["Synth Component", "Heavy Synth Chest Piece", "Heavy Synth Arm", "Heavy Synth Leg", "Institute Laser Rifle (Full Stock, Boosted Photon Agitator, Improved Long Barrel)"],
   description="Synth coursers are feared by those who know of their existence. These third-generation synths act under the Synth Retention Bureau branch of the Institute, who send them out to reclaim escaped synths, as well as a number of other sensitive missions. Coursers are highly trained and possess abnormally high strength and constitution. When a third-generation synth is selected to become a courser, they receive upgrades to their neurological implants that gives them specialist weapons, combat, and espionage knowledge in order for them to carry out their missions. They also receive an implant of a courser chip, which allows them to be tracked and provides them the ability to teleport in and out of the Institute. Coursers all have the 'X' designation as the first letter of their identification number.")

BOS = "The Brotherhood of Steel are either known as an organization committed to protecting and serving humanity, or an overzealous order who would reign as tyrants over the wasteland and its people, depending on who you asked. The Brotherhood is committed to their order and structure as well as their mission to keep dangerous technology out of the hands of the undeserving and undesirable. No matter your option on the Brotherhood of Steel, there is no denying they have a strong chain of command and a goal that unifies them. This can make them make strong allies or formidable enemies."
def chain(n): return ab("The Chain That Binds", f"As a major action, {'an' if n[0] in 'AEIOU' else 'a'} {n} can order a Brotherhood character of lower level to immediately perform a major action. The {n} assists that action with CHA + Speech.")
def unarmed(tn, dmg): return atk("Unarmed Strike", "STR", "Unarmed", tn, dmg, "Physical")
def long_laser(tn, dmg=5, name="Long Laser Rifle"): return atk(name, "AGI", "Energy Weapons", tn, dmg, "Energy", ["Piercing 1"], ["Two-Handed"], "M", 2)

ch(name="Elder", lvl=10, type=3, keywords=["Human"], xp=222, family="Brotherhood of Steel", family_text=BOS,
   special=[7, 8, 8, 9, 8, 7, 7],
   skills={"athletics": 1, "barter": 1, "energyWeapons": 4, "medicine": 1, "meleeWeapons": 2, "pilot": 2, "repair": 1, "science": 4, "sneak": 1, "speech": 5, "survival": 3, "unarmed": 2},
   tags=["Energy Weapons", "Science", "Speech"],
   health=32, initiative=19, defense=1, carry=220, melee_bonus=None, luck=None,
   phys=3, enrg=2, rads=1, pois=0, loc=L((0, 0, 0), (3, 2, 1), (3, 2, 1), (3, 2, 1)),
   attacks=[unarmed(9, 2), long_laser(11)],
   abilities=[chain("Elder")],
   items=["Brotherhood of Steel Uniform (Armored Battlecoat)", "Long Laser Rifle", "Brotherhood of Steel Holotags"],
   description="Elders make up the Brotherhood of Steel's leadership council. To reach the lofty position of Elder, an individual must progress through the Brotherhood's ranks and must reach at least Paladin to be considered. While a council of Elders are responsible for the entire organization, one or more Elders may also lead their own chapters in various parts of the wasteland.")

ch(name="Knight", lvl=7, type=1, keywords=["Human"], xp=52, family="Brotherhood of Steel", family_text=BOS,
   special=[6, 6, 7, 5, 5, 6, 4],
   skills={"athletics": 1, "bigGuns": 1, "energyWeapons": 4, "pilot": 1, "repair": 1, "science": 3, "smallGuns": 1, "speech": 2, "unarmed": 2},
   tags=["Energy Weapons", "Science"],
   health=14, initiative=12, defense=1, carry=110, melee_bonus=None, luck=None,
   phys=2, enrg=2, rads=1, pois=0,
   attacks=[unarmed(8, 2), long_laser(10)],
   abilities=[chain("Knight"),
              ab("Well-Equipped", "Twice per combat, the Knight may 'let rip' with a volley from their Long Laser Rifle. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 7CD total).")],
   items=["Brotherhood of Steel Uniform", "Full Combat Armor", "Long Laser Rifle", "Brotherhood of Steel Holotags"],
   description="The rank of Knight among the Brotherhood of Steel is a much respected one. Knights are often responsible for maintaining weapons, armor, and technology within the brotherhood's possession. Reaching this rank is not easy and requires dedication and years of service. Many who reach this rank are ambitious and aspire to move upwards towards the prestigious rank of Paladin.")

ch(name="Paladin", lvl=8, type=2, keywords=["Human"], xp=120, family="Brotherhood of Steel", family_text=BOS,
   special=[7, 9, 8, 6, 6, 6, 4], special_note="STR 11 in power armor",
   skills={"athletics": 2, "energyWeapons": 4, "pilot": 1, "repair": 2, "science": 3, "smallGuns": 2, "speech": 3, "unarmed": 3},
   tags=["Energy Weapons", "Science", "Unarmed"],
   health=20, health_note="Power armor: 10 Head, 10 Legs, 21 Torso", initiative=17, defense=1, carry=360, melee_bonus=3, luck=2,
   phys=9, enrg=8, rads=9, pois=0, loc=L((7, 6, 7), (9, 8, 9), (6, 5, 7), (6, 5, 7)),
   attacks=[unarmed(14, 5), long_laser(11, 6, "Improved Long Laser Rifle")],
   abilities=[ab("Power Armor", "A Brotherhood Paladin wears Power Armor. They use the armor's STR of 11 instead of their own. They are immune to damage from falling and inflict 3CD physical damage to all creatures within Reach of their landing. They can breathe underwater and in toxic environments. See p.137."),
              chain("Paladin"),
              ab("Well-Equipped", "Once per combat, the Paladin may 'let rip' with a volley from their Improved Long Laser Rifle. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 8CD total)")],
   items=["Power Armor Frame", "Full Suit of T-60 Power Armor", "Improved Long Laser Rifle", "Brotherhood of Steel Holotags"],
   description="Paladins are the prize soldier within the Brotherhood's forces. Equipped with Power Armor and the best weapons the Brotherhood can offer, they represent the veterans of the Brotherhood and often those who are decorated fighters. Achieving the rank of Paladin requires an individual to show both extreme devotion to the Brotherhood and have an impressive record and is a rank many aspire to achieve.")

ch(name="Scribe", lvl=4, type=1, keywords=["Human"], xp=31, family="Brotherhood of Steel", family_text=BOS,
   special=[5, 6, 5, 5, 7, 5, 4],
   skills={"energyWeapons": 2, "lockpick": 2, "medicine": 1, "repair": 2, "science": 4, "sneak": 2, "speech": 2, "survival": 1},
   tags=["Science", "Speech"],
   health=9, initiative=11, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=2, rads=2, pois=0, loc=L((0, 0, 0), (1, 2, 2), (1, 2, 2), (1, 2, 2)),
   attacks=[unarmed(5, 5), atk("Laser Pistol", "AGI", "Energy Weapons", 7, 4, "Energy", ["Piercing 1"], ["Close Quarters"], "C", 2)],
   abilities=[chain("Scribe"),
              ab("Pre-War Expertise", "The Scribe gains a bonus d20 when making tests to examine, identify or use pre-War technology.")],
   items=["Brotherhood Scribe's Armor", "Laser Pistol", "Brotherhood of Steel Holotags", "Wealth 2"],
   description="Scribes are the recordkeepers and scholars of the Brotherhood of Steel. While they can fight and receive the same basic combat training as any other member, this is not their primary role. Scribes handle the cataloguing, repair, acquisition, and study of any technology that finds its way into the Brotherhood's hands. They sometimes accompany field units if their expertise is required in retrieving or locating an artifact of importance, but most Scribes stay within the base of operations of the chapter.")

ch(name="Lancer", lvl=5, type=1, keywords=["Human"], xp=38, family="Brotherhood of Steel", family_text=BOS,
   special=[5, 6, 6, 5, 6, 6, 4],
   skills={"athletics": 1, "bigGuns": 1, "energyWeapons": 3, "explosives": 1, "pilot": 4, "repair": 3, "science": 1, "smallGuns": 1},
   tags=["Energy Weapons", "Pilot"],
   health=11, initiative=12, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=2, enrg=2, rads=1, pois=0, loc=L((0, 0, 0), (2, 2, 1), (2, 2, 1), (2, 2, 1)),
   attacks=[unarmed(5, 5), long_laser(9)],
   abilities=[chain("Lancer"),
              ab("Vertibird Training", "The Lancer gains a bonus d20 when making tests to pilot a Vertibird")],
   items=["Brotherhood of Steel Uniform (Bomber Jacket)", "Laser Rifle", "Brotherhood of Steel Holotags", "Wealth 2"],
   description="The rank of Lancer denotes a member of the Brotherhood who takes on the role as a Vertibird pilot. They undergo specialist training to learn how to fly and maintain the aircraft used by the Brotherhood of Steel so that they can properly provide transport and air support. Not only do Lancers need to have a good understanding of their craft but also a good understanding of how to fly while under heavy fire. While they primarily focus on combat from the skies, they also carry laser weaponry in case they find themselves on the ground amid a firefight.")

RAIDERS = "There are many groups throughout the wasteland who band together for survival at any cost. The harsh life that comes with the post-nuclear apocalypse has a habit of bringing out the worst of humanity. Raider gangs often represent some of these less-than-favorable individuals. While they are not a centralized faction, with many groups waring among themselves, the 'raider' designation is often given to any group of people who reject the peaceful ways of most settlements and instead rely on raiding, theft, violence, and murder for their survival. They often set up settlements of their own and defend them viciously, employing both personal weapons, automated turrets and even attack dogs to keep people out. Chems use is also rampant among raider groups, which is also attributed to their increased rage, paranoia, and unpredictable behavior."
def let_rip(n, gun, total): return ab("Let Rip", f"Once per combat, the {n} may 'let rip' with a volley from their {gun}. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for {total}CD total).")
def machete(tn, dmg): return atk("Machete", "STR", "Melee Weapons", tn, dmg, "Physical", ["Piercing 1"])
def molotov(tn, dmg, note=None): return atk("Molotov Cocktail", "PER", "Explosives", tn, dmg, "Energy", ["Persistent"], ["Blast", "Thrown"], "M", note=note)
def raider_aggr(n, who): return ab("Aggressive", f"The {n} is quick to action when it senses prey. When the {who} enters a scene, immediately generate 1 Action Point. If the {who} is an ally, then this goes into the group pool. If they are an enemy, it goes into the GM's pool.")

ch(name="Raider", lvl=2, type=1, keywords=["Human", "Raider"], xp=17, family="Raiders", family_text=RAIDERS,
   special=[6, 5, 6, 4, 5, 6, 4],
   skills={"medicine": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 2, "sneak": 1, "survival": 1, "throwing": 1, "unarmed": 2},
   tags=["Melee Weapons", "Small Guns"],
   health=8, initiative=11, defense=1, carry=110, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=L((0, 0, 0), (1, 1, 0), (1, 1, 0), (0, 0, 0)),
   attacks=[unarmed(8, 2), atk("Tire Iron", "STR", "Melee Weapons", 8, 4, "Physical"),
            atk("Pipe Gun", "AGI", "Small Guns", 8, 3, "Physical", qualities=["Close Quarters", "Unreliable"], rng="C", rate=2)],
   abilities=[let_rip("Raider", "Pipe Gun", 5)],
   items=["Road Leathers", "Pipe Gun", "Tire Iron", "Wealth 1"],
   description="The average raider is not much of a threat on their own, but unfortunately for most travelers, they are very rarely alone. Raiders usually wear patchwork armor assembled from the belongings of their previous victims, and carry weapons salvaged from them, as well. Most are hostile to anyone outside of their own gang and will even fight raiders from other rival groups.")

ch(name="Raider Boss", lvl=10, type=3, keywords=["Human", "Raider"], xp=222, family="Raiders", family_text=RAIDERS,
   special=[8, 9, 8, 8, 7, 8, 6],
   skills={"athletics": 2, "bigGuns": 4, "explosives": 2, "meleeWeapons": 1, "repair": 2, "smallGuns": 2, "sneak": 1, "speech": 2, "survival": 3, "throwing": 1, "unarmed": 2},
   tags=["Big Guns", "Explosives", "Melee Weapons", "Small Guns"],
   health=30, initiative=17, defense=1, carry=130, melee_bonus=1, luck=6,
   phys=3, enrg=3, rads=0, pois=0, loc=L((0, 0, 0), (3, 3, 0), (3, 3, 0), (2, 2, 0)),
   attacks=[unarmed(10, 3),
            atk("Fragrenade", "AGI", "Throwing", 9, 6, "Physical", qualities=["Blast", "Thrown"], rng="M"),
            atk("Hunting Rifle", "AGI", "Small Guns", 10, 6, "Physical", ["Piercing"], ["Two-Handed"], "M")],
   abilities=[raider_aggr("raider boss", "boss"),
              ab("Action Packed", "The raider boss is driven and motivated and takes matters into their own hands. The raider boss begins each scene with a personal pool of 4 Action Points, which it may spend instead of drawing from other sources.")],
   items=["Heavy Raider Chest Piece", "Sturdy Raider Leg x2", "Heavy Raider Arm x2", "3 Frag Grenades", "Hunting Rifle", "Wealth 2"],
   description="Raider bosses tend to sit at the top of the hierarchy within a raider gang. They are usually equipped with better weapons and armor than their underlings and tend to be experienced combatants. They have often earned their position through repeated displays of strength, leadership, and bloodshed and keep it in much the same way.")

ch(name="Raider Psycho", lvl=7, type=1, keywords=["Human", "Raider"], xp=52, family="Raiders", family_text=RAIDERS,
   special=[7, 6, 7, 4, 5, 6, 4],
   skills={"athletics": 1, "energyWeapons": 1, "medicine": 2, "meleeWeapons": 3, "repair": 1, "science": 1, "smallGuns": 2, "sneak": 1, "survival": 2, "throwing": 1, "unarmed": 1},
   tags=["Melee Weapons", "Small Guns"],
   health=14, initiative=12, defense=1, carry=130, melee_bonus=1, luck=None,
   phys=1, enrg=2, rads=0, pois=0, loc=L((0, 0, 0), (1, 2, 0), (1, 2, 0), (1, 2, 0)),
   attacks=[unarmed(8, 3), machete(10, 4),
            atk("Double-Barrelled Shotgun", "AGI", "Small Guns", 8, 6, "Physical", ["Spread", "Vicious"], ["Inaccurate", "Two-Handed"], "C"),
            molotov(7, 4)],
   abilities=[ab("Chems or Kaboom", "A raider psycho carries either one Molotov Cocktail or one dose of Psycho. Which they are carrying is determined by which of the following actions they take first: after using one, they may not use the other in that combat."),
              ab("Molotov", "Once per combat, a raider psycho may throw a Molotov Cocktail, using the profile above."),
              ab("Psycho", "A raider psycho may use a dose of Psycho as a minor action. For the remainder of the combat, the raider psycho adds +2CD to all damage rolls they make and add +2 to Physical and Energy damage resistances.")],
   items=["Road Leathers", "Leather Chest Piece", "Double-Barreled Shotgun", "Machete", "Wealth 1"],
   description="Aptly named for their dependence on the Psycho, these raiders are among some of the most hostile and aggressive. They opt for melee weapons in fights, using Psycho to fuel their rage and make them less susceptible to pain in close combat. Telling a raider psycho apart from others is not always easy, but they tend to lack firearms and have tougher armor that covers more of the head, arms and torso to protect them in melee combat.")

ch(name="Raider Scavver", lvl=7, type=1, keywords=["Human", "Raider"], xp=60, family="Raiders", family_text=RAIDERS,
   special=[6, 7, 6, 5, 5, 6, 4],
   skills={"athletics": 2, "bigGuns": 1, "energyWeapons": 2, "meleeWeapons": 3, "repair": 1, "smallGuns": 3, "survival": 2, "throwing": 1, "unarmed": 3},
   tags=["Melee Weapons", "Small Guns"],
   health=13, initiative=13, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=3, enrg=3, rads=0, pois=0, loc=L((0, 0, 0), (3, 3, 0), (3, 3, 0), (2, 2, 0)),
   attacks=[unarmed(7, 2), atk("Machete", "STR", "Melee Weapons", 9, 4, "Physical", ["Piercing"]),
            atk("Combat Shotgun", "AGI", "Small Guns", 9, 5, "Physical", ["Spread"], ["Inaccurate", "Two-Handed"], "C")],
   abilities=[raider_aggr("raider scavver", "scavver")],
   items=["Heavy Raider Chest Piece", "Sturdy Raider Leg x2", "Heavy Raider Arm x2", "Combat Shotgun", "Machete", "Wealth 1"],
   description="These battle-hardened raiders are often identified by their studier armor and their aggressive nature. Raider gangs with long histories, or those full of experienced members among their ranks are often made up largely of raider scavvers. One of them alone can be a challenging inconvenience, but a group of these fighters can prove to easily take the possessions and life of many a wasteland traveler.")

ch(name="Raider Veteran", lvl=8, type=2, keywords=["Human", "Raider"], xp=120, family="Raiders", family_text=RAIDERS,
   special=[7, 8, 7, 6, 5, 7, 6],
   skills={"athletics": 2, "explosives": 1, "medicine": 1, "meleeWeapons": 4, "smallGuns": 4, "sneak": 1, "speech": 2, "survival": 2, "unarmed": 2},
   tags=["Melee Weapons", "Small Guns"],
   health=21, initiative=17, defense=1, carry=210, melee_bonus=1, luck=3,
   phys=2, enrg=2, rads=0, pois=0,
   attacks=[unarmed(9, 3), machete(11, 3),
            atk("Combat Rifle", "AGI", "Small Guns", 11, 3, "Physical", qualities=["Two-Handed"], rng="M", rate=2),
            molotov(9, 3, "See below.")],
   abilities=[ab("In Charge", "A raider veteran may spend a minor action to order a raider of lower level within Close range to immediately perform a minor action. Alternatively, they may spend a major action to order another raider to take a major action immediately."),
              let_rip("raider veteran", "Combat Rifle", 7)],
   items=["Spike Armor", "Combat Rifle", "Machete", "Wealth 2"],
   description="Survival in the wasteland often earns you at least a modicum of respect among your peers and that is the case for veteran raiders. The improved armor and higher-grade weaponry often point to their ability to survive and even thrive in the wasteland, making them difficult to come up against. Often both effective in combat and intelligent, they are not to be underestimated.")
