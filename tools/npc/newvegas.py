# New Vegas NPCs (sourcebook 6, 0039): animals and abominations, Legion,
# companions, NCR. Caesar, Legate Lanius and Craig Boone reprint the
# Wanderer's Guide / Settler's Guide blocks and aren't added again; the
# Centurion and NCR Trooper differ, so New Vegas has its own.
from core_creatures import IMM, atk, ab, little, keen
from core_factions import L

C = []
def cr(**k): C.append(k)
P = []
def ch(**k): P.append(k)
LG, CO, NCR = "Caesar's Legion", "Companions", "NCR"
ARM = lambda p, e: L((0, 0), (p, e), (p, e), (p, e))
def let_rip(who, gun, rate, total): return ab("Let Rip", f"Once per combat, {who} may 'let rip' with {gun}, adding the weapon's fire rate of {rate} to the damage for one attack (for a total of {total}CD damage).")

cr(name="Bighorner", lvl=3, keywords=["Mutated", "Mammal"], xp=24,
   body=7, mind=3, melee=1, guns=None, other=2, health=10, initiative=10, defense=1,
   phys=2, enrg=0, rads=IMM, pois=0,
   attacks=[atk("Ram", "Body", "Melee", 8, 4, "Physical")],
   abilities=[ab("Charging Ram", "As a major action, a bighorner may make a Charging Ram. This is a movement action, and the bighorner may not Move or Sprint in the same turn. When it uses this action, it moves into reach of an enemy within Medium range and makes a BODY + Melee test at difficulty 1. If it succeeds, the enemy suffers 4CD physical damage with Stun. In addition, the bighorner may spend 1 AP to knock the enemy prone."),
              ab("Immune (Radiation)", "The bighorner cannot suffer damage or effects from its listed immunities.")],
   butcher="A dead bighorner can be butchered with a successful END + Survival test at difficulty 0. This yields 2 portions of bighorner meat and 2 uncommon materials.",
   description="The Mojave's own gentle giants, bighorners are the mutant offspring of pre-war bighorn sheep native to the region. Raised on the numerous farms spotted across the landscape, bighorners produce plentiful meat and hides, which, alongside their easy disposition, renders them easy and profitable livestock. In the wild, bighorners are nearly always found in familial herds and are one of the few Wasteland beasts that are non-hostile to passersby; content to graze unless provoked. Wary travelers should not confuse passiveness for defenselessness, however, as a bighorner is more than capable of crushing Power Armor with the weight of a charge from the business end of their eponymous horns.")

cr(name="Night Stalker", lvl=15, keywords=["Mutated", "Mammal/Reptile"], xp=109,
   body=8, mind=8, melee=5, guns=None, other=3, health=12, initiative=10, defense=1,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=[atk("Venomous Bite", "Body", "Melee", 13, 6, "Poison", ["Persistent"])],
   abilities=[keen("night stalker"),
              ab("Invisible", "When a night stalker is first introduced to a scene, it may spend 2 AP to become invisible until it is attacked or attacks. During this time, enemies add +2 to the difficulty of all tests to spot a night stalker. Its defense is increased by 2 while it is invisible. Only specific breeds of night stalkers possess this mutation."),
              ab("Immune (Poison, Radiation)", "The night stalker cannot suffer damage or effects from its listed immunities."),
              ab("Pack Hunter", "If two or more night stalkers are within reach of the same enemy, those night stalkers may re-roll 1d20 on attack tests against that enemy.")],
   butcher="A dead night stalker can be butchered with a successful END + Survival test at difficulty 1. This yields 2 portions of nightstalker blood. The scavenger may also spend 1AP to find 1 portion of nightstalker eggs.",
   description="Not a 'natural' mutation of the Wasteland, night stalkers are, in fact, an abominable creation from far-off Big MT. A chimeric-hybrid of rattlesnake and coyote, the reason for their creation is a mystery. Living primarily in the caves across the Mojave, night stalkers are nocturnal pack hunters, preying on bighorners, lost travelers, and anything else they can overwhelm. Though on the surface they seem mammalian thanks to their four legs and fur, they have many reptilian traits; they lay eggs, have a venomous bite, as well as forked tongues and scales. Genus-divergence has been observed in the night stalker population near Jacobstown and several breeds closer to Big Mountain. These breeds seem to possess the ability to become invisible for a time, similar to the effects of a Stealth Boy—a genetic abnormality thankfully missing in the normal night stalker.")

