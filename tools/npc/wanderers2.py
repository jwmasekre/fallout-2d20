# Wanderer's Guide part 2 (sourcebook 4, 0033): cryptids, mutated humanoids
# and robots.
from core_creatures import IMM, atk, ab, imm_rad, imm_poi, little, big, keen, aggressive, feral, ghoul, play_dead
from core_robots_mutants import robot, imm_dis
from wanderers import butch, weak, massive

C = []
def cr(**k): C.append(k)
P = []
def ch(**k): P.append(k)
def sal(n, diff, yields): return f"Scavengers can salvage from a destroyed {n} with a successful INT + Science test with a difficulty of {diff}. This yields {yields}"
DUST = [ab("Remains", "Mothman disintegrates on death, leaving nothing but dust.")]
MOTH = "Mothman"
MOTH_FAMILY = "Mothman was reportedly not only sighted but summoned before the Great War. Presently, the Followers of the Winged One and the Cult of the Enlightened vie for authority on whether the red- or fuchsia-eyed visages are the true god. These two cults can be found scattered across Appalachia, but these mothmen are not the only ones you may encounter in the wild. Others include the orange-eyed mothman who stalks and flees if approached, and the ominous green luminescence of the scorched or glowing mothman. Whatever your beliefs, it's clear that while there may once have been only one mothman, this species has spread across Appalachia and now appears to be far more than a singular entity."
def silent_wings(n): return ab("On Silent Wings", f"The {n} can vanish into the sky if threatened, only to reappear with deadly silence behind its target. It may spend 1 AP to vanish and reappear in an adjacent zone and adds +1 to the difficulty of all attacks against it until the start of its next turn.")
def eyes(n): return ab("It's All in the Eyes", f"The {n} may re-roll 1d20 on MIND tests.")
def stalker(n): return ab("Stalker", f"The {n} gains one automatic success on all Sneak tests (or tests to hide or move silently), and its Initiative is increased by +2. While in shadow, darkness, or some form of concealment, its Defense is increased by +1. When the {n} is reduced to half of its maximum HP, it mutates and becomes invisible as if it had activated a Stealth Boy (Fallout: The Roleplaying Game Core Rulebook, p.171).")
def moth_attacks(attr, skill, tn):
    return [atk("Sonic Pulse", attr, skill, tn, 10, "Energy", ["Stun"], rng="M"),
            atk("Concussive Blast", attr, skill, tn, 8, "Energy", ["Stun"], ["Blast"], "C")]
def scorched(n): return ab("Scorched", f"The {n} is barely intelligent, driven by instinct and aggression against the uninfected. Scorched creatures cannot be persuaded or influenced by Speech tests. Scorched creatures move towards and attack the nearest enemy, and due to their hive mind, when one Scorched becomes aware of prey, all Scorched within Long range will be alerted and move to attack. If they cannot detect an enemy, they move towards the nearest source of bright light or loud noise. Failing that, they will move around randomly or simply stand perfectly still and slowly petrify.")
def petrified(n): return ab("Petrified", f"A {n} which is not moving is difficult to tell apart from a petrified corpse. It takes a PER + Survival test, difficulty 2, to spot a {n} which is currently not moving. Unlike ghouls, scorched do not use this ability to hunt and as soon as they become aware of anything moving nearby will move to investigate.")
def scorched_scav(n, extra=""): return ab("Scavenging", f"Scorched remains are mildly radioactive. Roll 1CD when scavenging from a Scorched creature's body; on an Effect, the scavenger suffers 1 Radiation damage. 2CD junk items can be found on a dead {n}'s body{extra}, which can be salvaged as normal.")
def robot_set(n): return [imm_rad(n), imm_poi(n), imm_dis(n), robot(n)]

