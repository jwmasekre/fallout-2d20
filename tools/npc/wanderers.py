# Wanderer's Guide creatures (sourcebook 4, 0032). A dash for DR is NULL.
from core_creatures import IMM, atk, ab, imm_rad, imm_poi, little, big, keen, aggressive, flying

C = []
def cr(**k): C.append(k)
def butch(n, diff, yields): return f"Scavengers can butcher a dead {n} with a successful END + Survival test with a difficulty of {diff}. This yields {yields}"
def weak(n, loc): return ab("Weak Spot", f"If an attacker chooses to target the {n}'s {loc}, it ignores the creature's DR. This does not apply against hits which hit the head due to random chance.")
def amphibious(n): return ab("Amphibious", f"The {n} can swim and submerge itself in water for a number of rounds equal to its body statistic before needing to come up for air. It suffers no difficulty increase for attacks and movements made underwater.")
def diver(n): return ab("Diver", f"The {n} can swim and submerge itself in water for a number of rounds equal to its body statistic before needing to come up for air. They suffer no difficulty increase for attacks and movements made underwater.")
def frenzy(n): return ab("Frenzy", f"If an attacker deals an injury to the {n}'s head the {n} goes into a pained frenzy and treats all creatures and characters as enemies for the rest of the encounter.")
def leap(total): return ab("Leap", f"Cave crickets are unusually agile creatures. It may first move up to one zone when it uses its Impaling Horn. This adds 1CD to the weapon's damage (for {total}CD total).")
def massive(n, what="it"): return ab("Massive Strength", f"A {n} is capable of lifting and throwing objects as large as a standard car.")

cr(name="Albino Radscorpion", lvl=14, type=2, keywords=["Mutated", "Arachnid"], xp=204,
   body=11, mind=6, melee=5, guns=None, other=4, health=78, initiative=17, defense=1,
   phys=6, enrg=5, rads=IMM, pois=IMM,
   attacks=[atk("Claw", "Body", "Melee", 16, 6, "Physical", ["Vicious"]),
            atk("Sting", "Body", "Melee", 16, 7, "Poison", ["Persistent"])],
   abilities=[imm_rad("albino radscorpion"), imm_poi("albino radscorpion"), big("albino radscorpion"),
              ab("Burrow", "An albino radscorpion can tunnel under the ground to strike at attackers. Burrowing into the ground takes a major action, and while burrowing the albino radscorpion is not visible and cannot be targeted by attacks. It burrows two zones as a major action, moving underneath existing zones. It takes only a minor action to emerge from the ground after burrowing. An albino radscorpion cannot burrow through stone, metal, or wood."),
              ab("Solar Regeneration", "The albino radscorpion is unusual amongst its kin as, beyond its lack of carapace pigmentation, it has mutated to absorb energy from sunlight. At the start of each round, if the albino radscorpion is in direct sunlight, it recovers 3 health points."),
              weak("albino radscorpion", "head")],
   butcher=butch("albino radscorpion", 1, "2CD portions of radscorpion meat; if an Effect is rolled, it also yields 1 radscorpion stinger, or a radscorpion egg if two Effects are rolled."),
   description="Pale and grotesque, these mutated monstrosities roam the Wasteland looking for prey, ranging from brahmin to deathclaws; there are few things they won't fight. Twice the size of their obsidian cousins, the albino radscorpion has mutated beyond the normal bonds of nature. Its lighter carapace, though more sensitive to light, transforms the sun's rays into energy, increasing its endurance and vitality. Able to shrug off heavy wounds, immune to radiation, and with a deadly poison sting, the albino radscorpion is able to go toe to toe with the greatest threats the wasteland has to offer. Though they rely mostly on the sting to fight, evidence of their claws can be found in their wake; an eviscerated carcass torn to pieces, or the limbs and extremities of once mighty foes. Whatever the case, the albino radscorpion is not something to be messed with.")

