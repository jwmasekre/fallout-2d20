# Core rulebook creatures (mutated animals and humanoids; 0026, updated in 0027), transcribed from the
# user's screenshots. "CD" stands for the combat dice symbol. 255 = Immune.
IMM = 255

# damage types use the weapons table's codes; effect and quality names match
# dam_effects and qualities ("Piercing" alone in the book means Piercing 1,
# "Throwing" is the Thrown quality)
TYPES = {"Physical": "Ph", "Energy": "En", "Radiation": "Rad", "Poison": "Poi", "Physical/Energy": "Ph/En"}
def atk(name, attr, skill, tn, dmg, typ, effects=(), qualities=(), rng=None, rate=None, note=None):
    effects = ["Piercing 1" if e == "Piercing" else e for e in effects]
    qualities = ["Thrown" if q == "Throwing" else q for q in qualities]
    a = {"name": name, "attribute": attr, "skill": skill, "tn": tn,
         "damage": dmg, "type": TYPES[typ], "effects": list(effects)}
    if qualities: a["qualities"] = list(qualities)
    if rate is not None: a["rate"] = rate
    if rng: a["range"] = rng
    if note: a["note"] = note
    return a

def ab(name, text): return {"name": name, "text": text}

def imm_rad(n): return ab("Immune to Radiation", f"The {n} reduces all Radiation damage suffered to 0 and cannot suffer any damage or effects from radiation.")
def imm_poi(n): return ab("Immune to Poison", f"The {n} reduces all Poison damage suffered to 0 and cannot suffer any damage or effects from poison.")
def flying(n): return ab("Flying", f"{n}s can move freely through the air. They ignore most ground-level obstacles and difficult terrain effects, and they can move through \"empty\" zones above the battlefield if desired. It must spend at least one minor action each turn moving, and if it is knocked prone it falls to the ground, suffering 3CD Stun physical damage, +2CD for each zone above ground level it was before it fell.")
def little(n): return ab("Little", f"The {n} is smaller than most characters. The creature's normal HP decreases to Body + 1/2 level (rounded up), but its Defense increases by 1. Further, it is slain by any hit which inflicts an Injury.")
def big(n): return ab("Big", f"The {n} is bigger than most characters, towering over them. The creature receives an additional +1 health point per Level, but its Defense decreases by 1, to a minimum of 1. Further, it only suffers a Critical Hit if an attack inflicts 7+ damage (after damage resistance) in a single hit, rather than the normal 5+.")
def keen(n): return ab("Keen Senses", f"One or more of the {n}'s senses are especially keen; they can attempt to detect creatures or objects which characters normally cannot, and they reduce the difficulty of all other PER tests by 1 (to a minimum of 0).")
def aggressive(n): return ab("Aggressive", f"The {n} is quick to action when it senses prey. When the {n} enters a scene, immediately generate 1 Action Point. If the {n} is an ally, then this goes into the group pool. If it is an enemy, it goes into the GM's pool.")
def aquatic(n): return ab("Aquatic", f"The {n} can swim and submerge itself in water indefinitely without needing to come up for air. They suffer no difficulty increase for attacks or movements made while underwater.")
def weak_point(n): return ab("Small Weak Point", f"While the {n}'s body is covered in a toughened shell, its face is its weak point. This area is small and difficult to accurately hit. The face is treated as having a defense of 2.")
def feral(n): return ab("Feral", f"The {n} is unintelligent, driven purely by feral instinct. Feral NPCs cannot be persuaded or influenced by Speech tests. Feral NPCs will move towards and attack the nearest enemy. If they cannot detect an enemy, they move towards the nearest source of bright light or loud noise. Failing that, they move around randomly or simply lie down and do nothing.")
def butch(n, diff, yields): return f"Scavengers can butcher a dead {n} with a successful END + Survival test with a difficulty of {diff}. This yields {yields}"

C = []  # creatures
def cr(**k): C.append(k)