cr(name="Grafton Monster", lvl=13, keywords=["Cryptid"], xp=95, family="Cryptids",
   body=9, mind=6, melee=4, guns=None, other=1, health=35, initiative=15, defense=1,
   phys=7, enrg=6, rads=IMM, pois=6,
   attacks=[atk("Fists", "Body", "Melee", 14, 8, "Physical", ["Breaking"]),
            atk("Sticky Tar", "Body", "Guns", 9, 4, "Physical", ["Persistent"], ["Blast", "Thrown"], "M"),
            atk("Heavy Object", "Body", "Guns", 9, 4, "Physical", ["Stun"], ["Thrown"], "M")],
   abilities=[big("Grafton Monster"), massive("Grafton Monster"),
              ab("Destructive", "The Grafton Monster is huge and muscle-bound, able to shatter wood and metal beneath its fists easily. When the Grafton Monster attacks an inanimate object or a defensive structure, the damage increases by +3CD."),
              aggressive("Grafton Monster"),
              ab("Blow Holes", "The Grafton Monster's head is buried beneath layers of muscle and flesh; a hit to the head location of the creature is considered to strike its blow holes instead."),
              ab("Weak Spot", "If an attacker chooses to target the Grafton Monster's blowholes, it ignores the creature's DR. This does not apply against hits which hit the head due to random chance.")],
   butcher=butch("Grafton Monster", 1, "2CD Common materials; if any Effects are rolled, it also yields 1 Uncommon material per Effect."),
   description="Huge and muscle-bound, these FEV-mutated creatures were once thought to be mythical. Originally thought to be peaceful creatures that roamed the state of West Virginia, these creatures became very real and violent due to West Tek interference. West Tek took the previously developed snallygaster strain and slightly modified it, rapidly increasing in size and producing a headless—but stable—creature. Its muscle mass shattered its containment unit, and it attempted to escape. Though it was eventually captured and sedated, its transport to a more secure facility was interrupted by the start of the Great War, allowing it to escape as the bombs fell.")

cr(name="Mega Sloth", lvl=12, keywords=["Mutated", "Mammal"], xp=88, family="Cryptids",
   body=10, mind=4, melee=5, guns=3, other=3, health=34, initiative=14, defense=1,
   phys=8, enrg=7, rads=9, pois=IMM,
   attacks=[atk("Claw", "Body", "Melee", 15, 6, "Physical", ["Piercing 1"]),
            atk("Dirt Throw", "Body", "Guns", 13, 3, "Physical", ["Spread"], ["Thrown"], "M")],
   abilities=[ab("Spore Cloud", "As a major action, the mega sloth can release a cloud of spores. This inflicts 4CD Poison damage to each other creature within Range C and creates a spore cloud. The cloud occupies a zone in Close range and lasts until the mega sloth's next turn. When inside the spore cloud, the difficulty of all PER tests is increased by +2."),
              imm_poi("mega sloth"), big("mega sloth")],
   butcher=butch("mega sloth", 1, "2CD mega sloth meat; If an Effect is rolled, it also yields 1 mega sloth mushroom."),
   description="These gentle giants are the descendants of sloths. Slow and calm, they spend their days eating leaves and hanging from trees sturdy enough to hold them. Their thick fur is an ecosystem all on its own, supporting an interesting variety of insects and plants. Chief amongst these are the mushrooms that sprout over its body, a fungus that has a symbiotic relationship with the sloths. It is rumored these creatures first arrived in the USA before the Great War as pets, though as war broke out they escaped before finally mutating into the creatures seen now. Despite their docile nature, they are powerful combatants able to fight head on with yao guai and come out victorious.")

cr(name="Mothman", lvl=16, type=2, keywords=["Cryptid"], xp=348, family=MOTH, family_text=MOTH_FAMILY,
   body=8, mind=12, melee=4, guns=5, other=4, health=60, initiative=24, defense=1,
   phys=7, enrg=7, rads=5, pois=IMM,
   attacks=moth_attacks("Mind", "Guns", 17),
   abilities=[silent_wings("mothman"), eyes("mothman"), stalker("mothman")],
   options=[ab("Scorched or Glowing Mothman", "On rare occasions, a mothman may be infected by the Scorched Plague to become a scorched mothman or be exposed to enough radiation to become a glowing mothman. Should this happen, follow the instructions for applying Creature Templates on p.142 of this book.")],
   inventory=DUST,
   description="The orange-eyed mothman can be seen hunting in the forests of Appalachia, without a place in the theology of either cult, and shares an eye color with mothman hatchlings. This mothman may represent the species in its natural, uninfluenced form.")