cr(name="Angler", lvl=9, keywords=["Mutated", "Amphibian"], xp=109,
   body=9, mind=7, melee=4, guns=5, other=4, health=24, initiative=16, defense=2,
   phys=4, enrg=6, rads=IMM, pois=IMM,
   attacks=[atk("Spit", "Body", "Guns", 14, 7, "Energy", ["Persistent"], rng="M", rate=0),
            atk("Bite", "Body", "Melee", 13, 6, "Physical", ["Piercing 1"])],
   abilities=[imm_rad("angler"), imm_poi("angler"), amphibious("angler"),
              ab("Patient Predator", "The angler are patient and cunning hunters. An angler that is submerged in water and not moving is difficult to tell apart from a knot of lure weed. It takes a PER + Survival test with a difficulty of 3 to spot an angler that is lying in wait. If undetected, the angler can make a sneak attack when its unsuspecting prey comes into Close range.")],
   butcher=butch("angler", 1, "2CD portions of angler meat with a 1 Common material for each Effect rolled."),
   description="In the foggy swamps of the Wastelands, raiders are treated to a variety of botanical delights, from aster to lure weed. But caution to the unobservant harvester, as not all plants are as they seem, some are not even plants at all. Utilizing a specialized bioluminescent growth on the top of its head, the angler lurks underwater, disguising itself amongst shoots of lure weed. It patiently lies in wait for prey it knows best before erupting from the water, hurling gouts of flaming bile at its victims now too close to retreat. Only in dire circumstances will the angler rely on tooth and claw to fight, always preferring to remain at range, bombarding its foe with flaming spittle from a safe distance.")

CRICKET_BUTCH = "1CD cave cricket meat; if an effect is rolled, it also yields 1 acid concentrate (Settler's Guide Book, Chapter 4: Equipment, p.89)."
cr(name="Cave Cricket", lvl=2, keywords=["Mutated", "Insect"], xp=17, family="Cave Crickets",
   body=6, mind=3, melee=2, guns=None, other=2, health=8, initiative=9, defense=2,
   phys=3, enrg=0, rads=IMM, pois=2,
   attacks=[atk("Impaling Horn", "Body", "Melee", 8, 4, "Physical", ["Piercing 1"]),
            atk("Bite", "Body", "Melee", 8, 3, "Physical")],
   abilities=[imm_rad("cave cricket"), leap(5), keen("cave cricket")],
   butcher=butch("cave cricket", 1, CRICKET_BUTCH),
   description="These carnivorous mutated crickets are \"pretty good eating,\" according to locals, their powerful legs providing rich and lean meat, high in protein and radiation. Usually found in groups, these insects are fiercely territorial and will swarm anything on sight, using their speed and size to outmaneuver foes and run them through with their horns. As always, wastelanders are advised to keep their eyes open, as these dust-colored critters are hard to spot and seem to always see danger coming.")

cr(name="Cave Cricket Piercer", lvl=5, keywords=["Mutated", "Insect"], xp=38, family="Cave Crickets",
   body=7, mind=4, melee=3, guns=None, other=2, health=12, initiative=11, defense=2,
   phys=4, enrg=1, rads=IMM, pois=2,
   attacks=[atk("Impaling Horn", "Body", "Melee", 12, 5, "Physical", ["Piercing 1"]),
            atk("Bite", "Body", "Melee", 12, 4, "Physical")],
   abilities=[imm_rad("cave cricket piercer"), leap(6), keen("cave cricket piercer")],
   butcher=butch("cave cricket", 1, CRICKET_BUTCH),
   description="Compared to their tan-colored cousins, the greenish hue of these crickets' exoskeletons makes them stand out from the crowd. Faster, stronger, and more aggressive than the usual breed, the cave cricket piercer often leads the charge, sometimes even venturing out on its own to deal with trespassers.")