cr(name="Spore Carrier", lvl=6, keywords=["Mutated", "Human"], xp=45,
   body=8, mind=3, melee=3, guns=None, other=3, health=14, initiative=11, defense=1,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=[atk("Spore Infested Claw", "Body", "Melee", 13, 2, "Poison", ["Persistent"]),
            atk("Spore Carrier Burst", "Body", "Guns", 8, 5, "Poison", ["Persistent"], ["Blast", "Suppressed"], "C", 0)],
   abilities=[ab("Camouflaged Hunter", "Spore carriers often hide in vegetation, entering a state of hibernation. Spore carriers may choose to hide in an area of heavy vegetation. When they do so, enemies must succeed on a PER + Survival skill test at difficulty 3 to detect them. Electronic or mechanical means of detection do not reveal spore carriers when hiding in this manner. During their turn, a spore carrier may spend a minor action to exit this hiding state."),
              ab("Immune (Radiation, Poison, Disease, Hunger, Thirst, Suffocation)", "The spore carrier cannot suffer damage or effects from its listed immunities."),
              ab("Spore Infection", "Enemies that suffer an injury from a spore carrier's attacks must make an END + Survival (Body + Other) skill test at difficulty 2. If they fail, that enemy contracts the Spore Infection disease.")],
   options=[ab("New Disease: Spore Infection", "Visitors to Vault 22 run the risk of inhaling the deadly spores of the beauveria mordicana fungus. Inhalation is essentially a death sentence; the spores are naturally resistant to antibiotics and antifungal medicines. Without a strong immune system, few survive. The infection advances by spreading through the victim's lungs until they can no longer breathe, signaling the complete spread of the spore infection to internal tissue. Once the host is dead, the fungus advances across the rest of its body, reanimating it as a new spore carrier. (Spore Infection is in the diseases list: duration 4.)")],
   description="Victims of the Vault 22 grown strain of the beauveria mordicana fungus, spore carriers are humans who died of the aforementioned fungus's infestation of their bodies. Their nervous system has been repurposed as a delivery mechanism for their spores to other potential hosts. Following exposure, victims suffer symptoms initially resembling pneumonia as spores seed and spread from their respiratory system. Slowly, the fungus roots itself across the majority of the new hosts system, overwhelming and enveloping vital organs. Once the host inevitably dies of the infection, the fungus hijacks the corpse to use as a spore carrier. Over time, the flesh of the body is pierced by moss, skin becomes mottled and green, eyes are consumed, and ultimately the host's form is barely recognizable as human. The spore carrier—once wholly converted—then begins to hunt down new possible hosts, viciously attacking them in an attempt to spread the spores further. Without prey, the spore carriers become dormant, nestling within the bosom of floral overgrowths in such a manner that it becomes hard to distinguish them from the surrounding plants. There they wait, ready to spring from the undergrowth the second new prey approaches.")

ch(name="Centurion", lvl=10, type=2, keywords=["Human"], xp=148, family=LG,
   special=[8, 6, 7, 6, 6, 8, 6],
   skills={"athletics": 4, "meleeWeapons": 5, "smallGuns": 4, "throwing": 5, "unarmed": 4},
   tags=["Melee Weapons", "Small Guns", "Throwing"],
   health=23, initiative=16, defense=1, carry=230, melee_bonus=1, luck=3,
   phys=5, enrg=4, rads=0, pois=0, loc=L((5, 4), (5, 4), (4, 2), (4, 3)),
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 12, 3, "Physical"),
            atk("Javelin", "AGI", "Throwing", 13, 4, "Physical", ["Piercing 1"], ["Suppressed", "Thrown"], "M"),
            atk("Thermic Lance", "STR", "Melee Weapons", 13, 7, "Energy", ["Piercing 1", "Stun"], ["Recoil (7)", "Parry", "Two-Handed"], note="OR"),
            atk("Anti-Material Rifle", "AGI", "Small Guns", 12, 8, "Physical", ["Vicious"], ["Reliable", "Two-Handed", "Recoil (8)"], "L", 0)],
   abilities=[ab("Fanatical Loyalty", "Each Centurion is fanatically loyal to Caesar and his ideals; they cannot be persuaded or reasoned with."),
              ab("Forgotten Tactics", "Caesar studied the ancient and forgotten arts of war, teaching them to those he deemed useful to his Legion. Once per combat, at the start of their turn, Centurion may make a Javelin attack without expending an action."),
              ab("For the Legion", "Military order is beaten into every member of the Legion. As a major action, a Centurion may order any lower-level member of the Legion within Medium range to immediately make a major action.")],
   items=["Legionary Centurion Armor (Head, Torso, Arms, Legs)", "Thermic Lance or Anti-Material Rifle (4+2CD .50 ammo)", "Javelin", "Wealth 2"],
   description="Raised to rank via conquest more than military accolade, Centurions number among Caesar's most loyal and effective servants. Each is in command of a centuria—80 men to spend in the service of their tyrant. Some are even elevated to the rank of Praetorian to serve as Caesar's personal bodyguards. Carrying some of the Legion's most advanced weaponry, Centurions march to war, bedecked in the trophies of previous victories, always with an eye to add yet more to their collection.")