cr(name="Vengeful Mothman", lvl=16, rank="Major Character", keywords=["Cryptid"], xp=348, family=MOTH, family_text=MOTH_FAMILY,
   body=8, mind=12, melee=4, guns=5, other=4, health=60, initiative=24, defense=1,
   phys=7, enrg=7, rads=5, pois=IMM,
   attacks=moth_attacks("Mind", "Guns", 17),
   abilities=[silent_wings("vengeful mothman"), eyes("vengeful mothman"), stalker("vengeful mothman"), aggressive("vengeful mothman")],
   inventory=DUST,
   description="This red-eyed mothman is aggressive and openly hostile, sometimes appearing in three colorations: black, gray, or reddish bodies. Some sects of the Cult of the Mothman continue to worship these variants, though most are left to roam freely across Appalachia.")

cr(name="Sheepsquatch", lvl=18, type=3, keywords=["Cryptid"], xp=390, family="Cryptids",
   body=12, mind=9, melee=5, guns=4, other=3, health=144, initiative=21, defense=1,
   phys=7, enrg=7, rads=7, pois=IMM,
   attacks=[atk("Horns", "Body", "Melee", 17, 5, "Physical", qualities=["Debilitating"]),
            atk("Hoof", "Body", "Melee", 17, 10, "Physical", ["Breaking"]),
            atk("Slam", "Body", "Melee", 17, 6, "Physical", ["Stun"], ["Blast"]),
            atk("Quills", "Body", "Guns", 16, 6, "Poison", ["Persistent"], rng="M")],
   abilities=[aggressive("sheepsquatch"),
              ab("Patient Predator", "The sheepsquatch is an ambush predator, it can burrow underground to hide from its prey. It takes a PER + Survival test with a difficulty of 4 to spot the loose earth and feel the slight tremors that reveal its hiding space. It can use a minor action to burst from the ground, and its next attack is a sneak attack if it was undetected."),
              ab("Sneaky", "The sheepsquatch has a TN of 15 for its Sneak tests"),
              ab("Howl", "As a major action, the sheepsquatch may spend 2 AP to howl. This sound can be heard for miles around and nearby raiders may come to investigate. Roll 2CD, if 2 Effects are rolled, a patrol of raiders arrives at the scene in 3 rounds. They are hostile to both the sheepsquatch and the players and will attempt to kill the cryptid themselves to loot the body."),
              ab("Ram", "As a major action, the sheepsquatch may move to any creature within Medium range and attack with its Horns. This does not count as a Move action though it follows all other movement rules."),
              ab("Quill Spread", "When the sheepsquatch hits with its Quills, if 2 Effects were rolled, the quills explode on impact. All creatures within Close range of the target suffers 3CD Poison damage and on their next turn may not take the Sprint action and the Move action becomes major action for them."),
              ab("Slash", "Three times per combat, the sheepsquatch's Hoof attack gains the Arc damage effect."),
              big("sheepsquatch"), imm_poi("sheepsquatch")],
   butcher=butch("sheepsquatch", 1, "2CD portions of sheepsquatch meat; if an Effect is rolled, this also yields 1 Rare material."),
   description="Deep in the mountains of Appalachia, the sheepsquatch stalks along the wooded foothills and valleys of the region. Thought to be a mere myth by most, this creature is shrouded in mystery. Though its origins start long before the Great War, some believe the creature is still out there. Though there are many reported sightings of the creature, they rarely have any concrete evidence to back up their claims. Regardless of the horrifying stories, cryptid hunters are rarely ready to meet this creature face to face, a fate few have ever survived. However, one hunter did survive, though they swore never to speak of the experience. Hoping that others would not follow in their footsteps, they took their secret with them to the grave, though not before writing it down in their personal journal.")