cr(name="Cazador", lvl=10, keywords=["Mutated", "Insect"], xp=74,
   body=8, mind=5, melee=4, guns=None, other=3, health=13, initiative=13, defense=2,
   phys=None, enrg=None, rads=IMM, pois=IMM,
   attacks=[atk("Stinger", "Body", "Melee", 12, 8, "Poison", ["Persistent"])],
   abilities=[imm_rad("cazador"), imm_poi("cazador"), flying("Cazador"),
              ab("Evade", "Cazadores will home in on any threat to their nests with startling speed. If the cazador uses the Sprint action, it increases its defense by +1 (up to a total of 3) until the start of its next turn."),
              ab("Potent Sting", "Cazador stings are amongst the deadliest in the Wastelands. Whenever the cazador hits with its Stinger, it is treated as if one Effect is rolled. Any additional Effects rolled are counted as normal."),
              little("cazador")],
   butcher=butch("cazador", 1, "1CD cazador egg; if an Effect is rolled, this also yields 1 cazador stinger."),
   description="Unlike most other insects encountered in the Wasteland, cazadores are not, in fact, the result of radioactive mutation. They were engineered in the Big Mountain Research and Development Center, the home of a privately owned pre-War defense company. Although their creator, Dr. Borous, insists that all examples of the species are held securely within Big MT, any unwary traveler of the Mojave Wasteland can attest to the fact that this is most certainly not the case. Cazadores can be found swarming the Mojave Wasteland and protecting their nests from unwanted interference. If you spy the glint of orange wings on the horizon, it's best to make yourself scarce if you don't wish to experience their excruciating stings.")

DC_ATTACKS = lambda tn, slam, heavy: [
    atk("Claws", "Body", "Melee", tn, 12, "Physical", ["Vicious", "Piercing 2"]),
    atk("Slam", "Body", "Melee", tn, 8, "Physical", ["Stun"]),
    atk("Heavy Object", "Body", "Guns", heavy, 8, "Physical", ["Stun"], ["Thrown"], "M")]
cr(name="Deathclaw Matriarch", lvl=20, type=3, keywords=["Mutated", "Lizard"], xp=432,
   body=12, mind=10, melee=5, guns=5, other=5, health=156, initiative=22, defense=1,
   phys=8, enrg=10, rads=IMM, pois=10,
   attacks=DC_ATTACKS(17, 17, 15),
   abilities=[imm_rad("deathclaw matriarch"), big("deathclaw matriarch"), keen("deathclaw matriarch"),
              ab("Rend", "A deathclaw matriarch may choose to make an even deadlier claw attack by increasing its difficulty by +1 if it succeeds the attack damage is increased by +2CD."),
              massive("deathclaw matriarch"),
              ab("Matriarchal Fury", "Once per combat the deathclaw matriarch can channel all its bestial rage and protective fury at its nest being disturbed into a supernatural burst of energy and speed. For the next round, all attacks made by the deathclaw matriarch have the Breaking damage effect."),
              aggressive("deathclaw matriarch"),
              ab("Pack Mother", "As a minor action, the deathclaw matriarch may spend 2 Action Points to command another deathclaw within Close range to perform a major action immediately."),
              ab("Immune to Fear", "The deathclaw matriarch cannot be intimidated or threatened in any way and will weather ignore or attack anyone who attempts to threaten or intimidate it."),
              ab("Alphas Presence", "Deathclaws that share a scene with the deathclaw matriarch are inspired by its presence, as long as they can see or hear the deathclaw matriarch they gain the following benefits. They gain +2 to mind and gain Immune to Fear. When the deathclaw matriarch reaches half its total health points, all deathclaws within Medium range of the deathclaw matriarch spend 1 less AP when buying bonus d20s for the remainder of the scene.")],
   butcher=butch("deathclaw matriarch", 1, "3CD portions deathclaw meat, if an effect is rolled this yields a deathclaw claw and a deathclaw egg if two effects are rolled."),
   description="There is one creature in the Wastelands that strikes fear into the hearts of all who see it, the deathclaw. Huge genetically engineered creatures that are sure to end the life of anyone foolish enough to take one on. But in the wastelands, there is always a bigger fish and, unfortunately, a bigger deathclaw. The deathclaw matriarch is a queen amongst monsters, always the strongest in their pack. They lead claw-in-claw with a deathclaw alpha. Once they lay claim to a territory and build a nest, anyone foolish or unfortunate enough to disturb them is almost guaranteed to meet a swift and painful end. These protective matriarchs seldom guard their nests alone.")