ch(name="Arcade Gannon", lvl=5, type=3, keywords=["Human"], xp=114, family=CO,
   special=[6, 7, 6, 8, 10, 9, 6],
   skills={"energyWeapons": 4, "medicine": 4, "meleeWeapons": 3, "repair": 4, "science": 5, "survival": 3},
   tags=["Energy Weapons", "Medicine"],
   health=23, initiative=20, defense=2, carry=210, melee_bonus=None, luck=4,
   phys=2, enrg=2, rads=0, pois=0, loc=ARM(2, 2),
   attacks=[atk("Unarmed", "STR", "Unarmed", 6, 2, "Physical"),
            atk("Plasma Gun", "PER", "Energy Weapons", 10, 6, "Physical/Energy", qualities=["Close Quarters"], rng="C", rate=1),
            atk("Ripper", "STR", "Melee Weapons", 9, 4, "Physical", ["Vicious"])],
   abilities=[ab("Nothing New Under the Sun", "Arcade Gannon is a trained combat medic and can create a Stimpak from the most unlikely of sources. When using the First Aid action, Arcade Gannon heals as if he applied a Stimpak without having to use or possess one."),
              let_rip("Arcade", "his Plasma Gun", 1, 7)],
   items=["Ballistic Weave Lab Coat", "Plasma Gun", "Ripper", "Stimpak", "10 + 5CD Plasma cartridges", "Wealth 2"],
   description="Enthusiastic about helping people, but jaded by experience, Arcade Gannon is a member of the Followers of the Apocalypse. He can be found undertaking research into natural sources of medicines, as the Followers recognize that old-world medicines are a finite resource. Although born and raised on an Enclave military base, he became a Follower after he and his mother managed to flee Navarro before it was pillaged by the NCR. He was forever on the move to avoid NCR rangers and bounty hunters intent on the complete destruction of the Enclave. Gannon became a Follower, where his intelligence and love of learning were encouraged. Keeping to the fringes of society, he ended up settling in the Mojave Wasteland, where Gannon tries his best to help the people of Freeside while keeping tabs on the remnants of his father's old squad.")

cr(name="ED-E", lvl=10, type=3, keywords=["Robot"], xp=222, family=CO,
   body=10, mind=8, melee=0, guns=3, other=1, health=39, initiative=18, defense=2,
   phys=4, enrg=4, rads=IMM, pois=IMM,
   attacks=[atk("Laser", "Body", "Guns", 13, 4, "Energy", ["Piercing 1"], ["Close Quarters"], "M", 2)],
   abilities=[ab("Robot", "ED-E is a Robot and cannot use food, drink, or other consumables. It cannot heal naturally, and the Medicine skill has no effect on it. It must be repaired."),
              ab("Immune (Radiation, Poison, Disease, Hunger, Thirst, Suffocation)", "ED-E cannot suffer damage or effects from his listed immunities."),
              ab("Little", "ED-E is a small target; his HP decreases to Body + ½ level (rounded up), and his Defense increases by 1. Further, it is slain by any hit that inflicts an injury."),
              ab("Hover", "ED-E uses an advanced mobility system to allow him to hover above the ground. Though not true flight, this allows ED-E to move with relative freedom. ED-E ignores most ground-level obstacles and difficult terrain effects."),
              let_rip("ED-E", "his Laser", 2, 6),
              ab("Enhanced Sensors", "ED-E possesses an incredibly delicate set of sensory sub-systems that allow it to feed detailed information to its companions. ED-E possesses 360-degree vision and an improved system that can detect smells, chemicals, and radiation, reducing the difficulty of PER-based tests relying on sight and smell by 1. Furthermore, ED-E can detect creatures and objects otherwise rendered invisible and signal allies to their location as a minor action.")],
   description="A heavily personalised Eyebot, ED-E was found on the side of the road near Primm by a courier of the Mojave Express, punctured by a couple of .308 rounds. Hopeful that the mostly intact robot might fetch a couple caps, he carried it back to the Express Office and sold it to Johnson Nash, who harbored hopes to repair the little automaton, but lacked the skills himself. When the convicts attacked, Nash abandoned the robot in the office and fled—not risking his life for a piece of scrap. Unknown to him, ED-E is the last of a line of Enclave-developed Eyebots from the Capital Wasteland, sheltering potentially life-changing information in his memory banks. Should he ever be fixed up, the repairer will find a robot with a personality significantly larger than its duraframe would suggest.")

