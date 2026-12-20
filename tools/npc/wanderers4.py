# Wanderer's Guide part 4 (sourcebook 4, 0035): Caesar's Legion and raiders.
from core_creatures import atk, ab
from core_factions import L, RAIDERS

P = []
def ch(**k): P.append(k)
LG = "Caesar's Legion"
def unarmed(tn, dmg, eff=()): return atk("Unarmed Strike", "STR", "Unarmed", tn, dmg, "Physical", list(eff))
def javelin(tn): return atk("Javelin", "AGI", "Throwing", tn, 4, "Physical", ["Piercing 1"], ["Suppressed", "Thrown"], "M")
def pistol9(tn): return atk("9mm Pistol", "AGI", "Small Guns", tn, 3, "Physical", qualities=["Close Quarters", "Concealed", "Reliable"], rng="C", rate=2)
def tactics(who): return ab("Forgotten Tactics", f"Caesar studied the ancient and forgotten arts of war and taught those he deems useful to his Legion. Once per combat, at the start of their turn, {who} may spend 1 AP to attack with a Javelin as a minor action.")
def for_legion(who, rng): return ab("For the Legion", f"Military order is beaten into every member of the Legion. As a major action, {who} may order any lower-level member of the Legion within {rng} range to immediately take a major action.")
def shadowed(who): return ab("Shadowed", f"A trapper's clothing blends in with the surrounding area and makes them harder to spot, {who} may re-roll 1d20 on any Sneak test they attempt while in dim light or darkness.")

ch(name="Recruit Legionary", lvl=6, type=1, keywords=["Human"], xp=45, family=LG,
   special=[7, 6, 7, 4, 4, 6, 4],
   skills={"athletics": 3, "meleeWeapons": 4, "smallGuns": 2, "throwing": 3, "unarmed": 2},
   tags=["Melee Weapons", "Throwing"],
   health=13, initiative=12, defense=1, carry=220, melee_bonus=1, luck=None,
   phys=2, enrg=2, rads=0, pois=0, loc=L((2, 1), (2, 2), (0, 0), (0, 0)),
   attacks=[unarmed(9, 3), javelin(9), atk("Machete", "STR", "Melee Weapons", 11, 3, "Physical", ["Piercing 1"])],
   abilities=[tactics("the legionary"),
              ab("The Price of Disobedience", "Even the lowliest recruit has been indoctrinated into the Legion. The only choice left to them: when and where they will die for Caesar. Unless no higher-ranking members of the Legion remain in a scene, the recruit legionary will not run and cannot be persuaded, as they know the price of disobedience.")],
   items=["Legionary Recruit Chest Armor", "Legionary Recruit Helmet", "Javelin", "Machete", "Wealth 1"],
   description="The lowest recruit of the Legion, some assimilated from conquered tribes, some born and raised into slavery within the Legion. All loyal to Caesar above all. These recruits were raised to be legionaries and are well-trained and disciplined. The weak do not survive long enough to earn their legion armor.")

ch(name="Veteran Legionary", lvl=8, type=1, keywords=["Human"], xp=60, family=LG,
   special=[7, 6, 7, 4, 4, 7, 4],
   skills={"athletics": 3, "meleeWeapons": 4, "smallGuns": 2, "throwing": 4, "unarmed": 3},
   tags=["Melee Weapons", "Throwing"],
   health=15, initiative=13, defense=1, carry=220, melee_bonus=1, luck=None,
   phys=4, enrg=3, rads=0, pois=0, loc=L((3, 2), (4, 3), (2, 1), (3, 2)),
   attacks=[atk("Power Fist", "STR", "Unarmed", 10, 5, "Physical", ["Stun"]), javelin(11),
            atk("Assault Rifle", "AGI", "Small Guns", 9, 5, "Physical", ["Burst"], rng="M", rate=2)],
   abilities=[tactics("the legionary"),
              ab("Let Rip", "Once per combat, the veteran legionary may 'let rip' with a volley from their Assault Rifle. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 7CD total)."),
              for_legion("the veteran legionary", "Close")],
   items=["Full Set of Legionary Armor", "Javelin", "Power Fist", "Assault Rifle", "8 + 4CD 5.56 ammo", "Wealth 2"],
   description="Veterans of Caesar's campaign, these soldiers make up the bulk of the Legion. They are well-trained and equipped with the ruthless efficiency only battlefield experience can bring—they are truly a force to be reckoned with.")