cr(name="Floater", lvl=6, keywords=["Mutated", "Invertebrate"], xp=45,
   body=7, mind=4, melee=None, guns=3, other=2, health=20, initiative=12, defense=1,
   phys=1, enrg=1, rads=1, pois=1,
   attacks=[atk("Flamer", "Body", "Guns", 10, 3, "Energy", ["Burst", "Persistent", "Spread"], ["Debilitating", "Inaccurate"]),
            atk("Combust", "Body", "Guns", 10, 5, "Energy", ["Persistent"], ["Blast", "Delay (2)"])],
   abilities=[ab("Ambush", "The floater hides underground, its tongue protruding from the earth, emitting a bright clout of color. A successful INT + Survival test with a difficulty of 2 reveals its location. If a character succeeds in this test, they and their allies are unaffected by its Shock Tactics ability."),
              ab("Shock Tactics", "When the floater bursts from its Ambush, all creatures within Close who were unaware of the floater make an END + Survival with a difficulty of 2. Until the end of its next turn, each creature that failed this test suffers a +1 difficulty on attacks made against the floater and their allies."),
              ab("Floating", "The floater floats above the ground and is unaffected by difficult terrain or obstacles."),
              ab("Combust", "When the floater is reduced to 0 HP, it clutches its head and lets out a shriek as its gas sack expands. It uses its major action to combust. This attack is an attack centered upon itself and kills the floater."),
              ab("Mutant Friend", "Floaters are friendly to super mutants, unless hurt by them. Super mutants gain one automatic success on any CHA-based test that involves taming or instructing this creature."),
              ab("Abnormal Anatomy", "The floater still retains the anatomy of a flatworm. As such, all hit locations other than the head counts as torso hits.")],
   butcher=butch("floater", 0, "1 Common material; for each effect rolled, gain 1 flamer fuel."),
   description="Named after their large flotation sacks, these creatures were the answer to a question posed by West Tek, what happens when a flatworm is exposed to the Forced Evolutionary Virus? The result was surprising, changing the soft-bodied invertebrate into an unrecognizable floating sack of bile and menace. After breaking confinement, they took their place in the wilderness, hunting prey by burrowing underground and luring them close by emitting a vibrant and colorful mist from their exposed tongue. This was until they were found by the super mutants, another victim of the FEV, who shared a particular bond with them. Though they can still be found in the wild many have been tamed and now work alongside the super mutants and their mutant hounds.")

# Gatorclaw: the book gives only these numbers and Diver, and says it uses the
# core Deathclaw otherwise. Melee/Other, attacks and abilities come from the
# core Deathclaw, with TNs from Body 11.
cr(name="Gatorclaw", lvl=11, type=2, keywords=["Mutated", "Reptile"], xp=162,
   body=11, mind=5, melee=5, guns=None, other=3, health=66, initiative=16, defense=1,
   phys=6, enrg=6, rads=IMM, pois=9,
   attacks=[atk("Claws", "Body", "Melee", 16, 6, "Physical", ["Piercing 1"]),
            atk("Slam", "Body", "Melee", 16, 4, "Physical", ["Stun"]),
            atk("Heavy Object", "Body", "Guns", 11, 4, "Physical", ["Stun"], ["Thrown"], "M")],
   abilities=[diver("gatorclaw"), imm_rad("gatorclaw"), big("gatorclaw"), keen("gatorclaw"),
              ab("Rend", "A gatorclaw may choose to make a deadlier Claw attack by increasing the difficulty of the attack by +1. If it succeeds, the attack's damage increases by +2CD."),
              weak("gatorclaw", "torso"), massive("gatorclaw")],
   options=[ab("Gatorclaw Conversion", "The gatorclaw uses the same base stats as the deathclaw (Fallout: The Roleplaying Game Core Rulebook, p.342) and be repurposed with some minor changes. (Here: Body, Mind, HP, Initiative, Defense, DR and Diver are from the gatorclaw entry; skills, attacks and the other abilities are the deathclaw's, with TNs from Body 11.)")],
   description="Created by Dr. Darren McDermot, resident biologist at Nuka World's Safari Adventure Replication Facility, the gatorclaw was designed by splicing the DNA of the Jackson chameleon (the genetic ancestor of the mighty deathclaw) and the American alligator. Initially unsuccessful, it was only when McDermot extracted a sample of the FEV from a deceased super mutant did his project bear fruit. Though originally created to protect McDermot, the gatorclaws turned on their master as they grew too powerful and ferocious. They now wander Nuka World as apex predators, shorter and squatter than a deathclaw but even more dangerous. Rumors say that McDermot never managed to turn off the replicator creating the gatorclaws before he died. If true, this would be disastrous for the wastelands.")