cr(name="Snallygaster", lvl=11, keywords=["Cryptid"], xp=81, family="Cryptids",
   body=8, mind=6, melee=4, guns=4, other=3, health=19, initiative=14, defense=1,
   phys=7, enrg=7, rads=IMM, pois=IMM,
   attacks=[atk("Poison Spit", "Body", "Guns", 12, 5, "Poison", ["Persistent"], rng="M"),
            atk("Tongue Whip", "Body", "Melee", 12, 6, "Physical", ["Breaking"])],
   abilities=[aggressive("snallygaster"), imm_rad("snallygaster"), imm_poi("snallygaster"), weak("snallygaster", "head"), keen("snallygaster")],
   butcher=butch("snallygaster", 1, "2CD portions of snallygaster innards if an effect is rolled this also yields 1 acid concentrate (Settler's Guide Book: Chapter 4, p.89)"),
   description="The first stable creature mutated with the FEV, a strange cocktail of different attributes and animal genomes these creatures were described as disturbing by their original creators. Despite this, the snallygaster was hailed as a massive success, providing invaluable insight into the workings of the FEV and giving hope to the scientists who had yet only seen failure. Though plans were made to release this specimen into the wild after it reached maturity, the Great War expedited the plan when it escaped captivity from a now-abandoned facility.")

cr(name="Wendigo", lvl=9, type=2, keywords=["Cryptid"], xp=134, family="Cryptids",
   body=11, mind=4, melee=5, guns=4, other=None, health=40, initiative=15, defense=1,
   phys=5, enrg=6, rads=IMM, pois=IMM,
   attacks=[atk("Scream", "Body", "Guns", 15, 6, "Energy", ["Burst", "Stun"], rng="M"),
            atk("Claws", "Body", "Melee", 16, 5, "Physical", ["Arc"])],
   abilities=[aggressive("wendigo"),
              ab("Ghoul", "The wendigo is healed by radiation. It regains 1HP for every 3 points of Radiation damage inflicted upon it."),
              imm_rad("wendigo"), imm_poi("wendigo"),
              ab("Piercing Scream", "The wendigo's Scream can be heard for miles around, echoing over the Wastelands. PER tests that rely on hearing increase in difficulty by +3 (to a maximum of 5) for any creature struck by the wendigo's scream suffers until the end of the scene."),
              ab("Rallying Cry", "When the wendigo uses its Scream for the first time in a scene, all ghouls within Long range may take an additional minor action on their next turn."),
              ab("Cannibal", "If undisturbed, a wendigo will attempt to consume its prey as a major action. It inflicts an immediate injury on a dying humanoid character within Reach and the character must immediately make an END + Survival test to avoid. A wendigo will not do this ability if it has been attacked this turn or if there is an enemy within Close range.")],
   junk="2 Uncommon materials can be found on the wendigo's body which can be salvaged as normal",
   description="Long before the Great War, people told tales of the wendigo around fires and bedsides. A malevolent spirit of hunger and greed. A being that would turn those whose hearts were filled with greed into cannibalistic murderers. These were thought of as nothing but old wives' tales at the time, something to scare the children in line or to light-heartedly explain awful goings on. But now, after the Great War, the wendigo no longer sounds quite far-fetched. Violent and hungry, these creatures roam the wastelands amongst packs of lower ghouls through a strange bond. Little is known of their origin, though some have been traced back to pre-war humans connected by only one thing: murder and cannibalism. Whether there is weight to the old tales or merely coincidence, it's impossible to say, but regardless, they stand as a reminder to never get too greedy.")

GH = "Ghouls"
cr(name="Feral Ghoul Roamer", lvl=5, keywords=["Mutated", "Human"], xp=38, family=GH,
   body=6, mind=5, melee=3, guns=None, other=2, health=11, initiative=11, defense=1,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=[atk("Unarmed", "Body", "Melee", 9, 4, "Physical", ["Radioactive"])],
   abilities=[imm_rad("feral ghoul roamer"), imm_poi("feral ghoul roamer"), feral("feral ghoul roamer"),
              ab("Ghoul", "All ghouls are healed by radiation. It regains 1 HP for every 3 points of Radiation damage inflicted upon it."),
              play_dead("feral ghoul roamer")],
   junk="2CD junk items can be found on a dead feral ghoul roamer's body, which can be salvaged as normal",
   description="These ghouls wear the tattered remains of a US National Guard uniform. Though these scraps give them some more protection than your average ghoul, they are physically no stronger than their brethren. Often found roaming in packs through abandoned military outposts these groups of ghouls can pose quite the threat to an unprepared scavenger.")

