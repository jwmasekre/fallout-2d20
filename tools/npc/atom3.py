# Winter of Atom questbook NPCs, part 3 (sourcebook 5, 0038). The Children of
# Atom Protectron and Sentry Bot pages repeat 0037.
from core_creatures import IMM, atk, ab
from core_factions import L
from atom2 import COA, MONSTROUS, imm_both

C = []
def cr(**k): C.append(k)
P = []
def ch(**k): P.append(k)

cr(name="Deathskull Radscorpion", lvl=26, type=3, keywords=["Mutated", "Arachnid"], xp=558,
   body=12, mind=12, melee=4, guns=None, other=3, health=144, initiative=24, defense=1,
   phys=8, enrg=6, rads=IMM, pois=IMM,
   attacks=[atk("Claw", "Body", "Melee", 16, 12, "Physical", ["Piercing 1", "Vicious"]),
            atk("Sting", "Body", "Melee", 16, 9, "Poison", ["Persistent"], ["Debilitating"])],
   abilities=[imm_both("The radscorpion"), MONSTROUS("the radscorpion"),
              ab("Burrow", "The deathskull radscorpion can tunnel under the ground to strike at attackers. Burrowing into the ground requires a major action. While burrowing, the radscorpion is not visible and cannot be targeted by attacks. It burrows two zones as a major action, moving underneath existing zones. Emerging from its burrow requires a minor action; when it does so, the radscorpion inflicts +2CD on all attacks until the end of its turn."),
              ab("Vice Grip", "Whenever the radscorpion inflicts a critical hit with its claw attack, its target becomes grappled and cannot move until they escape. The radscorpion can move or burrow while grappling, taking the target with them. A creature can break the grapple by making a STR + Athletics test with a difficulty of 3 while within Reach—or by inflicting a critical hit on the radscorpion."),
              ab("Weak Spot", "Attacks that choose to target the radscorpion's head ignore its Physical and Energy DR.")],
   butcher="Butchering the radscorpion's corpse requires an END + Survival test with a difficulty of 1. A success yields 1CD portions of radscorpion meat. If the test results in at least one Effect, butchery also produces 2CD Rare Materials and a radscorpion egg.",
   description=None)

ch(name="Children of Atom Berserker", lvl=14, type=1, keywords=["Human"], xp=102, family=COA,
   special=[8, 5, 7, 5, 5, 7, 5],
   skills={"athletics": 3, "meleeWeapons": 5, "repair": 1, "smallGuns": 6, "sneak": 2, "speech": 2, "survival": 4}, tags=[],
   health=21, initiative=12, defense=1, carry=230, melee_bonus=1, luck=None,
   phys=3, enrg=4, rads=5, pois=0,
   attacks=[atk("Improved Combat Shotgun", "AGI", "Small Guns", 13, 7, "Physical", ["Spread", "Vicious"], ["Inaccurate", "Two-Handed"], "C", 2),
            atk("Heated Super Sledge", "STR", "Melee Weapons", 13, 8, "Energy", ["Piercing 1"], ["Two-Handed"])],
   abilities=[ab("Rad Resistant", "The berserker can survive moderately high radioactivity for prolonged periods. They have Radiation DR 5."),
              ab("Let Rip", "Once per combat, the berserker may 'let rip' with a volley from their Improved Combat Shotgun. This adds the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 9CD total)."),
              ab("Atomic Rage", "While the berserker has less than 5 HP remaining, they gain +3 to all DR, and their attacks deal +3CD damage.")],
   items=["Cage Armor", "Improved Combat Shotgun (7CD damage)", "2d20 Shotgun Shells", "Wealth 3"], description=None)

ch(name="The Last Son of Atom", lvl=17, type=3, keywords=["Human"], xp=369, family=COA,
   special=[5, 10, 7, 10, 10, 8, 8], special_note="STR 11 in power armor",
   skills={"barter": 2, "energyWeapons": 4, "medicine": 4, "meleeWeapons": 3, "pilot": 1, "repair": 3, "science": 6, "smallGuns": 1, "speech": 6, "survival": 2, "unarmed": 3}, tags=[],
   health=40, health_note="Power armor: 14 Head, 14 Arms, 14 Legs, 27 Torso", initiative=22, defense=1, carry=260, melee_bonus=3, luck=8,
   phys=11, enrg=9, rads=IMM, pois=IMM, loc=L((9, 8), (11, 9), (8, 7), (8, 7)),
   attacks=[atk("Sharpshooter's Electrified Improved Gamma Gun", "PER", "Energy Weapons", 14, 9, "Energy", ["Piercing 2", "Radioactive", "Stun", "Burst"], rng="M"),
            atk("Biomechanical Bladed Tendrils", "STR", "Melee Weapons", 14, 10, "Physical", ["Piercing 1", "Vicious", "Breaking"], ["Parry"])],
   abilities=[imm_both("The Last Son"),
              ab("Nucleus of the Atom", "The Last Son is augmented by powerful chems and the crystalline device embedded in his chest plate. He reduces the difficulty of PER, INT, and CHA tests by 2 (minimum of 0). Extra actions cost 1 less AP for him—and whenever he spends AP to buy a d20, the first one is free."),
              ab("Atomic Bonds", "Whenever an ally assists the Last Son, their first success generates an additional success."),
              ab("AT-0M Power Armor", "The Last Son of Atom wears custom AT-0M Power Armor. See Fallout: The Roleplaying Game Core Rulebook, p.137 for details on Power Armor. The armor allows him to automatically detect non-robot creatures within Long range and have a vague sense of their actions, physical health, and emotional state.")],
   items=["Power Armor Frame", "Fusion Core", "Full Suit of AT-0M Power Armor installed with Biomechanical Bladed Tendrils mod", "Sharpshooter's Electrified Improved Gamma Gun", "5+5CD Gamma Rounds", "Wealth 5"], description=None)