ch(name="Centurion", lvl=10, type=2, keywords=["Human"], xp=148, family=LG,
   special=[8, 6, 7, 6, 6, 8, 6],
   skills={"athletics": 4, "meleeWeapons": 5, "smallGuns": 4, "throwing": 5, "unarmed": 4},
   tags=["Melee Weapons", "Small Guns", "Throwing"],
   health=23, initiative=16, defense=1, carry=230, melee_bonus=1, luck=3,
   phys=5, enrg=4, rads=0, pois=0, loc=L((5, 4), (5, 4), (4, 2), (4, 3)),
   attacks=[unarmed(12, 3), javelin(11),
            atk("Thermic Lance", "STR", "Melee Weapons", 13, 7, "Energy", ["Piercing 1", "Stun"], ["Recoil (7)", "Parry", "Two-Handed"]),
            atk("Anti-Material Rifle", "AGI", "Small Guns", 12, 8, "Physical", ["Vicious"], ["Two-Handed", "Reliable", "Recoil (8)"], "L", 0)],
   abilities=[ab("Fanatical Loyalty", "Centurions are fanatically loyal to Caesar and his ideals, they cannot be persuaded or reasoned with by anyone the Legion regards as \"in Damnatio Memoria\""),
              tactics("a centurion"), for_legion("the centurion", "Medium")],
   options=[ab("Thermic Lance", "Melee Weapon, 6CD, Piercing 1, Stun, Energy damage, Recoil (7), Parry, Two-Handed, weight 20, cost 150, rarity 4 (the Wanderer's Guide profile; the centurion's attack adds its melee bonus).")],
   items=["Full set of Legionary Centurion Amor", "Thermic Lance", "Javelin", "Anti-Material Rifle", "4 + 2CD .50 Ammo", "Wealth 2"],
   description="In command of 80 legionaries, the centurions are fanatically loyal to Caesar, ensuring that they, and all their men, carry out Caesar's commands or die trying. Centurions are easily identifiable by their armor and plumed helms, each adorned with trophies taken on the battlefield. It is not unusual to see centurions sporting Power Armor pieces or super mutant armor. The feat of defeating these foes hammered home by the fact that no legionary wears a Power Armor frame and must support these armor pieces with their strength alone.")

ch(name="Legate Lanius", lvl=15, type=3, keywords=["Human"], xp=327, family=LG,
   special=[10, 7, 9, 8, 7, 8, 8],
   skills={"athletics": 5, "meleeWeapons": 5, "smallGuns": 5, "speech": 4, "survival": 2, "throwing": 5, "unarmed": 4},
   tags=["Melee Weapons", "Small Guns", "Throwing"],
   health=40, initiative=19, defense=1, carry=250, melee_bonus=2, luck=8,
   phys=5, enrg=5, rads=3, pois=0, loc=L((5, 5, 3), (5, 4, 0), (4, 2, 0), (4, 3, 0)),
   dr_note="Poison DR 3 on the Head only.",
   attacks=[atk("Blade of the East", "STR", "Melee Weapons", 15, 10, "Physical", ["Piercing 1"], ["Recoil (7)", "Two-Handed"]),
            pistol9(13), javelin(13)],
   abilities=[ab("By Any Means", "Legate Lanius is fanatically loyal to Caesar and Caesar alone, he cannot be persuaded or reasoned with."),
              ab("Forgotten Tactics", "Caesar studied the ancient and forgotten arts of war and taught those he deems useful to his Legion. Once per combat, at the start of their turn Legate Lanius may make a Javelin attack without expending an action."),
              ab("For Caesar", "Legate Lanius Is feared by every member of the Legion, bar Caesar himself. As a minor action, Legate Lanius may order any lower-level member of the Legion within Medium range to immediately take a major action."),
              ab("Let Rip", "Legate Lanius may 'let rip' with a volley from his 9mm Pistol. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 5CD total)."),
              ab("Rage Heal", "Legate Lanius is driven by fury and adrenaline and needs to be put down quickly or it'll quickly shake off any damage it suffers. He heals 3 HP at the start of each of his turns. When Legate Lanius mutates, he immediately heals his health points back to his maximum HP.")],
   items=["Blade of the East (Mighty)", "Legatus Helmet", "Legionary Centurion Armor Chest, Legs and Arms", "9mm Pistol", "10+ 5CD 9mm ammo", "Wealth 3"],
   description="More myth than man, Legate Lanius is Caesar's second in command and heir apparent after the fall of Joshua Graham, Malpais Legate. The stories surrounding Legate Lanius are many and varied, ranging from him having been raised a slave and working his way through the ranks to Legate on pure bloodlust and ferocity, to how he killed his tribe's elders when they dared to surrender to Caesar rather than fight to the last. Whichever story you believe, there is no denying that he is a bloodthirsty and cruel leader who will stop at nothing to achieve victory. Lanius and Caesar weaponize Lanius' life as a myth to achieve their goals.")