cr(name="Bloodbug", lvl=5, keywords=["Mutated", "Insect"], xp=38,
   body=6, mind=5, melee=1, guns=None, other=2, health=9, initiative=11, defense=2,
   phys=0, enrg=0, rads=IMM, pois=IMM,
   attacks=[atk("Proboscis", "Body", "Melee", 9, 5, "Physical")],
   abilities=[flying("Bloodbug"), little("bloodbug"), imm_rad("bloodbug")],
   butcher=butch("bloodbug", 0, "1 portion of bloodbug meat and 1 uncommon material."),
   description="A form of mutated mosquito, bloodbugs can be encountered in swarms wherever there is stagnant water and carrion. Fully grown, their dark reddish-brown bodies reach nearly two feet in length and their razor-sharp proboscis is capable of puncturing though some types of armor. Bloodbugs typically spit irradiated blood to blind their victims before puncturing the disorientated creature with their proboscis to feed on their blood. Brahmin and other domestic creatures often fall prey to these bugs, as well as unwary travelers who underestimate the deadly nature of a swarm.")

cr(name="Bloatfly", lvl=2, keywords=["Mutated", "Insect"], xp=17,
   body=5, mind=4, melee=1, guns=None, other=2, health=6, initiative=9, defense=2,
   phys=0, enrg=0, rads=IMM, pois=0,
   attacks=[atk("Larve Dart", "Body", "Melee", 6, 4, "Physical", ["Radioactive"])],
   abilities=[flying("Bloatflie"), little("bloatfly"), imm_rad("bloatfly")],
   butcher=butch("bloatfly", 0, "1 portion of bloatfly meat and 1 uncommon material."),
   description="Nuclear radiation transformed the common pre-War blowfly into the oversized, deadly menace known as the bloatfly. Easily spotted by their mottled green-brown carapace and plump, bloated appearance, bloatflies are not your common household pests. Often found in swarms of up to four, these creatures attack from a distance using their own dart-spined larvae launched from their abdomen. Bloatflies are aggressive and will pursue prey larger than themselves relentlessly. They can often be found living alongside bloodbugs and stingwings near bodies of water or rotting flesh.")

cr(name="Brahmin", lvl=3, keywords=["Mutated", "Mammal"], xp=24,
   body=6, mind=4, melee=1, guns=None, other=2, health=9, initiative=10, defense=1,
   phys=1, enrg=0, rads=IMM, pois=0,
   attacks=[atk("Headbutt", "Body", "Melee", 6, 4, "Physical")],
   abilities=[imm_rad("brahmin")],
   butcher=butch("brahmin", 0, "1 portion of brahmin meat and 2 uncommon material."),
   description="A staple of many settlements, brahmin are one of the most found creatures in the wasteland. These mutated cattle share much with pre-War era cows, though the nuclear fallout has caused them to develop two heads and abnormally large udders. They can produce milk and meat and can be harvested for their hide. Wild brahmin roam the wasteland in small herds, but these creatures are commonly encountered being bred for livestock or used as pack animals by merchants. Their strong and bulky form make them resilient enough for long travel and heavy loads, and their docile nature allows for them to be handled easily.")

cr(name="Deathclaw", lvl=11, keywords=["Mutated", "Reptile"], xp=81,
   body=9, mind=5, melee=5, guns=None, other=3, health=31, initiative=14, defense=1,
   phys=6, enrg=9, rads=IMM, pois=9,
   attacks=[atk("Claws", "Body", "Melee", 14, 6, "Physical", ["Piercing"]),
            atk("Slam", "Body", "Melee", 6, 4, "Physical", ["Stun"]),
            atk("Heavy Object", "Body", "Guns", 9, 4, "Physical", ["Stun"], ["Throwing"], "M")],
   abilities=[imm_rad("deathclaw"), big("deathclaw"), keen("deathclaw"),
              ab("Rend", "A deathclaw may choose to make a deadlier Claw attack by increasing the difficulty of the attack by +1. If it succeeds, the attack's damage increases by +2CD."),
              ab("Weak Spot", "If an attacker chooses to target the deathclaw's torso, it ignores the creature's DR. This does not apply against hits which hit the head due to random chance."),
              ab("Massive Strength", "A deathclaw is capable of lifting and throwing objects as large as a standard car.")],
   butcher=butch("deathclaw", 1, "2CD portions of deathclaw meat."),
   description="Well known throughout the wasteland, the deathclaw is a creature feared by many, and for good reason. Created through the genetic engineering and gene splicing of the Jackson's Chameleon, the pre-War U.S. government created these monstrosities to replace soldiers on the battlefield. Sporting vicious claws and horns, and a stature that towers over most humans, these creatures are killing machines with a speed faster than most creatures of their size. Female deathclaws are often larger than the males and are deeply protective of their eggs and young. Encountering a lone deathclaw is dangerous, but to stumble upon a nest is almost guaranteed to end in a swift, painful death.")