ch(name="Lily Bowen", lvl=10, type=3, keywords=["Super Mutant"], xp=222, family=CO,
   special=[12, 5, 10, 6, 4, 10, 7],
   skills={"meleeWeapons": 5, "smallGuns": 4, "sneak": 5, "speech": 2, "survival": 4, "unarmed": 2},
   tags=["Melee Weapons", "Small Guns", "Sneak", "Survival"],
   health=34, initiative=19, defense=2, carry=270, melee_bonus=3, luck=7,
   phys=2, enrg=2, rads=IMM, pois=IMM,
   attacks=[atk("Unarmed", "STR", "Unarmed", 14, 5, "Physical"),
            atk("Lily's Vertibird Sword", "STR", "Melee Weapons", 17, 9, "Physical", ["Piercing 1"], ["Recoil (7)", "Two-Handed"]),
            atk("Lily's Suppressed Assault Carbine", "AGI", "Small Guns", 14, 5, "Physical", ["Burst"], ["Suppressed", "Two-Handed"], "M", 2)],
   abilities=[ab("Immune (Poison, Radiation)", "Lily cannot suffer damage or effects from her listed immunities."),
              ab("Barbarian", "+2 to Physical and Energy damage resistance (included)."),
              ab("Let Rip", "Once per combat, Lily may 'let rip' with her Assault Carbine; adding the weapon's fire rate of 2 to the damage for one attack (for a total of 7CD damage) as well as use the weapon's Burst damage effect."),
              ab("Leo", "Lily's mind is fractured by schizophrenia, meaning she harbors an alternative psychotically violent personality. Unless Lily has taken a dose of antipsychotic medication within the last 8 hours, she increases the complication range on all CHA and INT-based skill tests by 2 and will become violent if a complication is rolled."),
              ab("Stealth Girl", "Lily is addicted to Stealth Boys and may, once per combat, spend 2 AP to activate one and become invisible for 6 rounds. During this time, enemies add +2 to the difficulty of all tests to spot Lily. Her defense is also increased by +2 for the duration. Finally, any Sneak Attacks Lily makes increase their damage by +2CD as well as gaining Vicious.")],
   items=["Lily's hat (casual hat)", "Lily's dress (casual clothes)", "Lily's Vertibird Sword", "Lily's Suppressed Assault Carbine", "Antipsychotics", "Holotape", "Wealth 1"],
   description="Lily's tale is one of loss, made worse by the fact that even the story itself is slowly vanishing from her. Raised in a vault, Lily was a post-war child who—until a point—lived a life of enviable peace. Growing to a ripe old age, with husband and grandchildren by her side, that peaceful life was torn away when the Unity attacked the vault, kidnapped the dwellers, and mutated the kindly old lady into a Nightkin. Mind warped, Lily fought under Tabitha (pg. 126) until the Master's death, where she regained some semblance of her faculties and walked free, hoping to return home. Despite leaving alone, Lily carried a companion with her: Leo, a psychotic alternative personality caused by the schizophrenia that affects so many of her kind. Having since settled in Jacobstown, Lily hopes that her mind and memories can be saved from the degradation of her sanity. Glimpses of her grandchildren grow darker each day, with only the tinny recollection of their voices emanating from a holotape anchoring them to her—a holotape she holds close in lieu of her family.")