cr(name="Gecko", lvl=2, keywords=["Mutated", "Reptile"], xp=17,
   body=5, mind=4, melee=2, guns=None, other=3, health=9, initiative=9, defense=1,
   phys=None, enrg=None, rads=None, pois=None,
   attacks=[atk("Bite", "Body", "Melee", 7, 3, "Physical")],
   abilities=[diver("gecko")],
   butcher=butch("gecko", 0, "one portion of gecko meat."),
   description="In the Mojave Wasteland, two things are inevitable: dehydration and gecko bites. Unassuming long, these waist-high creatures attack in packs charging at their foes on their hind legs, frills splayed and mouths open, ready to bite. Wherever a gecko attacks or is attacked, its pack will soon be hot on the heels of whoever dared stray too close.")

cr(name="Giant Ant", lvl=3, keywords=["Mutated", "Insect"], xp=24,
   body=6, mind=4, melee=3, guns=None, other=3, health=9, initiative=10, defense=1,
   phys=1, enrg=1, rads=IMM, pois=IMM,
   attacks=[atk("Bite", "Body", "Melee", 9, 4, "Physical")],
   abilities=[imm_rad("giant ant"), frenzy("giant ant")],
   options=[ab("Fire Ants", "Originally found in the Capital Wasteland, these creatures are the results of Dr. Lesko's ill-fated attempt to reduce giant ants back to their pre-War size. Needless to say, his experiment did not go as planned, and rather than returning to their minuscule size, these ants instead became increasingly aggressive and developed the ability to spit fire. When featuring fire ants, modify the giant ant as follows: Increase Guns to 3. Add the following attack, FIRE SPIT: BODY + Guns (TN 9) 3CD Persistent Energy damage, Range M")],
   butcher=butch("giant ant", 1, "one portion of giant ant meat."),
   description="In the many years since the Great War, little has changed about these arthropods, living in colonies supporting their queen in a rigid social structure. The only noticeable change is their size. Ranging from the size of a dog to that of a minibus, these ants truly deserve the title giant. Like their ancestors, giant ants have a strong sense of teamwork, holding the nest and their queen above any individual member. Though many specialized ants exist even the lowliest drone will fight and gather for the good of the nest, even at the cost of their own life.")

cr(name="Giant Mantis", lvl=7, keywords=["Mutated", "Insect"], xp=52,
   body=8, mind=4, melee=4, guns=None, other=2, health=15, initiative=12, defense=1,
   phys=3, enrg=1, rads=1, pois=IMM,
   attacks=[atk("Claw", "Body", "Melee", 12, 4, "Physical", ["Piercing 1", "Vicious"])],
   abilities=[imm_poi("giant mantis"), frenzy("giant mantis"),
              ab("Pounce", "The giant mantis utilizes its wings to swiftly pounce upon its prey. It can use its major action to leap anywhere within Medium range. Doing so will add 2CD to its next claw attack (for 6CD total)."),
              ab("Sneaky", "A giant mantis has a TN of 10 for its Sneak tests, and rolls +1d20 on sneak attacks.")],
   butcher=butch("giant mantis", 1, "2CD portions of giant mantis foreleg."),
   description="First originating in Vault 22, this mutated insect has developed in harmony with the deadly Beauveria mordicana fungus. Introduced as pest control in a Green Vault experiment, these insects showed initial promise, killing off pests less vulnerable to the killer fungus and self-regulating their own population when prey was in short supply. However, once the human inhabitants of the vault fell victim to the fungus the mantises took over. With humans no longer there to regulate them, they flourished and grew, becoming as large as the people that once looked over them. They now spend their time hunting, lying in ambush to eat anyone who would come near the now abandoned vault, or dragging their victims within to feed them to the fungus.")