DOG_DESC = "Dogs are common across the wasteland and are one of few creatures who have not succumbed entirely to mutation as a species. Non-mutated dogs can be found in many settlements and as domestic pets or guard animals and appear to have the same intelligence and capability as their pre-War ancestors. Not all dogs are friendly, however. Packs of rabid, mutated, and irradiated dogs roam the wastes. While there are some rare accounts of friendly mutated dogs, it is far more common to encounter the creatures as they viciously try to tear you apart for their next meal. These mutated dogs often have patchy or no fur, with their skin taking on an almost ghoulified appearance."
cr(name="Dog", lvl=3, keywords=["Mammal"], xp=24,
   body=5, mind=5, melee=3, guns=None, other=2, health=8, initiative=10, defense=1,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[atk("Bite", "Body", "Melee", 8, 4, "Physical")],
   abilities=[keen("dog")],
   butcher=butch("dog", 0, "1 portion of mongrel dog meat."),
   description=DOG_DESC)

# Sidebar variant: Dog with Mutated Mammal, Feral, Aggressive, Immune to
# Radiation, Mind 4, Body 6. HP and TN recomputed from the new Body.
cr(name="Mongrel Dog", lvl=3, keywords=["Mutated", "Mammal"], xp=24,
   body=6, mind=4, melee=3, guns=None, other=2, health=9, initiative=10, defense=1,
   phys=0, enrg=0, rads=IMM, pois=0,
   attacks=[atk("Bite", "Body", "Melee", 9, 4, "Physical")],
   abilities=[keen("mongrel dog"), feral("mongrel dog"), aggressive("mongrel dog"), imm_rad("mongrel dog")],
   butcher=butch("mongrel dog", 0, "1 portion of mongrel dog meat."),
   description="The vicious and mutated variant of man's best friend: a Dog with the Mutated Mammal keyword, the Feral, Aggressive, and Immune to Radiation special abilities, Mind 4 and Body 6. " + DOG_DESC)

MIRELURKS = "Mirelurks are the collective name given to the family of mutated crustaceans that appear in many of the wasteland's waters. Mirelurks are hardy creatures, with armored shells and appendages and very few weak spots that are easy to target. With most of their body covered in shell, the face is the most exposed soft spot, but is a small area that few can reliably aim at in a chaotic combat. Mirelurks vary in size, from small hatchlings to the towering mirelurk queen and often bear a resemblance to crabs or lobsters depending on their type. They are hostile creatures that attack on sight and can usually be found where there is any large body of open water. They often bury themselves in mud, leaving only their shells visible and are thus easily overlooked by the unobservant. While difficult to kill, they can be harvested for their meat, and their eggs can be worth a few caps if sold to the right buyer."
cr(name="Mirelurk Hatchling", lvl=1, keywords=["Mutated", "Crustacean"], xp=10, family="Mirelurks", family_text=MIRELURKS,
   body=4, mind=4, melee=1, guns=None, other=1, health=5, initiative=8, defense=2,
   phys=0, enrg=0, rads=IMM, pois=0,
   attacks=[atk("Pincers", "Body", "Melee", 5, 3, "Physical")],
   abilities=[imm_rad("hatchling"), little("hatchling"), aquatic("hatchling")],
   butcher=butch("hatchling", 0, "1 portion of mirelurk meat."),
   description="Hatchlings are the collective term for mirelurk young. Mirelurks lay eggs, often in a well-protected nest. Occasionally when a nest is disturbed, eggs will hatch in response to the stimuli. Hatchlings are easy to dispatch by a competent individual providing the swarm isn't large. At this stage, their shells are soft, and they are around the size of a radroach.")