ch(name="Raul Tejada", lvl=8, type=3, keywords=["Ghoul"], xp=201, family=CO,
   special=[6, 8, 6, 5, 10, 9, 6],
   skills={"athletics": 2, "barter": 2, "medicine": 1, "repair": 5, "science": 4, "smallGuns": 5, "speech": 3, "survival": 4},
   tags=["Repair", "Science", "Small Guns", "Survival"],
   health=26, initiative=21, defense=2, carry=210, melee_bonus=None, luck=6,
   phys=0, enrg=0, rads=IMM, pois=IMM,
   attacks=[atk("Unarmed", "STR", "Unarmed", 6, 2, "Physical"),
            atk("Raul's .44 Magnum Revolver", "AGI", "Small Guns", 14, 6, "Physical", ["Vicious"], ["Close Quarters"], "C", 1),
            atk("Lead Pipe", "STR", "Melee Weapons", 6, 3, "Physical")],
   abilities=[ab("Immune (Radiation)", "Raul cannot suffer damage or effects from his listed immunities."),
              ab("Ghoul", "Raul is a ghoul and is healed by radiation. For every 3 points of radiation damage prevented by his Immune ability, Raul regains 1 HP."),
              let_rip("Raul", "his .44 Magnum", 1, 7),
              ab("Regular Maintenance", "Once per scene, Raul may ignore the first complication rolled when making a Repair skill test, or when a complication would affect the operation of any weapons or clothing he carries."),
              ab("Ghost of Mexico City", "When an ally of Raul's is injured, Raul deals an additional +1CD damage and may re-roll 1d20 when making attacks against the enemy that caused the injury. These bonuses last until the end of the scene, though Raul may spend 1AP at the end of the scene to keep the bonuses until the noted enemy is killed.")],
   items=["Petro-chico jumpsuit (utility coveralls)", "Raul's .44 Magnum Revolver", "4+2CD .44 Magnum rounds", "Lead Pipe", "Sunset Sarsaparilla", "Deluxe Toolkit", "Wealth 1"],
   description="As old as the Wasteland, Raul Tejada is a ghoul hailing from Mexico City, with a past defined by loss, revenge, and the inevitable passage of time. By his own account, Raul is an open book, though 'the book's in Spanish and some of the pages have fallen out.' Raul saw the bombs drop, and he saw how it made men into murderers. In the early days of the Wasteland, he survived in the ruins of Mexico City with his sister, making use of his skills as a gunslinger and mechanic to keep them both alive. One day, however, his progressing radiation sickness prevented him from scavenging with his sister, and she was mercilessly abused and murdered by raiders. Raul murdered those men in a fit of rage, but since then, he has moved from place to place, trying to live in peace and bury violence in the past, though others repeatedly conspire to make him act the vaquero again. He had hoped, upon seeing the state of Black Mountain, that he might be able to settle down and fix the place up. Sadly, Raul's luck has yet to change, and this old ghoul finds himself an unwilling prisoner just looking for a way out.")

cr(name="Rex", lvl=8, type=3, keywords=["Robotic", "Mammal"], xp=180, family=CO,
   body=9, mind=7, melee=3, guns=3, other=3, health=57, initiative=16, defense=1,
   phys=2, enrg=1, rads=0, pois=IMM,
   attacks=[atk("Bite", "Body", "Melee", 9, 6, "Physical", qualities=["Reliable"])],
   abilities=[keen("Rex"),
              ab("Immune (Poison, Disease)", "Rex cannot suffer damage or effects from his listed immunities."),
              ab("Auto-Repair System", "Rex is fitted with an auto-repair system. Once per combat as a major action, Rex can regain 2CD health points."),
              ab("Hates Hats", "Rex has a starting reputation of Unfriendly to any character wearing a hat."),
              ab("Tackle", "After dealing damage with his Bite attack, Rex may spend 1 AP to knock the enemy prone."),
              ab("Search and Mark", "When Rex or an ally is Scavenging (Fallout: The Roleplaying Game Core Rulebook pg. 196), they may each re-roll once on any Loot table rolled on as part of that scene.")],
   description="The Mk III Law Enforcement Officer Support Model Cyberdog, or Rex, has not always been so well known. Older than some ghouls, Rex has been alive some 200-plus years, having made his way to Freeside all the way from Denver. Rex currently sits in the lap of luxury, loyally staying by the side of The King (pg. 66) in Freeside, but has not always had such luck. After spending the better part of two centuries wandering the Wasteland, Rex was captured by the houndmasters of Caesar's Legion; though was thankfully later lost in a skirmish. Spending most of his time defending his master and barking at hats, Rex is unfortunately beginning to suffer the effects of neural decay thanks to the advanced age of his brain. The King—fearful of losing his hounddog—is openly on the hunt for a solution, turning to the Followers of the Apocalypse for aid.")