ch(name="Caesar", lvl=20, type=3, keywords=["Human"], xp=432, family=LG,
   special=[8, 8, 8, 10, 10, 7, 8],
   skills={"athletics": 4, "barter": 5, "meleeWeapons": 4, "science": 5, "smallGuns": 5, "speech": 5, "survival": 5, "unarmed": 5},
   tags=["Science", "Speech", "Survival", "Unarmed"],
   health=44, initiative=19, defense=1, carry=230, melee_bonus=1, luck=8,
   phys=2, enrg=2, rads=0, pois=0, loc=L((0, 0), (2, 2), (2, 2), (2, 2)),
   attacks=[atk("Displacer Glove", "STR", "Unarmed", 13, 7, "Physical", ["Stun", "Piercing 1"]), pistol9(12)],
   abilities=[ab("Render unto Caesar", "Caesar is a ruthless and, in his own way, persuasive leader. He generates one success for any Barter or Speech test."),
              ab("For Caesar", "Caesar Is loved and feared by every member of his Legion. As a minor action, Caesar may order any lower-level member of the Legion within Long range to immediately take a major action."),
              ab("Let Rip", "Caesar may 'let rip' with a volley from their 9mm Pistol. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 5CD total)."),
              ab("Tyrant", "Caesar utterly dominates any member of his Legion. Caesar is accompanied by three Centurions who act as his honor guard. When Caeser mutates, three additional Centurions enter the scene, rushing to their leader's aid.")],
   items=["Caesar's Outfit", "Dispatcher Glove", "9mm Pistol", "10+ 5CD 9mm ammo", "Wealth 3"],
   description="Born Edward Sallow, a citizen of the New California Republic (NCR) and member of the Followers of the Apocalypse. Edward learned much about the pre-War world from his time in the libraries of the Followers. It wasn't until after being captured by the Blackfoot tribe and seeing their primitive ways of making war that Edward realized the use of his knowledge. Unwilling to leave his companion, Joshua Graham's in the hands of these soon-to-be conquered savages, Edward taught them the ways of total war. Gaining victory with his tactics, the Blackfoots soon regarded him as their leader. Taking the name of 'Caesar' for himself, he reshaped the tribes under his command into his new Legion, modeled on the ancient Roman army. Following his namesake's conquest of Gaul, he began his campaign to bring Pax Romana to the post-apocalyptic world. Absorbing any defeated tribe he deemed of worth, Caesar soon stood at the head of a vast nomadic army until he reached his Rubicon—the Colorado River. The Legion's first foray across the Hoover Dam ended in defeat and retreat. Caesar's second, Graham, now Malpais Legate, was set aflame and cast himself into the Grand Canyon for his failure. Caesar amassed his forces on the eastern side of Hoover Dam, planned to defeat the NCR, and hoped to establish his new empire with New Vegas as his New Rome.")