MIRE_DR = "Torso, Legs, Arms: 4 Phys. DR, 4 Poison DR. Face: 1 Phys. DR, 2 Poison DR."
cr(name="Mirelurk", lvl=7, keywords=["Mutated", "Crustacean"], xp=45, family="Mirelurks", family_text=MIRELURKS,
   body=7, mind=5, melee=4, guns=None, other=3, health=14, initiative=12, defense=1, defense_note="2 if aiming at the face",
   phys=4, enrg=2, rads=IMM, pois=4, dr_note=MIRE_DR,
   attacks=[atk("Pincers", "Body", "Melee", 11, 6, "Physical")],
   abilities=[imm_rad("mirelurk"), weak_point("mirelurk"), aquatic("mirelurk")],
   butcher=butch("mirelurk", 0, "2CD portions of mirelurk meat. For each Effect rolled, they also yield 1 softshell mirelurk meat."),
   description="The most common of the mirelurk family is just referred to as a mirelurk. These creatures resemble horseshoe crabs, with large pincers capable of breaking bones. They can be found in groups in most places where there are large bodies of water. Sometimes barnacles, netting or other debris can find it's attached to its shell making them easier to spot.")

cr(name="Mirelurk Hunter", lvl=12, keywords=["Mutated", "Crustacean"], xp=88, family="Mirelurks", family_text=MIRELURKS,
   body=8, mind=6, melee=5, guns=None, other=4, health=20, initiative=14, defense=1, defense_note="2 if aiming at the face",
   phys=4, enrg=2, rads=IMM, pois=4, dr_note=MIRE_DR,
   attacks=[atk("Pincers", "Body", "Melee", 14, 9, "Physical")],
   abilities=[imm_rad("mirelurk hunter"), weak_point("mirelurk hunter"), aquatic("mirelurk hunter")],
   butcher=butch("mirelurk", 0, "2CD portions of mirelurk meat. For each Effect rolled, they also yield 1 softshell mirelurk meat."),
   description="Hunters appear to be descended from lobsters rather than crabs, giving them an elongated appearance with a flared tail. Like their crab-like cousins, they also have powerful pincers and are even more aggressive. Their shells are typically more resilient, and they have developed the ability to spit an acidic substance at their prey.")

cr(name="Mirelurk Queen", lvl=19, keywords=["Mutated", "Crustacean"], xp=137, family="Mirelurks", family_text=MIRELURKS,
   body=12, mind=6, melee=5, guns=None, other=4, health=50, initiative=18, defense=1, defense_note="2 if aiming at the face",
   phys=10, enrg=7, rads=IMM, pois=9, dr_note="Torso, Legs, Arms: 10 Phys. DR. Face: 5 Phys. DR.",
   attacks=[atk("Pincers", "Body", "Melee", 17, 12, "Physical", ["Vicious"]),
            atk("Acid Spray", "Body", "Melee", 17, 10, "Radiation", ["Piercing"])],
   abilities=[ab("Hatchling Spawn", "Once per round the GM may spend 4 AP as a major action to spawn a group of 4 mirelurk hatchlings. If this action is taken, the mirelurk queen may not make an attack as a major action in the same round."),
              imm_rad("mirelurk queen"),
              ab("Immune to Fear", "The mirelurk queen cannot be intimidated or threatened in any way and will either ignore or attack anyone who attempts to threaten or intimidate it."),
              weak_point("mirelurk queen"), aquatic("mirelurk queen"), big("mirelurk queen"), aggressive("mirelurk queen")],
   inventory=[ab("Scavenging", "Upon the mirelurk queen's death the players can find several items and caps among its body and lair. Roll 4d20 for the number of caps that can be found, roll 4CD and for each effect rolled make a single roll on the random junk table. The lair or body may also contain up to three weapons, and 3d20 rounds of ammunition appropriate to the weapons found, at the GM's discretion.")],
   caps="4d20",
   butcher=butch("mirelurk queen", 0, "5 portions of queen mirelurk meat."),
   description="A rare variant of an average crab-like mirelurk, queens are even more terrifying and dangerous. They stand taller than any other mirelurk subspecies with some reaching the gigantic height of a behemoth. In addition to their added size, they are one of the most aggressive variants. Like all mirelurks, their shell is almost impenetrable but the soft skin of their face is still a weak spot. Mirelurk queens also can spit acid, as well as dispatching swarms of their hatchlings at would-be enemies. They are extremely protective of their nests and eggs and will viciously defend if threatened. You cannot mistake coming across one of these rare creatures, as they let out a terrifying sonic roar to announce their attacks.")