cr(name="Gulper", lvl=10, keywords=["Mutated", "Amphibian"], xp=74,
   body=8, mind=5, melee=5, guns=None, other=4, health=18, initiative=13, defense=1,
   phys=4, enrg=6, rads=IMM, pois=8,
   attacks=[atk("Bite", "Body", "Melee", 15, 6, "Physical", ["Breaking"]),
            atk("Slam", "Body", "Melee", 15, 5, "Physical"),
            atk("Heavy Object", "Body", "Guns", 10, 4, "Physical", ["Stun"], ["Thrown"], "M")],
   abilities=[imm_rad("gulper"), amphibious("gulper"),
              ab("Patient Predator", "A gulper have an unusual habit of hanging by its tail from tree branches. It takes a PER + Survival test with a difficulty of 3 to spot a gulper. If undetected, the gulper can make a sneak attack when its unsuspecting prey comes into Close range."),
              ab("Massive Strength", "The gulper's strength is concentrated in its tails and neck, and it is capable of launching objects as large as a standard car."),
              aggressive("gulper"), weak("gulper", "torso")],
   butcher=butch("gulper", 1, "2CD portions of gulper innards and 1 irradiated blood with each Effect rolled providing 1 Uncommon material."),
   description="Descended from salamanders, these slick reptilians can be found anywhere swampy and dank, preferring to stay near water these creatures spend much of their time residing in trees. Hanging upside down by their tails to rest and recuperate or watch for prey. When on land, gulpers walk predominantly on two legs, though if speed is required, they can run on all fours, and easily outrun most humans.")

cr(name="Hermit Crab", lvl=12, type=2, keywords=["Mutated", "Crustacean"], xp=176,
   body=12, mind=4, melee=3, guns=None, other=None, health=72, initiative=16, defense=2,
   phys=7, enrg=6, rads=7, pois=None,
   attacks=[atk("Claw", "Body", "Melee", 15, 5, "Physical")],
   abilities=[big("hermit crab"),
              ab("Metallic Shell", "As a major action, the hermit crab may retreat inside its shell. While it is inside its shell, it gains +3 to all DRs, its defense becomes 0, and it may not voluntarily take any move actions. The hermit crab may exit its shell as a minor action."),
              ab("Hatching Spawn", "While inside the shell, the GM may spend up to 5 AP as a major action to spawn a group of 5 hermit crab hatchlings."),
              ab("Camouflage", "While it remains motionless and in its shell, the hermit crab is indistinguishable from a wrecked vehicle. Close inspection or attempting to enter the vehicle will reveal the object as a creature."),
              ab("Slow", "The hermit crab cannot sprint and any movement action is always a major action for it.")],
   options=[ab("Hermit Crab Hatchlings", "Hermit crab hatchlings are nearly identical to mirelurk hatchlings (Fallout: The Roleplaying Game Core Rulebook, p.344). They even look similar and behave like them.")],
   inventory=[ab("Scavenging", "Upon a hermit crab's death, the players can find several items and caps among its body. Roll 3d20 for the number of caps that can be found, and 5CD for the number of junk items found. The body contains a mix of weaponry, roll twice on the ranged weapons table and once on the melee weapons table There will also be 2d20 rounds of ammunition appropriate to the weapons found.")],
   caps="3d20",
   butcher=butch("hermit crab", 1, "2CD portions of hermit crab meat"),
   description="Having grown far too large for simple shells to contain them, these gigantic crustaceans have taken up residence in the ruined vehicles of the Wastelands. Using them to protect their squishy innards and hide from their unsuspecting prey. They spring out into action, using their giant claws to rend flesh from bone and then retreating back into their shells should things turn dire spawning hatchlings to protect themselves.")