RD = "Raiders"
ch(name="Forged", lvl=8, type=1, keywords=["Human", "Raider"], xp=60, family=RD, family_text=RAIDERS,
   special=[7, 6, 7, 4, 5, 6, 4],
   skills={"athletics": 2, "bigGuns": 3, "energyWeapons": 4, "medicine": 1, "meleeWeapons": 3, "sneak": 1, "speech": 1, "survival": 3, "throwing": 1},
   tags=["Energy Weapons", "Melee Weapons", "Survival"],
   health=15, initiative=12, defense=1, carry=220, melee_bonus=1, luck=None,
   phys=2, enrg=2, rads=0, pois=0,
   attacks=[atk("Laser Pistol", "PER", "Energy Weapons", 10, 4, "Energy", ["Piercing 1"], ["Close Quarters"], "C", 2),
            atk("Flamer", "END", "Big Guns", 10, 3, "Energy", ["Burst", "Persistent", "Spread"], ["Debilitating", "Inaccurate", "Two-Handed"], "C", 4),
            atk("Sledgehammer", "STR", "Melee Weapons", 10, 6, "Physical")],
   abilities=[ab("Forged in Fire", "The Forged had to go through grueling trials to make it into the gang and knows death is the only way out. The Forged gains 1 extra tag skill and cannot be persuaded to act against the gang's interest."),
              ab("Let Rip", "Once per combat, the Forged may 'let rip' with a volley from their Laser Pistol or Flamer. This adds the weapon's Fire Rate of 2 or 4 to the weapon's damage for a single attack (for a total of 6CD for the laser pistol, or 7CD for the flamer). The Flamer may additionally use the Burst quality 'for free' without spending additional ammunition.")],
   options=[ab("Forged Equipment Rank Up", "As a Forged member climbs the hierarchy of the gang, some gain access to better equipment and special privileges. When creating a Notable Forged NPC, they gain Cage Armor and a Super Sledge as equipment along with an upgrade to their Laser Pistol or Flamer.")],
   items=["Spike Armor", "Sledgehammer", "Flamer or Laser Pistol", "Wealth 1"],
   description="Few in the Commonwealth are sturdy enough to make it past the punishing trials required to be a Forged member, but these raiders managed it. Whether these raiders joined upon hearing of the gang's victory over the Gunners or were members from long before, they emerge sturdy and reliable. Whatever the circumstances or recruitment, they all live according to the tenants set out by Slag. Whether they believe them or not is irrelevant, as they know death is the only thing provided to nonbelievers.")

ch(name="Slag", lvl=11, type=3, keywords=["Human", "Raider"], xp=243, family=RD, family_text=RAIDERS,
   special=[11, 9, 9, 8, 7, 8, 6],
   skills={"athletics": 2, "bigGuns": 2, "energyWeapons": 4, "meleeWeapons": 4, "pilot": 1, "repair": 1, "speech": 5, "survival": 5, "throwing": 2},
   tags=["Energy Weapons", "Melee Weapons", "Speech", "Survival"],
   health=32, health_note="Power armor: 14 Torso, 7 Arms, 7 Legs", initiative=21, defense=1, carry=260, melee_bonus=3, luck=6,
   phys=8, enrg=7, rads=9, pois=0, loc=L((0, 0, 0), (8, 7, 9), (4, 3, 7), (4, 3, 7)),
   attacks=[atk("Shishkebab", "STR", "Melee Weapons", 15, 5, "Energy", ["Piercing 1"], ["Parry"]),
            atk("Laser Pistol", "PER", "Energy Weapons", 13, 4, "Energy", ["Piercing 1", "Vicious"], rng="C", rate=2),
            atk("Frag Grenade", "AGI", "Throwing", 10, 6, "Physical", qualities=["Blast", "Thrown"], rng="M")],
   abilities=[ab("Power Armor", "Slag wears enhanced Power Armor. He uses the armor's STR of 11 instead of his own. He is immune to damage from falling and inflicts 3CD damage to all creatures within reach of their landing. He can breathe underwater and in toxic environments."),
              ab("Let Rip", "Once per combat, Slag may 'let rip' with a volley from his Laser Pistol. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 6CD total)."),
              ab("Action Packed", "Slag is driven and motivated and takes matters into their own hands. They begin each scene with a personal pool of 4 AP points, which he may spend instead of drawing from other scores."),
              ab("Fanatic", "Slag is a man of conviction and passion, and he is also persuasive and intimating. As a minor action, Slag may spend 2 AP and perform an opposed Speech test against an enemy that can hear him. If Slag succeeds the target must move away from him on their next turn.")],
   items=["Power Armor Frame", "Raider Power Armor Arms", "Raider Power Armor Legs", "T-45 Chest Piece", "Shishkebab", "Frag Grenade x2", "Wealth 2"],
   description="Leader of the Forged, Slag is a fanatic. A trait he has fostered and harbored in his gang, spreading his worship of fire and iron. He leads his gang fiercely, overseeing the trials required for membership and dolling out punishments to those he deems weak amongst his ranks. He aims to hone the gang like a finely edged sword and smelt down any imperfections, feeding them to the flames of his forge.")

