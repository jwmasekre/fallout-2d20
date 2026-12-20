# Core rulebook robots and super mutants (0027). "CD" is the combat die.
from core_creatures import IMM, atk, ab, imm_rad, imm_poi, little, big, keen, aggressive

def robot(n): return ab("Robot", f"The {n} is a robot. They are immune to the effects of starvation, thirst, and suffocation. They are also immune to Poison and Radiation damage. However, machines cannot use food and drink or other consumables, they do not heal naturally, and the Medicine skill cannot be used to heal them: damage to them must be repaired (p.34).")
def imm_dis(n): return ab("Immune to Disease", f"The {n} is immune to the effects of all diseases, and they will never suffer the symptoms of any disease.")
def self_destruct(n, limbs): return ab("Self-Destruct", f"If {limbs}, or it has been reduced to half or fewer of its maximum HP, it will move towards the nearest enemy and use its major action to self-destruct. This self-destruct is an attack centered upon itself and destroys the {n} after it attempts this attack.")
def salvage(n, yields): return f"Scavengers can salvage from a destroyed {n} with a successful INT + Science test with a difficulty of 1. This yields {yields}"
def barbarian(): return ab("Barbarian", "+2 to Physical and Energy damage resistances (included).")
def imm_fear(n): return ab("Immune to Fear", f"The {n} cannot be intimidated or threatened in any way and will either ignore or attack anyone who attempts to threaten or intimidate it.")
def robot_set(n): return [robot(n), imm_poi(n), imm_rad(n), imm_dis(n)]

C = []
def cr(**k): C.append(k)

cr(name="Assaultron", lvl=13, keywords=["Robot"], xp=95,
   body=9, mind=6, melee=5, guns=5, other=4, health=22, initiative=15, defense=1,
   phys=3, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Unarmed", "Body", "Melee", 14, 9, "Physical"),
            atk("Laser", "Body", "Guns", 14, 9, "Energy", ["Vicious"], rng="L"),
            atk("Self Destruct", "Body", "Guns", 14, 6, "Physical", qualities=["Blast"])],
   abilities=robot_set("Assaultron") + [keen("Assaultron"),
              self_destruct("Assaultron", "the Assaultron has both its arms or legs injured"),
              ab("Night Vision", "The Assaultron can see in complete darkness. It ignores all difficulty increases caused by dim light or darkness, and they may attempt skill tests that would normally be impossible in.")],
   salvage=salvage("Assaultron", "3CD fusion cells, +1CD per AP spent, and each Effect rolled yields 1 uncommon material."),
   description="Designed by RobCo Industries, the Assaultron is a formidable military robot, designed to fight on the front lines and leave enemy forces devastated. Powerful mechanical legs propel this robot forward, allowing it to move with incredible speed towards its targets. Its arms are designed to suit a number of attachments to suit the type of combat it was needed for, with most base models having two claw-like appendages where hands would be. Perhaps the most destructive of its weaponry is the laser at the center of its head, giving it an inhuman cyclopic appearance. Combined with the razor-sharp precision the Assaultron possesses, this laser is capable of vaporizing targets upon impact. Even when severely damaged, the Assaultron continues to push forward. The loss of an arm or leg, or even severe damage to the head or torso won't stop it pursuing its target, and they have been known to crawl towards their enemy and detonate a devastating self-destruct as a last ditch attempt to fulfil their purpose.")

cr(name="Eyebot", lvl=2, keywords=["Robot"], xp=17,
   body=5, mind=4, melee=0, guns=3, other=1, health=5, initiative=9, defense=2,
   phys=2, enrg=2, rads=IMM, pois=IMM,
   attacks=[atk("Laser", "Body", "Guns", 8, 4, "Energy", rng="M")],
   abilities=robot_set("eyebot") + [little("eyebot"),
              ab("Radio Transmission", "The eyebot can receive and send radio transmissions, as well as playing these aloud. The eyebot can be heard playing these transmissions aloud from long range.")],
   salvage=salvage("eyebot", "2CD common materials, and each Effect rolled yields 1 uncommon material."),
   description="The eyebot is one of the smaller robots designed by RobCo Industries. Their spherical, hovering forms are a common sight in the wasteland. Despite their compact size, they are outfitted with a number of useful technologies; long range antennas that allow them to receive radio broadcasts even in subway stations or other underground sites, facial and voice recognition for use in security applications and even a laser weapon. In pre-War America they were used to broadcast radio transmissions, announcements, and news bulletins. Now these eyebots are in use by the likes of the Brotherhood of Steel to promote propaganda and by the Minutemen for surveillance. Others can are roaming the wastes still following their original programming and broadcasting the local radio station, military chatter on repeat or mysterious messages and frequencies from unknown sources. While often friendly when encountered, they will defend themselves if attacked and the degradation to their systems leads some units to be hostile on site.")