ch(name="Rose of Sharon Cassidy", lvl=4, type=3, keywords=["Human"], xp=114, family=CO,
   special=[8, 9, 7, 9, 6, 10, 4],
   skills={"barter": 3, "meleeWeapons": 4, "smallGuns": 5, "sneak": 3, "survival": 3},
   tags=["Barter", "Melee Weapons", "Small Guns", "Survival"],
   health=19, initiative=23, defense=2, carry=230, melee_bonus=1, luck=4,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[atk("Unarmed", "STR", "Unarmed", 8, 3, "Physical"),
            atk("Cass' Caravan Shotgun", "AGI", "Small Guns", 15, 5, "Physical", ["Spread"], ["Two-Handed"], "C", 1),
            atk("Cass's Serrated Combat Knife", "STR", "Melee Weapons", 12, 5, "Physical", ["Piercing 1", "Persistent"])],
   abilities=[ab("Whiskey Rose", "Rose of Sharon Cassidy does not suffer negative effects when drinking alcohol of any kind. Additionally, once per scene, after drinking an alcoholic beverage, she increases her Physical and Energy damage reduction by +1 until the end of the scene."),
              ab("Heart Condition", "Rose of Sharon Cassidy has a dangerous heart condition. If she uses any chem except Rad-X, Radaway, Med-X, or a Stimpak, she suffers 5CD physical damage that bypasses damage resistance."),
              let_rip("Rose of Sharon Cassidy", "her Caravan Shotgun", 1, 6)],
   items=["Cass's outfit (casual clothing)", "Cass's Hat (casual hat)", "Cass's Caravan Shotgun", "6+4CD 20 gauge shotgun shells", "Cass's Serrated Combat Knife", "Pendant", "Whiskey bottle", "Wealth 2"],
   description="Daughter of John Cassidy, Rose of Sharon Cassidy, or 'Cass' to her friends, is a woman whose luck is as empty as the bottles she discards at the Mojave Outpost bar. Not a woman to hold her tongue, cards, or shotgun, Cass is a clear believer of living loud and proud, like her pop before her. Despite her father leaving both Cass and her mom at a young age, the young caravaneer holds no ill regard for her old man, believing he must have had his reasons. Since her mother's passing, Cass has turned her hand to the caravan trade and found little success, often finding herself on the wrong end of a deal or simply muscled out of work by the larger groups. While waiting for her paperwork at the NCR outpost, Cass' caravan was destroyed by unknown attackers. She has decided that the best person to talk to about this is sat at the bottom of a whiskey bottle, though she has yet to determine which.")

ch(name="Veronica Santangelo", lvl=5, type=3, keywords=["Human"], xp=114, family=CO,
   special=[9, 5, 9, 7, 10, 8, 6],
   skills={"athletics": 2, "barter": 2, "energyWeapons": 4, "lockpick": 2, "repair": 4, "science": 5, "unarmed": 5},
   tags=["Energy Weapons", "Repair", "Science", "Unarmed"],
   health=26, initiative=17, defense=1, carry=240, melee_bonus=2, luck=6,
   phys=2, enrg=2, rads=0, pois=0,
   attacks=[atk("Unarmed", "STR", "Unarmed", 14, 3, "Physical"),
            atk("Veronica's Power Fist", "STR", "Unarmed", 14, 6, "Physical", ["Stun"]),
            atk("Veronica's Laser Pistol", "PER", "Energy Weapons", 9, 4, "Energy", ["Piercing 1"], ["Close Quarters"], "C", 2)],
   abilities=[ab("Scribe Assistant", "Veronica Santangelo does not require a workbench to craft items."),
              ab("Scribe Counter", "If Veronica does not suffer damage from a melee attack due to her Damage Reduction, she may spend 2 AP to make an melee attack major action against the foe that attacked her. The attack action must use an unarmed weapon."),
              let_rip("Veronica", "her Laser Pistol", 2, 6)],
   items=["Veronica's Armored Robes", "Veronica's Power Fist", "Veronica's Laser Pistol", "Purified water", "Cram", "Wealth 2"],
   description="Veronica has spent her entire life in the service of the Brotherhood of Steel, born into their ranks and molded by their rites. Thanks to a natural affinity with mechanics, Veronica easily fell into the role of a Scribe; her talents attracted the attention of Father Elijah, who promptly took her under his wing as a protege. For years, she worked under his direct tutelage until the fall of HELIOS One, when he went missing, and the Brotherhood was forced into hiding. Since then, Veronica has religiously butted heads with the new command structure of the chapter, questioning orders and the strict adherence to dogma that defines her peers. Assigned the role of procurement specialist by her superiors, possibly just to keep her rather vocal viewpoint at bay, Veronica spends much of her time now wandering the Mojave trying to locate something that will help the Brotherhood escape the confines of Hidden Valley (pg. 21).")