cr(name="Honey Beast", lvl=7, keywords=["Mutated", "Insect"], xp=52, family="Bees",
   body=6, mind=6, melee=3, guns=None, other=None, health=20, initiative=12, defense=1,
   phys=2, enrg=2, rads=9, pois=5,
   attacks=[atk("Bite", "Body", "Melee", 9, 4, "Physical", ["Piercing 1", "Radioactive"]),
            atk("Sting", "Body", "Melee", 9, 3, "Poison", ["Persistent"])],
   abilities=[ab("Protective Swarm", "The honey beast is surrounded by a swarm of bees, ready to protect their home. The first time an attacker enters within Reach of the honey beast on a turn or at the start of its turn, they suffer 1CD Poison damage."),
              ab("Swarm Spawn", "The honey beast may spend 1-3 AP as a minor action to spawn a bee swarm for each Action Point spent."),
              ab("Kick the Nest", "When the honey beast suffers a critical hit, roll 2CD and add the total rolled as Action Points to the GM's pool.")],
   butcher=butch("honey beast", 1, "1CD portions of honey, 1CD portions of honeycomb and for each effect rolled gain 1 Uncommon material."),
   description="Most bees managed to generally avoid the effects of radiation, remaining small and social. This bee was an exception, growing larger than a brown bear and horrific to behold. Its wings are no longer strong enough to support their hulking frames. Now, it does nothing more than make a low buzzing noise, hanging limply from its sides while carrying the massive hives on their backs. Bees swarm and buzz around it, living in a mobile and aggressive home. Despite its size, it remains loyal to the colony and its queen, protecting them from large predators that once would have spelled disaster for a hive.")

cr(name="Bee Swarm", lvl=1, keywords=["Mutated", "Insect"], xp=10, family="Bees",
   body=4, mind=4, melee=None, guns=None, other=None, health=5, initiative=8, defense=1,
   phys=0, enrg=0, rads=IMM, pois=IMM,
   attacks=[],
   abilities=[ab("Swarm", "The bee swarm consists of many normal-sized bees that together make up its mass. The swarm is able to occupy the entire zone it is in and is considered to be within Reach of all characters and objects. This does not prevent there being multiple swarms within the same zone. The swarm takes double damage from attacks with the Blast quality, or with the Arc, Burst, or Spread damage effects."),
              ab("Cloud of Stingers", "At the end of the bee swarm's turn, creatures within the zone suffers 1CD Poison damage."),
              ab("Airborne", "The bee swarm can move freely through the air, they ignore most ground-level obstacles and difficult terrain effects, and they can move through \"empty\" zones above the battlefield.")],
   description="Unlike many creatures that now inhabit the wasteland, these creatures have widely avoided the effects of radiation. They live much like they did before the Great War, living in colonies formed around their queen, pollinating the local flora, and making honey. However, when the hive is disturbed, its inhabitants rush out in a swarm to protect it, stinging anything that endangers the hive.")

cr(name="Radrat", lvl=3, keywords=["Mutated", "Mammal"], xp=24, family="Radrats",
   body=7, mind=3, melee=3, guns=None, other=2, health=10, initiative=10, defense=1,
   phys=1, enrg=1, rads=IMM, pois=1,
   attacks=[atk("Bite", "Body", "Melee", 10, 4, "Physical", ["Piercing 1"])],
   abilities=[imm_rad("radrat")],
   butcher=butch("radrat", 1, "1 portion of radrat meat."),
   description="Famous survivors rats fled to the quiet and hidden corners of the world when the bombs dropped, surviving the initial blast but twisted and mutated by the ensuing fallout. Losing their fur and growing in size, the North American rat populous slowly morphed into the creatures that can be seen now. They still chose to hide away, scavenging food under cover of darkness or traveling out from their nests in packs to hunt down food. Whatever the case, these pallid and wrinkled creatures are no kinder in the eyes than their pre-War ancestors, but far more alarming to find in a home.")

cr(name="Glowing Plagued Radrat", lvl=8, keywords=["Mutated", "Mammal"], xp=60, family="Radrats",
   body=8, mind=4, melee=4, guns=None, other=2, health=16, initiative=12, defense=1,
   phys=2, enrg=3, rads=IMM, pois=IMM,
   attacks=[atk("Bite", "Body", "Melee", 12, 6, "Physical", ["Piercing 1", "Radioactive"])],
   abilities=[imm_rad("glowing plagued radrat"),
              ab("Glowing", "The glowing plagued radrat inflicts 2CD Radiation damage to anyone within Reach of it at the start of each of its turns. In addition, any melee attacks it makes gain the Radioactive damage effect (included above).")],
   butcher=butch("radioactive radrat", 1, "2CD portions of radrat meat; if an effect is rolled, this also yields 1 portion of irradiated blood."),
   description="These radrats have absorbed far more radiation than normal, even for the Wasteland. Though appearing the same as their only slightly radiated kin, the ominous green glow that emanates from their body alerts all to their radioactive properties. They are not only polluted by this radiation but have been further mutated by it, making them formidable despite their size.")