cr(name="Protectron", lvl=3, keywords=["Robot"], xp=24,
   body=5, mind=5, melee=2, guns=2, other=2, health=8, initiative=10, defense=1,
   phys=4, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Claws", "Body", "Melee", 7, 3, "Physical"),
            atk("Arm Lasers", "Body", "Melee", 7, 3, "Energy", ["Burst", "Piercing 1"], rng="C", rate=4),
            atk("Self Destruct", "Body", "Melee", 7, 6, "Physical", qualities=["Blast"])],
   abilities=robot_set("Protectron") + [
              ab("Arm Lasers", "If one of a Protectron's arms suffers an injury, the Fire Rate of its Arm Lasers decreases to 2. If both its arms are injured, it can no longer attack with its Arm Lasers."),
              ab("Let Rip", "Once per combat, the Protectron may 'let rip' with a volley from their Arm Lasers. This adds the weapon's Fire Rate of 4 to the weapon's damage for a single attack (for 7CD total), and allows them to use the Burst damage effect without spending ammo. If one of the Protectron's Arm Lasers is injured, this special attack decreases to 5CD damage."),
              self_destruct("Protectron", "both of a Protectron's arms are injured")],
   options=[ab("Fire Brigadier: Fire Hazard Detection", "The Protectron is non-hostile unless a character is wielding a weapon which would be a fire hazard (such as a flame thrower), in this case the Protectron becomes hostile towards that individual."),
            ab("Law Enforcement: Holster Your Weapon", "The protectron is non-hostile upon encountering it, but it becomes hostile to any character who unholsters their weapon and fires a shot, even if it is not at the Protectron, while in its presence. This Protectron will be hostile towards hostile wasteland creatures."),
            ab("Construction Worker: Health and Safety", "The Protectron construction worker is only hostile to any character not wearing a form of helmet headgear while in its presence, or a character who attacks it."),
            ab("Medical Responder: Defibrillator", "The Protectron medical responder will attack any hostile creatures but is otherwise friendly providing that a character does not attack it. It also gains the ability to attack creatures with the defibrillator built into its arms. Defibrillator: BODY + Melee (TN 7), 4CD Stun Energy damage."),
            ab("Subway Steward: Subway Token", "The Protectron is not hostile and will approach any character it sees and requests a subway token. If one is supplied, the Protectron remains friendly. If a character cannot produce a subway token, the Protection immediately turns hostile.")],
   salvage=salvage("Protectron", "2CD units of common materials with +1CD per AP spent, and each Effect yields 1 uncommon materials."),
   description="Another one of RobCo Industries successful robots, the Protectron was designed as a multi-purpose work drone. They are capable of aiding in construction industries, offices and in public service roles. While the unit does feature laser weapons, its design is not for use in combat situations but merely to allow the robot to defend itself. Protectrons also feature the ability to self-destruct to take out their attackers. Various personalities could be programmed to the unit aside from the default, including fire brigadier, law enforcement, construction worker, medical responder, and subway steward. In the wasteland they are often encountered in both active and inactive states in many locations such as subway stations, public and office buildings, and various industrial sites.")