NCR_INTRO = "Emboldened by their victory at the First Battle of Hoover Dam, the New California Republic's presence in New Vegas and the greater Mojave has only ballooned. Eager to hold its territory, the military arm of the NCR is tightening their grip around their assets, knowing that any weakness in its strongholds could lead to hard-fought ground being lost. Currently deploying as much manpower as possible to the Hoover Dam, the Republic risks abandoning less vital locations to the tactics of its current leadership."
ch(name="NCR Trooper", lvl=7, type=1, keywords=["Human"], xp=52, family=NCR, family_text=NCR_INTRO,
   special=[5, 7, 5, 5, 6, 7, 4],
   skills={"athletics": 2, "bigGuns": 2, "medicine": 1, "meleeWeapons": 2, "repair": 1, "smallGuns": 3, "sneak": 1, "speech": 1, "survival": 2, "throwing": 1, "unarmed": 1},
   tags=["Athletics", "Small Guns"],
   health=14, initiative=10, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=2, enrg=2, rads=0, pois=0, loc=L((2, 2), (2, 2), (0, 1), (0, 1)),
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 6, 2, "Physical"),
            atk("10mm Pistol", "AGI", "Small Guns", 10, 4, "Physical", qualities=["Close Quarters", "Reliable"], rng="C", rate=2),
            atk("Gun Bash", "STR", "Melee Weapons", 7, 3, "Physical", ["Stun"], ["Two-Handed"]),
            atk("Combat Knife", "STR", "Melee Weapons", 7, 3, "Physical", ["Piercing 1"]),
            atk("Combat Rifle", "AGI", "Small Guns", 10, 5, "Physical", qualities=["Two-Handed"], rng="M", rate=2)],
   abilities=[ab("Let Rip", "Once per combat, the NCR Trooper may 'let rip' with a volley from one of their weapons. This adds the weapon's Fire Rate to the weapon's damage for a single attack. 10mm Pistol: 6CD, Combat Rifle: 7CD.")],
   items=["Military Fatigues", "Combat Armor Helmet", "Combat Armor Chest Piece", "10mm Pistol", "Combat Rifle", "Combat Knife", "8+4CD 10mm rounds", "6+4CD .45 ammo", "Wealth 2"],
   description="The rank-and-file of the New California Republic's army, its troopers are one of the best armed and trained military forces in the Wasteland. Made up of career soldiers, conscripts, and volunteers, troopers are taught to stick together and make use of the tactics drilled into them by superiors to overcome any obstacle. Few troopers in active service have seen true large-scale combat, with most having engaged in ranged skirmishes or the occasional raid. Though lacking significant battle experience, their training and morale have led to a feeling of impending victory at Hoover Dam among the ranks.")