cr(name="Mutant Hound", lvl=4, keywords=["Mutated", "Mammal"], xp=31,
   body=9, mind=5, melee=3, guns=None, other=1, health=10, initiative=10, defense=1,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=[atk("Bite", "Body", "Melee", 9, 3, "Physical")],
   abilities=[imm_rad("mutant hound"), imm_poi("mutant hound"), keen("mutant hound"),
              ab("Warning Howl", "During the first round of combat, a Mutant Hound may howl as a major action. Each super mutant or Mutant Hound within Long range may make a second minor action on their next turn. No NPC may benefit from this ability more than once per combat.")],
   butcher=butch("Mutant Hound", 1, "1CD portions of Mutant Hound meat, +1 per AP spent. If an Effect is rolled, it also yields 1 common material."),
   description="These mutant dogs differ greatly from their domestic and rabid cousins. While the latter often turn rabid due to radiation exposure, mutant hounds are not natural creatures. They are created through exposure to the Forced Evolutionary Virus. They are several times larger than normal dogs, with an increased muscle mass and aggression, and suffer detrimental effects of lowered intelligence seen in super mutants. Their skin is often a patchy green color and they lack any fur. They are almost always found in the company of super mutants, who use them as guard dogs. It is unknown if this is their primary purpose, or if like humans, super mutants keep them for companionship.")

cr(name="Radroach", lvl=1, keywords=["Mutated", "Insect"], xp=10,
   body=5, mind=4, melee=1, guns=None, other=2, health=6, initiative=9, defense=2,
   phys=0, enrg=0, rads=IMM, pois=IMM,
   attacks=[atk("Bite", "Body", "Melee", 6, 1, "Physical", ["Radioactive"])],
   abilities=[imm_rad("radroach"), imm_poi("radroach"), little("radroach"),
              ab("Sneaky", "A radroach has a TN of 10 for Sneak tests, and rolls +1d20 on sneak attacks.")],
   butcher=butch("radroach", 0, "1 portion of radroach meat."),
   description="Cockroaches were a common pest in pre-War America, and after the bombs fell and brought about a nuclear apocalypse, not much changed. Dubbed as radroaches for their radioactive bite, these creatures are far larger than their ancestors but are still as much of a pest. Often infesting ruined buildings, rubbish heaps, and other dark, dank locations, they attack their prey by jumping at them and attacking with their pincers. While easy to deal with in small numbers, swarms can easily overwhelm the unprepared and devastate settlements if left unchecked.")

cr(name="Radscorpion", lvl=7, keywords=["Mutated", "Arachnid"], xp=74,
   body=7, mind=5, melee=5, guns=None, other=3, health=21, initiative=12, defense=1,
   phys=4, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Claw", "Body", "Melee", 11, 4, "Physical", ["Vicious"]),
            atk("Sting", "Body", "Melee", 11, 3, "Poison", ["Persistent"])],
   abilities=[imm_rad("radscorpion"), imm_poi("radscorpion"), big("radscorpion"),
              ab("Burrow", "A radscorpion can tunnel under the ground to strike at attackers. Burrowing into the ground takes a major action, and while burrowing the radscorpion is not visible and cannot be targeted by attacks. It burrows two zones as a major action, moving underneath existing zones. It takes only a minor action to emerge from the ground after burrowing. A radscorpion cannot burrow through stone, metal, or wood."),
              ab("Weak Spot", "If an attacker chooses to target the radscorpion's head, it ignores the creature's DR. This does not apply against hits which hit the head due to random chance.")],
   butcher=butch("radscorpion", 1, "2CD portions of radscorpion meat. If an Effect is rolled, then it also yields 1 Rare material, or a radscorpion egg if two Effects are rolled."),
   description="The mutated form of the common emperor scorpion, radscorpions are one of the more terrifying creatures to be found in the wasteland. These creatures perhaps received the most drastic mutation in size, with the largest being only a bit shorter than a small car. Their heavily armored bodies, powerful pincers, hefty stinger, and immense speed make them difficult to kill. Some of these creatures can even rival the fearsome deathclaw in their deadliness. The impact of their stingers combined with the poison can easily bring down even a large creature or armored human in one or two well placed hits. With the ability to burrow underground and surprise prey, they are truly a predator that any traveler should fear.")