cr(name="Sentry Bot", lvl=15, keywords=["Robot"], xp=109,
   body=10, mind=6, melee=4, guns=5, other=4, health=40, initiative=16, defense=1,
   phys=6, enrg=5, rads=IMM, pois=IMM,
   attacks=[atk("Chain Gun", "Body", "Guns", 15, 5, "Physical", ["Burst", "Spread"], ["Gatling"], "M", 5),
            atk("Unarmed", "Body", "Melee", 14, 8, "Physical", ["Vicious"]),
            atk("Missile Launcher", "Body", "Melee", 14, 11, "Physical", qualities=["Blast"], rng="L")],
   abilities=robot_set("Sentry bot") + [keen("Sentry bot"), aggressive("Sentry bot"),
              self_destruct("Sentry bot", "both of a Sentry bot's arms are injured")],
   salvage=salvage("Sentry bot", "1 fusion core, 2CD units of common materials with +1CD per AP spent, and each Effect yields 1 uncommon material."),
   description="The U.S. military made use of robots throughout its structure, especially in active combat roles, none were hardier or more destructive than the sentry bot. While Assaultrons prioritized melee combat, and Mister Gutsys focused on balancing speed with firepower, the sentry bot was designed to bring in heavy armor and even heavier weapons. Moving on wheels rather than legs or jet thrusters, Sentry bots are formidable, possessing heavy armor that can easily withstand direct hits from missiles and mini nukes. Their inbuilt weaponry also includes an automatic chain gun and in some cases missiles. While their design is to take out their enemies from a distance, they are also capable of melee attacks with devastating results. Some models were even equipped with self-destruct programming, both for a last-ditch attempt to take out the enemy but also to prevent the unit falling into enemy hands. Sentry bots are often found in military or scientific installations, though some models appear to have been used for non-military means, such as general security. In rare cases it is possible to find that some sentry bots, like a select few of their Mister Handy cousins, seem to have grown past their original programming (such as Ironsides who acts as captain of the USS Constitution and its robotic crew), or those which have been reprogrammed and are kept as domestic guard bots. In most cases however, few who come across them in the wasteland survive the encounter.")

cr(name="Super Mutant Behemoth", lvl=18, keywords=["Mutated", "Human"], xp=130,
   body=12, mind=5, melee=5, guns=None, other=4, health=48, initiative=17, defense=1,
   phys=8, enrg=5, rads=IMM, pois=8,
   attacks=[atk("Fire Hydrant Bat", "Body", "Melee", 17, 11, "Physical", ["Vicious", "Breaking"]),
            atk("Boulder Throw", "Body", "Guns", 12, 8, "Physical", ["Vicious", "Stun"], ["Throwing"], "M"),
            atk("Missile Launcher", "Body", "Melee", 14, 11, "Physical", qualities=["Blast"], rng="L")],
   abilities=[imm_rad("behemoth"), imm_fear("behemoth"), big("behemoth"), aggressive("behemoth")],
   inventory=[ab("Scavenging", "Upon the behemoth's death the players can find several items and caps among its body. Roll 3d20 for the number of caps that can be found, and 4CD for the number of junk items found. The body may also contain up to two weapons, and 2d20 rounds of ammunition appropriate to the weapons found, at the GM's discretion.")],
   caps="3d20",
   description="These are the oldest and the strongest of super mutant kind. Heavily mutated, behemoths stand at nearly thirteen-feet tall. Their age and continued mutation have led them to lose the ability to speak like other super mutants, instead they often let out monstrous roars. Even other super mutants have been known to fear behemoths because of their strength and size, as well as their hostility. They carry shopping carts strapped to their back, which they use to carry around boulders or human prisoners, and often massive bats made of fire hydrants. These creatures are mostly solitary or sometimes living alongside other super mutant groups.")

# --- characters ---------------------------------------------------------
P = []
def ch(**k): P.append(k)

HANDY_FAMILY = "A familiar and well-known robot in both pre- and post-War America, the Mister Handy line of robots produced a series of multi-functional robots that were used from everything from domestic aid, factory automation, and military applications. Originally built by General Atomics International who later then entered a partnership with RobCo Industries, the Mister Handy line developed to also produce Miss Nanny and Mister Gutsy. All models of Mister Handy feature a nuclear power unit and a jet thruster which allows them to hover. They also all feature sophisticated programming, which allows them to mimic, understand, and learn human behavior. Several limiters within its system prevent them from deviating from their programming, but in units where these limiters are removed or damaged, it is not unusual to see Mister Handys developing their own independent personalities and a level of intelligence above their original design."
def handy_ab(n): return ab("Mister Handy", f"The {n} has 360° vision, and improved sensory systems that can detect smells, chemicals, and radiation, reducing the difficulty of PER tests that rely on sight and smell by 1. It moves through jet propulsion, hovering above the ground, unaffected by difficult terrain or obstacles.")
HANDY_ATTACKS = [atk("Pincer", "STR", "Melee Weapons", 9, 3, "Physical", rng="C"),
                 atk("Buzzsaw", "STR", "Melee Weapons", 9, 3, "Physical", ["Piercing"], rng="C"),
                 atk("Flamer", "AGI", "Energy Weapons", 9, 3, "Energy", ["Persistent"], rng="C", rate=1)]