TRAP_DR = L((0, 0, 1), (2, 2, 1), (2, 2, 1), (2, 2, 1))
ch(name="Trapper", lvl=3, type=1, keywords=["Human", "Raider"], xp=24, family=RD, family_text=RAIDERS,
   special=[6, 5, 6, 4, 5, 7, 4],
   skills={"athletics": 1, "lockpick": 1, "medicine": 1, "meleeWeapons": 1, "smallGuns": 2, "sneak": 2, "survival": 2, "throwing": 1, "unarmed": 1},
   tags=["Small Guns", "Sneak"],
   health=9, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=2, enrg=2, rads=1, pois=0, loc=TRAP_DR,
   attacks=[atk("Unarmed", "STR", "Unarmed", 7, 2, "Physical"),
            atk("Hunting Rifle", "AGI", "Small Guns", 9, 6, "Physical", ["Piercing 1"], ["Two-Handed"], "M", 0)],
   abilities=[shadowed("the trapper")],
   items=["Hunting Rifle", "Hunter's Pelt Outfit", "Hunters Hood", "Wealth 1"],
   description="Constantly exposed to low-level radiation, a Trapper's mind slowly dwindles, their thoughts addled by the now ever-present fog. Violent and aggressive, they now attack anything on sight, standing in stark contrast to their past, where slowly stalking animals for their rare coats was the norm. Though their armor is more suited to fighting beasts and birds, they carry powerful hunting rifles to ensure their target goes down quickly. Though they prefer their stalking clothes, some trappers opt for leather or simple metal armor for increased defense, sacrificing stealth for durability.")

ch(name="Stalking Trapper", lvl=7, type=1, keywords=["Human", "Raider"], xp=52, family=RD, family_text=RAIDERS,
   special=[6, 6, 6, 4, 5, 8, 4],
   skills={"athletics": 1, "bigGuns": 1, "lockpick": 1, "medicine": 1, "meleeWeapons": 1, "smallGuns": 4, "sneak": 3, "survival": 2, "throwing": 1, "unarmed": 1},
   tags=["Small Guns", "Sneak"],
   health=13, initiative=14, defense=1, carry=210, melee_bonus=0, luck=0,
   phys=2, enrg=2, rads=1, pois=0, loc=TRAP_DR,
   attacks=[atk("Unarmed", "STR", "Unarmed", 7, 2, "Physical"),
            atk("Lever Action Rifle", "AGI", "Small Guns", 12, 7, "Physical", ["Piercing 1"], ["Two-Handed"], "M", 0),
            atk("Harpoon Gun", "END", "Big Guns", 7, 12, "Physical", ["Piercing 1"], ["Debilitating", "Inaccurate", "Two-Handed"], "M", 0)],
   abilities=[shadowed("the stalking trapper")],
   items=["Harpoon Gun or Lever Action Rifle", "Hunter's Pelt Outfit", "Hunters Hood", "Wealth 1"],
   description="These trappers carry powerful weapons and wield them with mixed proficiency. Some carry harpoon guns, colossal weapons once affixed to ships for hunting large fish. By modifying their cases, they allow them to be carried with two hands, and though this has led to some loss in strength, they are still devastating. Other trappers carry lever action rifles, accurate and reliable; they are the perfect weapon for a hunter.")