cr(name="Radstag", lvl=5, keywords=["Mutated", "Mammal"], xp=38,
   body=5, mind=5, melee=3, guns=None, other=2, health=10, initiative=10, defense=1,
   phys=1, enrg=0, rads=IMM, pois=0,
   attacks=[atk("Antlers", "Body", "Melee", 8, 5, "Physical", ["Piercing"])],
   abilities=[],
   butcher=butch("radstag", 0, "2CD of radstag meat. If an Effect is rolled, it also yields a radstag hide."),
   description="These creatures are the mutated descendants of the common deer. While they retain a mostly unchanged form in that their body remains deer-like and they sport antlers, they suffer the same mutation as brahmin in having two heads. The inner eye of each head is blind, requiring the radstag to navigate using both heads. Like brahmin, both heads can move independently. The other strange mutation that is very apparent is the additional two legs that hang undeveloped from the front of the creature's chest. While the radstag can bend these legs when needed for comfort, such as when laying down, they are otherwise useless. While radstags still retain a coat, it is often mangey in places from radiation, and rabid radstags often lose their coat in places. These creatures travel in packs and are usually docile unless threatened.")

cr(name="Stingwing", lvl=5, keywords=["Mutated", "Insect"], xp=38,
   body=6, mind=5, melee=3, guns=None, other=2, health=9, initiative=11, defense=3,
   phys=0, enrg=0, rads=IMM, pois=IMM,
   attacks=[atk("Barbed Stinger", "Body", "Melee", 9, 2, "Physical", ["Persistent (Poison)"])],
   abilities=[imm_rad("stingwing"), imm_poi("stingwing"), little("stingwing"), flying("Stingwing"),
              ab("Dive-Bomb", "If a stingwing moves into Reach and makes a melee attack in the same turn, it may re-roll 1d20 on the attack. After the attack, it may spend 1AP to move one zone.")],
   butcher=butch("stingwing", 0, "1CD portions of stingwing meat."),
   description="The mutated form of the pre-War scorpion fly, Stingwings are another one of the wasteland's common flying insects. They can often be found building nests in the same conditions and areas as bloatflies and bloodflies due to their similar preference in climate and food sources. Stingwings have developed a venomous sting which is both deadly and painful. These creatures are incredibly fast and agile, making them a difficult opponent to face in a swarm, and rush at their prey to bring it down as quickly as possible. They create nests both on the ground and at heights, which can be spotted by the bright yellow honey-like ooze they secrete. If nests are disturbed or threatened, a swarm of stingwings often emerge to defend it.")

cr(name="Yao Guai", lvl=14, keywords=["Mutated", "Mammal"], xp=102,
   body=9, mind=6, melee=5, guns=None, other=4, health=37, initiative=15, defense=1,
   phys=2, enrg=1, rads=IMM, pois=2,
   attacks=[atk("Claws", "Body", "Melee", 14, 9, "Physical", ["Vicious"]),
            atk("Bite", "Body", "Melee", 14, 10, "Physical", ["Piercing"])],
   abilities=[imm_rad("yao guai"), big("yao guai"), aggressive("yao guai")],
   butcher=butch("yao guai", 1, "2CD portions of yao guai meat; if an Effect is rolled, it also yields 2 common materials."),
   description="These terrifying creatures are what remains of the bear population after the Great War. Heavily mutated, with longer claws, more muscle mass, and a powerful bite, the yao guai is not a creature any wasteland traveler wants to come across. They are territorial and protective of their young and pack if part of one. These violent creatures have even been known to take on deathclaws if they threaten the yao guai's territory.")