cr(name="Scorchbeast", lvl=14, type=2, keywords=["Mutated", "Mammal"], xp=204,
   body=11, mind=6, melee=4, guns=5, other=4, health=74, initiative=17, defense=1,
   phys=6, enrg=6, rads=IMM, pois=IMM,
   attacks=[atk("Screech", "Body", "Guns", 16, 8, "Physical", ["Burst", "Stun"], rng="M", rate=2),
            atk("Wing Strike", "Body", "Melee", 15, 9, "Physical", ["Breaking", "Vicious"]),
            atk("Shockwave", "Body", "Guns", 16, 10, "Physical", ["Burst", "Radioactive"], rng="C")],
   abilities=[ab("Hive Mind", "Scorchbeasts are the originators of the Scorched Plague, as such, and can exert some influence over the rudimentary hive mind that controls all scorched. When a scorchbeast enters the scene or uses its Irradiate ability, it may spend up to 3 AP to summon 1CD scorched creatures per AP spent (see Scorched template on p.140)."),
              ab("Irradiate", "When threatened, scorchbeasts will fly overhead and mist a single zone with radioactive waste. The affected zone is covered by an obscuring mist and radioactive waste (Fallout: The Roleplaying Game Core Rulebook, p.39) that inflicts 5CD Radiation damage and increases the difficulty of all PER tests to anyone that starts its turn within the zone. The scorchbeast must land before using this ability again."),
              flying("Scorchbeast"), weak("scorchbeast", "head"), big("scorchbeast"),
              ab("Blighted", "Scorchbeasts carry more than just the Scorched Plague; the myriad diseases that incubate inside these creatures make for a deadly cocktail to those unfortunate enough to encounter them. Whenever the scorchbeast hits with an attack, it may spend 2 AP to inflict a \"blight\" on the target. A blighted character generates one fewer AP on any successful skill tests (to a minimum of 0) for the remainder of the scene. Furthermore, a blighted character adds +1 to the difficulty of the END + Survival test taken at the end of the scene to avoid contracting a disease."),
              aggressive("scorchbeast")],
   options=[ab("Scorched Plague", "The Scorched Plague is a deadly disease that causes the skin to peel away and petrify, the eyes and ears to bleed, and ultracite crystals slowly form from the infected body. Eventually, the afflicted lose their faculties and become part of the rudimentary hive mind that connects all scorched. If left untreated for too long, the infected's body becomes completely petrified, and they become one of the statue-like corpses that litter Appalachia. Any creature or NPC can contract the scorch plague from contact with a scorched creature or scorch beast; however, it is the GM's discretion as to whether their players are susceptible. We encourage GMs to discuss with their players when introducing the scorch plague and possibly having PCs become infected and risk their characters becoming mindless scorched if left untreated. If the players agree, we recommend using this as a plot hook to race against the disease to find a cure as the disease slowly overtakes the infected players.")],
   butcher=butch("scorchbeast", 1, "3CD portions of scorchbeast meat; if an effect is rolled, this also yields 1 Uncommon material per Effect."),
   description="Sitting as the apex predator of Appalachia, the scorchbeast is death on wings. The first indicator of their presence is the sound of their colossal wings cutting and beating against the air. These scientific mistakes were created when Enclave scientists accidentally exposed irradiated bats to an experimental mutation serum, and the result was something more powerful than anyone could have expected. Though the Enclave did its best to contain the creatures, some regularly broke confinement, reaching the surface multiple times. It was only when Thomas Eckhart, in an attempt to continue the Great War, released the creatures on the unsuspecting populous to gain access to the few nuclear weapons the United States still had. Little did he know the true terror he unleashed as the Scorched Plague ravaged the country. The scorched beast is undeniably dangerous, whether by claw and fang or by the pestilence it brings.")