cr(name="Feral Ghoul Stalker", lvl=8, keywords=["Mutated", "Human"], xp=60, family=GH,
   body=6, mind=6, melee=3, guns=None, other=2, health=14, initiative=12, defense=1,
   phys=2, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Unarmed", "Body", "Melee", 9, 5, "Physical", ["Radioactive"])],
   abilities=[imm_rad("feral ghoul stalker"), imm_poi("feral ghoul stalker"), feral("feral ghoul stalker"),
              ab("Ghoul", "All ghouls are healed by radiation. It regains 1 HP for every 3 points of Radiation damage inflicted upon it."),
              play_dead("feral ghoul stalker")],
   junk="2CD junk items can be found on a dead feral ghoul stalker's body, which can be salvaged as normal",
   description="Wearing the same tattered rags as all feral ghouls, the stalkers can be identified by their bloodied mouths, a testament to their mastery of ambush hunting. These cunning ghouls have retained a bestial intelligence making them more deadly than most other ferals, barring glowing ones. They are often surrounded by a small pack of feral ghouls which they lead but can also be encountered in the company of glowing ones.")

SC = "Scorched"
cr(name="Scorched Wanderer", lvl=4, keywords=["Mutated", "Human"], xp=31, family=SC,
   body=7, mind=3, melee=3, guns=2, other=2, health=11, initiative=10, defense=1,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=[atk("Unarmed", "Body", "Melee", 10, 3, "Physical", ["Radioactive"]),
            atk("Pump-Action Shotgun", "Body", "Guns", 9, 5, "Physical", ["Spread"], ["Inaccurate", "Two-Handed"], "C", 1)],
   abilities=[imm_rad("scorched wanderer"), imm_poi("scorched wanderer"), scorched("scorched wanderer"), petrified("scorched wanderer")],
   items=["Pump action Shotgun", "Shotgun Shells 3 + 6CD"],
   inventory=[scorched_scav("scorched wanderer")],
   description="Whoever they were before the Scorched Plague doesn't matter. Their skin burned, and their mind rotted. The scorched wanderer is now no more than a puppet, molded and moved by the scorched hive mine. Sometimes their minds cling to an echo of who they once were, semi-lucid and aware but helpless against the scored beast' will. They fight anything not infected by the plague—before the days of immunity—would spread it far and wide. Of all the scorched, humans may be the most dangerous, for however much their minds degrade, many can still talk, shoot, and open doors.")

cr(name="Scorched Berserker", lvl=7, keywords=["Mutated", "Human"], xp=52, family=SC,
   body=8, mind=4, melee=4, guns=None, other=2, health=15, initiative=12, defense=1,
   phys=3, enrg=2, rads=IMM, pois=IMM,
   attacks=[atk("Multi-Purpose Axe", "Body", "Melee", 12, 5, "Physical", qualities=["Two-Handed"])],
   abilities=[imm_rad("scorched berserker"), imm_poi("scorched berserker"), scorched("scorched berserker"), petrified("scorched berserker")],
   inventory=[scorched_scav("scorched berserker", ", and a Multi-Purpose Axe")],
   description="Whether in life or infection, these scorched have a propensity for axes, carrying one by their side at all times. A slow and cumbersome weapon designed more for splitting logs than skulls, its slow swings deal substantial damage on contact. Though their weapons may need some restoration and a wipe down, any scavenger looking to get into lumberjacking should count themselves lucky.")

TR = "Trogs"
cr(name="Trog Fledgling", lvl=2, keywords=["Mutated", "Human"], xp=17, family=TR,
   body=5, mind=4, melee=3, guns=None, other=2, health=8, initiative=9, defense=1,
   phys=0, enrg=0, rads=IMM, pois=IMM,
   attacks=[atk("Bite", "Body", "Melee", 8, 3, "Physical")],
   abilities=[imm_rad("trog fledgling"), imm_poi("trog fledgling"), feral("trog fledgling")],
   junk="1CD junk items can be found on a trog fledglings body, which can be salvaged as normal",
   description="These younger trogs are smaller and weaker than those fully grown. Though their mind has long since departed, their body remains stronger than a normal human's. Their constant exposure to the unique mix of radiation and industrial toxins in and around Pittsburgh will surely further their mutation in years to come. When alone, they are easily disposed of; however, when found in larger groups, they can overwhelm their prey with a wave of flesh and bile.")