GHOULS = "Humans who suffer the effects of radiation sometimes end up suffering a similar fate to some wasteland creatures. Rather than falling ill and perishing from radiation sickness, they instead experience the phenomenon known as ghoulification. This gives them a zombie-like appearance, as flesh begins to slacken from the muscle and bones and in some cases hair loss. It can often give the appearance of rotting flesh, but this is just a side effect of the radiation damaging the cells of the body. Another obvious symptom of ghoulification is the vocal cords becoming damaged, often resulting in a raspy quality to the person's voice. No one knows why some people become ghoulified and others simply die of exposure, but many theories point to a genetic disposition. While ghouls can live hundreds of years, not all retain their humanity. For many, the process of ghoulification ravages not just the body but the mind too, leading to them descending to a feral state, where they become nothing more than mindless creatures who attack non-ghouls upon sight."
def ghoul(n): return ab("Ghoul", f"A {n} is healed by radiation. It regains 1HP for every 3 points of Radiation damage inflicted upon it.")
def play_dead(n): return ab("Play Dead", f"A {n} which is prone and not moving is difficult to tell apart from a corpse. It takes a PER + Survival test, difficulty 2, to spot a ghoul which is currently 'playing dead'. They often use this to ambush unsuspecting passers-by.")

cr(name="Feral Ghoul", lvl=3, keywords=["Mutated", "Human"], xp=10, family="Ghouls", family_text=GHOULS,
   body=5, mind=5, melee=3, guns=None, other=2, health=8, initiative=10, defense=1,
   phys=0, enrg=0, rads=IMM, pois=IMM,
   attacks=[atk("Unarmed", "Body", "Melee", 8, 3, "Physical", ["Radioactive"])],
   abilities=[imm_rad("feral ghoul"), imm_poi("feral ghoul"), feral("feral ghoul"), ghoul("ghoul"), play_dead("feral ghoul")],
   junk="2CD junk items can be found on a dead ghoul's body, which can be salvaged as normal.",
   description="Ranging in age from those who underwent ghoulification hundreds of years ago, and for those whom the process quickly degraded their body and mind, feral ghouls are what remain once humanity is lost. They are violent creatures who attack by rushing their victims and clawing at them. They cannot be reasoned with, having lost the ability to understand speech and seem to possess little higher thinking. Some appear to retain some sense of memory, carrying items that they would have done in their pre-feral state or returning to places they once knew. Feral ghouls often leave other ghouls alone, regardless of them being feral or not, but attack all other creatures on sight.")

cr(name="Glowing One", lvl=9, keywords=["Mutated", "Human"], xp=67, family="Ghouls", family_text=GHOULS,
   body=8, mind=5, melee=5, guns=None, other=3, health=21, initiative=12, defense=1,
   phys=4, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Unarmed", "Body", "Melee", 12, 7, "Physical", ["Radioactive"])],
   abilities=[ab("Radiation Pulse", "Once per combat, the glowing one may unleash a pulse of radiation. This inflicts 5CD radiation damage to everything within Range C. If it inflicts 3 or more damage, then any defeated ghoul within that range is restored to 1HP and returns to the fight."),
              ab("Glowing", "The glowing one is saturated with so much radiation that they literally glow, emitting a strange luminescence and irradiating the world around them. The glowing feral ghoul inflicts 2CD Radiation damage to anyone within Reach of it. In addition, any melee attacks it makes gain the Radioactive damage effect; if it already had this damage effect, it instead inflicts 2 Radiation damage per Effect rolled."),
              imm_rad("glowing one"), imm_poi("glowing one"), feral("glowing one"), ghoul("glowing one"), play_dead("glowing one")],
   junk="2CD junk items can be found on a dead glowing one's body, which can be salvaged as normal.",
   description="These glowing green ghouls are what happens when a feral ghoul, or someone predisposed to ghoulification absorbs radiation in extreme excess. The result is a feral ghoul that becomes a conduit of radiation. They glow a deep green color and emit heavy radiation even after death. They can even discharge radiation outwards in a toxic cloud, which can heal the injuries of other ghouls and cause extreme radiation damage to non-ghouls.")