HANDY_SALVAGE = salvage("Mister Handy", "2d20 flamer fuel, 2CD units of common materials with +1CD per AP spent, and each Effect rolled yields 1 uncommon material.")

ch(name="Mister Handy", lvl=6, type=2, keywords=["Robot"], xp=90, family="Mister Handy", family_text=HANDY_FAMILY,
   special=[6, 7, 5, 5, 7, 6, 4],
   skills={"energyWeapons": 3, "medicine": 1, "meleeWeapons": 3, "repair": 2, "smallGuns": 1, "speech": 3},
   tags=["Energy Weapons", "Melee Weapons", "Speech"],
   health=15, initiative=17, defense=1, carry=150, melee_bonus=0, luck=2,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=HANDY_ATTACKS,
   abilities=robot_set("Mister Handy") + [handy_ab("Mister Handy")],
   salvage=HANDY_SALVAGE,
   description="The original of the line, the Mister Handy was first designed as a repair, construction, and maintenance unit but later went on to become a staple in many aspects of pre-War American life. In the home the Mister Handy fulfilled the role of a domestic servant, able to undertake home maintenance, cooking and even pet and childcare. Commercial applications included using them for light security or even customer-facing aids in some pre-War businesses. Many of these robots roam the wasteland, their nuclear power units still functioning even hundreds of years after the Great War. Some still follow their original programming and serve in the homes and businesses where they operated, seemingly unaware of the changes to the landscape. Some have been salvaged and repurposed to suit the needs of the post-apocalyptic world as attendants for merchants, bartenders and even companions to travelers.")

# Sidebar: the medical Miss Nanny is a Mister Handy with Repair -1,
# Medicine +1, and Medicine tagged instead of Speech.
ch(name="Miss Nanny", lvl=6, type=2, keywords=["Robot"], xp=90, family="Mister Handy", family_text=HANDY_FAMILY,
   special=[6, 7, 5, 5, 7, 6, 4],
   skills={"energyWeapons": 3, "medicine": 2, "meleeWeapons": 3, "repair": 1, "smallGuns": 1, "speech": 3},
   tags=["Energy Weapons", "Melee Weapons", "Medicine"],
   health=15, initiative=17, defense=1, carry=150, melee_bonus=0, luck=2,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=HANDY_ATTACKS,
   abilities=robot_set("Miss Nanny") + [handy_ab("Miss Nanny")],
   salvage=salvage("Miss Nanny", "2d20 flamer fuel, 2CD units of common materials with +1CD per AP spent, and each Effect rolled yields 1 uncommon material."),
   description="After the popularity of the Mister Handy in the home, the Miss Nanny model was launched. This model was designed specifically to care for newborns and children and had several modifications to its programming to reflect this. The Miss Nanny model featured a friendly female voice and was equipped with subroutines for the discipline of unruly children, increased hazard detection, and sound analysis to understand the needs of children too young to talk. This model of the Mister Handy line of robots could also be modified for use in the medical field. Mister Handy and Miss Nanny are interchangeable robots with the same stat block. This entry is the medical version: Repair reduced by 1 and Medicine increased by 1, with Medicine tagged instead of Speech.")