cr(name="Trog Devourer", lvl=7, keywords=["Mutated", "Human"], xp=52, family=TR,
   body=9, mind=3, melee=4, guns=None, other=3, health=16, initiative=12, defense=1,
   phys=3, enrg=2, rads=IMM, pois=IMM,
   attacks=[atk("Bite", "Body", "Melee", 13, 6, "Physical", ["Vicious"])],
   abilities=[imm_rad("trog devourer"), imm_poi("trog devourer"), feral("trog devourer"),
              ab("Disorienting Howl", "Once per round, the trog devourer may spend 1 AP and use a major action to have the trog devourer perform a disorienting howl. This alerts all trogs within Long range. These trogs rush towards the area to begin their feast. Any non-trogs within Close range increase the difficulty of PER tests by 1 for the rest of the scene.")],
   junk="3CD junk items can be found on a dead trog devourers body, which can be salvaged as normal",
   description="Having survived and adapted to the harsh conditions of the pits, these trogs are stronger and more resilient than the rest of their kind. Capable of partial, though often incoherent speech, some hope these trogs kept a fraction of their humanity. When threatened, these troggs can let out a howl to disorient attackers, giving them a moment to strike or slip away.")

RB = "Robots"
cr(name="Cyberdog", lvl=5, keywords=["Robotic", "Mammal"], xp=38, family=RB,
   body=6, mind=5, melee=3, guns=3, other=3, health=11, initiative=11, defense=1,
   phys=1, enrg=1, rads=1, pois=IMM,
   attacks=[atk("Bite", "Body", "Melee", 9, 5, "Physical"),
            atk("Sonic Bark", "Body", "Guns", 9, 3, "Energy", ["Burst"], rng="M")],
   abilities=[keen("cyberdog"), imm_poi("cyberdog"), imm_dis("cyberdog"),
              ab("Auto-Repair System", "The cyberdog is fitted with an auto repair system. Once per combat as a major action, the cyberdog can regain 2CD health points.")],
   salvage=sal("cyberdog", 1, "4CD fusion cells, +1CD for each AP spent, and each Effect rolled yields 1 Uncommon material."),
   description="Cyperdogs, or cyber hounds, are mechanically and technologically modified dogs. Though rare, each cyberdog is a unique work of engineering, as its design must accommodate different breeds and biologies. These modifications transform the dog physically, making it faster, stronger, and smarter while retaining its personality—remaining a loyal companion and friend. Due to the extreme challenges of creating a cyberdog, only technologically advanced organizations like the Enclave or Big MT had the resources to achieve this feat. Fortunately, once created, a cyberdog lives almost indefinitely with the proper maintenance and upkeep. For as long as the majority of its body remains intact, it can be restored.")

cr(name="Liberator", lvl=1, keywords=["Robot"], xp=10, family=RB,
   body=5, mind=4, melee=2, guns=2, other=1, health=6, initiative=9, defense=2,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=[atk("Laser", "Body", "Guns", 7, 4, "Energy", rng="C"),
            atk("Blades", "Body", "Melee", 7, 4, "Physical")],
   abilities=robot_set("liberator") + [
       ab("Recorded Message", "The liberator is loaded with a number of propaganda messages which are played out of internal speakers to those around it. These messages can be heard from Long range."),
       little("liberator")],
   salvage=sal("Liberator", 1, "2CD Common materials, and each Effect rolled yields one Uncommon material."),
   description="Initially developed by the People's Liberation Army, these small robots were deployed behind enemy lines as infiltration devices in swarms. Despite their initial premise, these robots became a joke amongst American soldiers due to their poor design and sloppy execution. That was until the Fujiniya Intelligence Base became involved and improved the design from within the U.S. itself. These new bots (designated Mark 0–V) sported a variety of improvements, from propaganda-disseminating speakers to upgraded weapons systems. These bots were now a force to be reckoned with and no longer accidentally self-destructed due to incorrectly determining its capture. The PLA quickly accepted this new design, but before the units could be rolled out, the Great War broke out, stifling any plans for deployment. If it weren't for the Enclave seizing the covert Fujiniya Intelligence Base, it is likely wastelanders would never have seen these bots.")