ch(name="NCR Veteran Ranger", lvl=10, type=2, keywords=["Human"], xp=148, family=NCR, family_text=NCR_INTRO,
   special=[6, 9, 9, 4, 5, 9, 5],
   skills={"athletics": 2, "meleeWeapons": 2, "repair": 2, "smallGuns": 5, "sneak": 4, "survival": 2, "unarmed": 4},
   tags=["Small Guns", "Sneak", "Unarmed"],
   health=24, initiative=20, defense=2, carry=200, melee_bonus=None, luck=3,
   phys=4, enrg=4, rads=0, pois=0,
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 10, 3, "Physical"),
            atk("Ranger Sequoia", "AGI", "Small Guns", 14, 6, "Physical", ["Piercing 2"], ["Accurate", "Close Quarters", "Reliable"], "M", 4),
            atk("Anti-Material Rifle", "AGI", "Melee Weapons", 14, 8, "Physical", ["Vicious"], ["Recoil (8)", "Reliable", "Two-Handed"], "L", 0),
            atk("Combat Knife", "STR", "Melee Weapons", 8, 3, "Physical", ["Piercing 1"])],
   abilities=[ab("Best of the Best", "NCR Rangers are feared foes, able to take out foes without ever being seen. They generate one automatic success for any Stealth test. In addition, when an NCR Ranger takes the Aim minor action, their next ranged attack can be made at one range further than the weapon's listed range without suffering a difficulty increase."),
              ab("Ranger Takedown", "After dealing damage with an Unarmed Strike, the Veteran Ranger may spend 1 AP to knock the enemy prone."),
              ab("Specialized Training", "NCR Veteran Rangers have been taught to use the finest weapons available to them. NCR Veteran Rangers ignore the Recoil quality on Anti-Materiel Rifles."),
              ab("Let Rip", "Once per combat, a NCR Veteran Ranger may 'let rip' with their Ranger Sequoia, adding its fire rate of 4 to the damage for one attack (for a total of 10CD damage).")],
   items=["NCR Ranger Combat Armor", "Ranger Sequoia", "Anti-Material Rifle", "Combat Knife", "6+2CD .44 Magnum ammo", "4+2CD .50 ammo", "NCR dogtags", "Wealth 2"],
   description="The best of the best, each NCR Veteran Ranger is more than a soldier; they're a symbol. The imposing silhouette of their iconic armor and the glint of an Anti-Materiel Rifle's scope are more than enough to send a shiver down the spine of even the most hardened raider. Each veteran boasts at least two decades of active military service prior to taking a Ranger Sequoia in hand, marking them one and all as expert combatants. They are so renowned that the arrival of one or more is enough to turn the tide of many engagements, occasionally without them needing to fire a single round.")

ch(name="Colonel James Hsu", lvl=12, type=3, keywords=["Human"], xp=264, family=NCR, family_text=NCR_INTRO,
   special=[7, 8, 8, 9, 9, 8, 6],
   skills={"athletics": 2, "barter": 3, "explosives": 4, "meleeWeapons": 4, "smallGuns": 4, "sneak": 3, "speech": 5, "survival": 3},
   tags=["Explosives", "Melee Weapons", "Small Guns", "Speech"],
   health=32, initiative=20, defense=1, carry=220, melee_bonus=1, luck=6,
   phys=2, enrg=2, rads=0, pois=0, loc=L((0, 0), (2, 2), (0, 1), (0, 1)),
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 7, 3, "Physical"),
            atk("Colonel Hsu's 9mm Pistol", "AGI", "Small Guns", 12, 4, "Physical", qualities=["Close Quarters", "Reliable", "Concealed"], rng="C", rate=2),
            atk("Combat Knife", "STR", "Melee Weapons", 8, 3, "Physical", ["Piercing 1"]),
            atk("Frag Grenade", "AGI", "Throwing", 13, 6, "Physical", qualities=["Blast", "Thrown"], rng="M")],
   abilities=[ab("Trusted Orders", "Trusted by his soldiers, orders from Colonel Hsu are not just followed, but respected. As a minor action, he may order any lower-level member of the NCR within Long range to immediately make a major action. Colonel Hsu assists that action with INT + Speech."),
              let_rip("Colonel Hsu", "his 9mm Pistol", 2, 6),
              ab("Diplomacy Over Force", "Unlike many within NCR Command, Colonel Hsu empathizes with the people of the Mojave and is eager to find non-violent recourse where possible. When attempting a Barter or Speech test to resolve a situation non-violently, Colonel Hsu may re-roll a single d20."),
              ab("Colonel", "Colonel Hsu is accompanied by three NCR Troopers (pg. 112). When Tsu Mutates, three additional Troopers enter the scene, rushing to their commander's aid.")],
   items=["Military fatigues", "Combat armor chest piece", "NCR beret (Formal hat)", "9mm Pistol", "8+4CD 9mm ammo", "x3 Frag Grenades", "Combat Knife", "NCR Dogtags", "Wealth 3"],
   description="Commander of Camp McCarren, Colonel Hsu has been placed in control of the military efforts within and around New Vegas, managing relations and the defense of the aforementioned city, and the surrounding slum of Freeside. Currently beset by dealing with the growing Fiend attacks, Hsu is fighting against the endless reallocation of his soldiers to the Hoover Dam. Duly unable to sum up the manpower to deal with either the raiders or the growing issue of the Powder Gangers at the NCRCF, the Colonel finds himself fighting a losing battle. Openly favored by his men, Hsu's actions and sympathetic nature act against him climbing the ranks, with his worldview struggling against the more aggressive stance of President Kimball's administration.")