ch(name="Mister Gutsy", lvl=7, type=2, keywords=["Robot"], xp=104, family="Mister Handy", family_text=HANDY_FAMILY,
   special=[6, 7, 5, 4, 7, 7, 4],
   skills={"energyWeapons": 4, "meleeWeapons": 3, "repair": 1, "smallGuns": 4, "speech": 1},
   tags=["Energy Weapons", "Melee Weapons", "Small Guns"],
   health=15, initiative=18, defense=1, carry=150, melee_bonus=0, luck=2,
   phys=2, enrg=2, rads=IMM, pois=IMM,
   attacks=[atk("Pincer", "STR", "Melee Weapons", 10, 4, "Physical", rng="C"),
            atk("10mm Auto Pistol", "AGI", "Small Guns", 10, 5, "Physical", ["Burst"], ["Close Quarters", "Reliable"], "C", 4),
            atk("Flamer", "AGI", "Energy Weapons", 10, 3, "Energy", ["Persistent"], rng="C", rate=1)],
   abilities=robot_set("Mister Gutsy") + [handy_ab("Mister Gutsy"),
              ab("Mister Gutsy", "These robots are built for warfare/ Attacks from a Mister Gutsy gain 1CD damage and have Mister Gutsy Plating as standard armor. Additionally, if a character attempts a speech test to question, reason with or give the Mister Gutsy orders the difficulty of the test increases by 2 if the character is not in military uniform.")],
   salvage=salvage("Mister Gutsy", "2d20 flamer fuel, 2d20 10mm ammunition, 2CD units of common materials with +1CD per AP spent, and each Effect yields 1 uncommon materials."),
   description="The potential of the Mister Handy robots was not missed by the U.S. Military, who commissioned General Atomics International to create combat variants of the Mister Handy line. That commission would eventually lead to the creation of the Mister Gutsy robot. Featuring armor plating built into its body, a plethora of deadly weapon attachments, updates to its sensory analysis, and improvements to speed lead it to become a capable personal protection robot. Their specialist military programming allows them to receive and understand orders in real time, increased aggression in combat and even the ability to give them ranks alongside human soldiers. It is this programming which also gives them their unique Marine drill sergeant personality. With many Mister Gutsys now lacking orders, incapable of understanding the war is over, with their commanders long dead, they can often be found still protecting the military bases on which they serve or wandering nearby. They are often hostile to any they come across, though a rare few have managed to trick a Mister Gutsy into believing the individual is a member of the U.S. army in order to avoid conflict with one of these dangerous machines.")

def pipe_rifle(tn): return atk("Pipe Bolt-Action Rifle", "AGI", "Small Guns", tn, 5, "Physical", ["Piercing"], ["Two-Handed"], "M", 0)

ch(name="Super Mutant", lvl=5, type=1, keywords=["Mutated", "Human"], xp=38,
   special=[9, 5, 7, 4, 4, 5, 4],
   skills={"bigGuns": 1, "meleeWeapons": 4, "smallGuns": 3, "survival": 3, "unarmed": 2},
   tags=["Melee Weapons", "Survival"],
   health=12, initiative=10, defense=1, carry=240, melee_bonus=2, luck=None,
   phys=2, enrg=2, rads=0, pois=0,
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 11, 4, "Physical"),
            atk("Board", "STR", "Melee Weapons", 13, 6, "Physical", qualities=["Two-Handed"]),
            pipe_rifle(8)],
   abilities=[barbarian(), imm_rad("super mutant"), imm_poi("super mutant")],
   items=["Pipe Bolt-Action Rifle", "Board", "Assorted human bones", "Wealth 1"],
   description="Standing at around seven-feet tall, the green skin and bulky muscular form of a super mutant is impossible to miss. Though often mocked for their intelligence, they are capable fighters and possess an understanding of weapons and armor. They are usually found in groups of at least two or more, and usually act beneath a superior super mutant who leads the group. Sometimes they can be found accompanied by mutant hounds.")

ch(name="Super Mutant Brute", lvl=7, type=1, keywords=["Mutated", "Human"], xp=52,
   special=[9, 5, 7, 4, 5, 5, 4],
   skills={"athletics": 1, "bigGuns": 2, "meleeWeapons": 4, "smallGuns": 4, "survival": 2, "throwing": 1, "unarmed": 2},
   tags=["Melee Weapons"],
   health=14, initiative=10, defense=1, carry=240, melee_bonus=2, luck=None,
   phys=2, enrg=2, rads=IMM, pois=IMM,
   loc={"head": (4, 2), "torso": (2, 2), "la": (2, 2), "ra": (2, 2), "ll": (3, 3), "rl": (3, 3)},
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 11, 4, "Physical"),
            atk("Board", "STR", "Melee Weapons", 13, 6, "Physical", qualities=["Two-Handed"]),
            pipe_rifle(9)],
   abilities=[barbarian(), imm_rad("super mutant brute"), imm_poi("super mutant brute")],
   items=["Pipe Bolt-Action Rifle", "Board", "Assorted Human Bones", "Wealth 1", "Super Mutant Helmet", "Super Mutant Leg Guards x2"],
   description="Super mutant brutes are tougher than the ordinary Institute super mutant. They retain more of their intelligence, have an increased eloquence to their speech, and often employ better tactics in combat, such as actively looking seeking cover and looking for weak points in their enemies. They tend to carry better weapons to reflect this increased awareness and often wear heavier armor. Increased constitution and resistance to damage also exists in super mutant brutes, making them harder to put down in a fight.")