# --- characters ---------------------------------------------------------
ch(name="Wise Mothman", lvl=16, type=3, keywords=["Cryptid"], xp=348, family=MOTH, family_text=MOTH_FAMILY,
   special=[6, 10, 6, 9, 10, 8, 8],
   skills={"athletics": 4, "energyWeapons": 5, "medicine": 5, "science": 5, "sneak": 5, "survival": 5, "unarmed": 5},
   tags=["Medicine", "Science", "Sneak", "Survival"],
   health=38, initiative=22, defense=1, carry=210, melee_bonus=0, luck=8,
   phys=7, enrg=7, rads=5, pois=IMM,
   attacks=moth_attacks("PER", "Energy Weapons", 15),
   abilities=[silent_wings("wise mothman"), eyes("wise mothman"),
              ab("Blessing of Wisdom", "The wise mothman may bestow a shred of wisdom on its allies. As a major action, an ally may commune with the wise mothman, if they are within Close range, and may re-roll 1d20 on any test until the start of their next turn."),
              stalker("wise mothman")],
   loot_note="Mothman disintegrates on death, leaving nothing but dust",
   description="This purple eyed visage appeared to its cult on October 22, 2077 sharing with Brother Charles a warning of floods to come tomorrow. The Cult took refuge from these floods in high places and mines but the floods that came were not the type that were expected. These floods consisted of radioactive fallout and only those in the mines survived unscathed. It is this visage which is worshiped by the Enlightened and some has speculated may be associated with the visitor.")

ch(name="Colonel Gutsy", lvl=13, type=2, keywords=["Robot"], xp=190, family=RB,
   special=[8, 10, 7, 5, 7, 8, 4],
   skills={"bigGuns": 4, "energyWeapons": 5, "explosives": 4, "meleeWeapons": 4, "repair": 2, "smallGuns": 4, "speech": 2, "unarmed": 2},
   tags=["Big Guns", "Energy Weapons", "Melee Weapons"],
   health=24, initiative=20, defense=1, carry=230, melee_bonus=2, luck=2,
   phys=2, enrg=2, rads=IMM, pois=IMM,
   attacks=[atk("Buzzsaw", "STR", "Melee Weapons", 12, 7, "Physical", ["Piercing 1"]),
            atk("Agitated Targeting Laser Gun", "PER", "Energy Weapons", 15, 6, "Energy", ["Vicious", "Piercing 1"], ["Close Quarters"], "C", 3),
            atk("Compressed Flamer", "END", "Big Guns", 11, 4, "Energy", ["Persistent"], rng="C", rate=1)],
   abilities=[imm_rad("Colonel Gutsy"), imm_poi("Colonel Gutsy"), imm_dis("Colonel Gutsy"), robot("Colonel Gutsy"),
              ab("Mister Handy", "The Colonel Gutsy has 360° vision, and improved sensory systems that can detect smells, chemicals, and radiation, reducing the difficulty of PER tests that rely on sight and smell by 1. It moves through jet propulsion, hovering above the ground, unaffected by difficult terrain or obstacles."),
              ab("Mister Gutsy", "These robots are built for warfare. Attacks from a Colonel Gutsy gain 1CD damage and have Mister Gutsy Plating as standard armor. Additionally, if a character attempts a speech test to question, reason with or give the Colonel Gutsy orders the difficulty of the test increases by 2 if the character is not in military uniform."),
              ab("Let Rip", "Once per combat, Colonel Gutsy may 'let rip' with a volley from its Laser Gun or its Flamer. This adds the weapon's Fire Rate of 3 for the Laser Gun or Fire Rate of 1 for the Flamer to the weapon's damage for a single attack (for 9CD total for the Laser Gun or 5CD total for the Flamer).")],
   salvage=sal("Colonel Gutsy", 1, "4CD Fusion cells, +1CD for each AP spent, and each Effect rolled yields 1 Uncommon material."),
   description="General Atomics International produced a stronger version of the Mister Gutsy model of robots designed for military use. Its Colonel ranking distinguishes it from the rest of the Mister Gutsy line, such as its military software and independent functionality. Like the rest of its line, this robot was rushed out of the door at General Atomics to fulfill their deadline to the army, leading Colonel Gutsy to fight with extreme prejudice against any unauthorized military personnel. This is not true for all Colonel Gutsy units; however, as their flagship military model, some were developed further and continue to serve their initial objectives during the Great War: roaming the wastes and looking for enemy combatants to gun down.")