ch(name="Super Mutant Master", lvl=10, type=2, keywords=["Mutated", "Human"], xp=148,
   special=[10, 8, 8, 5, 6, 5, 5],
   skills={"bigGuns": 3, "meleeWeapons": 4, "smallGuns": 3, "survival": 3, "unarmed": 2},
   tags=["Melee Weapons", "Survival"],
   health=23, initiative=15, defense=1, carry=250, melee_bonus=2, luck=None,
   phys=4, enrg=4, rads=IMM, pois=IMM,
   loc={"head": (4, 2), "torso": (4, 4), "la": (3, 3), "ra": (3, 3), "ll": (4, 4), "rl": (4, 4)},
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 12, 4, "Physical"),
            atk("Minigun", "STR", "Big Guns", 13, 3, "Physical", ["Burst", "Spread"], ["Gatling", "Inaccurate", "Two-Handed"], "M", 5, note="OR"),
            atk("Missile Launcher", "END", "Big Guns", 11, 11, "Physical", qualities=["Blast", "Two-Handed"], rng="L")],
   abilities=[barbarian(), imm_rad("super mutant master"), imm_poi("super mutant master")],
   items=["Pipe Bolt-Action Rifle", "Board", "Assorted Human Bones", "Wealth 1", "Super Mutant Helmet", "Super Mutant Leg Armor x2", "Bracer x2", "Light Body Armor"],
   description="Super mutant masters are higher up in the hierarchy than super mutant brutes and often have the armor, weaponry and combat experience to deserve their titles. These super mutants are almost always hostile and are equipped with much heavier and more destructive weapons, such as missile launchers and mini guns. While this kind of super mutant is often absent from smaller groups, they are almost always present within large communities.")

ch(name="Super Mutant Suicider", lvl=6, type=1, keywords=["Mutated", "Human"], xp=45,
   special=[8, 5, 6, 4, 4, 7, 4],
   skills={"athletics": 4, "explosives": 4, "smallGuns": 2, "sneak": 1, "survival": 1, "unarmed": 2},
   tags=["Athletics", "Explosives"],
   health=12, initiative=12, defense=1, carry=130, melee_bonus=1, luck=None,
   phys=2, enrg=2, rads=IMM, pois=IMM,
   loc={"head": (2, 2), "torso": (3, 4), "la": (2, 2), "ra": (2, 2), "ll": (2, 2), "rl": (2, 2)},
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 10, 4, "Physical"),
            atk("Modified Mini Nuke", None, None, None, 21, "Physical", ["Breaking", "Radioactive", "Vicious"], ["Blast"], "C", note="See Special Ability"),
            atk("Pipe Bolt-Action Rifle", "AGI", "Small Guns", 8, 5, "Physical", ["Piercing 1"], ["Two-Handed"], "M", 0)],
   abilities=[barbarian(), imm_rad("super mutant suicider"), imm_poi("super mutant suicider"),
              ab("Modified Mini Nuke", "The super mutant suicider carries a modified mini nuke. Once in close range of its target it makes an AGI + Explosives test (TN 11) to detonate the mini nuke. Anyone within close range of the super mutant suicider, including itself, suffers its attack.")],
   items=["Wealth 1", "Chains"],
   loot_note="If the super mutant suicider is killed before arming and detonating the mini nuke, 1 mini nuke can be looted from the body, which functions as a normal mini nuke. If the super mutant suicider is killed by the mini nuke explosion, no mini nuke can be found and instead the body yields 1 Rare Material.",
   description="While most super mutants possess little fear of death, super mutant suiciders are entirely oblivious to the concept of self-preservation when in pursuit of their targets. These super mutants often accompany patrols or serve as guards. Extremely hostile, when they spot a target, they arm the explosive mini nuke they hold and rush towards their targets, aiming to reach them as the missile detonates, which inevitably leads to both the death of their prey and themselves. They usually serve under higher-ranking super mutants and serve both as weapons to cause massive destruction and deterrents to keep people away from super mutant settlements.")
