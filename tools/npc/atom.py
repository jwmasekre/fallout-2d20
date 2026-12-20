# Winter of Atom questbook NPCs (sourcebook 5, 0036). Reprints of core blocks
# with no real change (Brahmin, Yao Guai, Machine Gun Turret Mk I) are
# skipped; repeated pages are one entry, with printed variants as options.
from core_creatures import IMM, atk, ab
from core_factions import L, RAIDERS

C = []
def cr(**k): C.append(k)
P = []
def ch(**k): P.append(k)
COA = "Children of Atom"
ARM1 = L((0, 0), (1, 1), (1, 1), (1, 1))
def rad_res(who, n, moderately_high=True):
    how = "moderately high radioactivity" if moderately_high else "moderate radioactivity"
    return ab("Rad Resistant", f"{who} can survive {how} for prolonged periods. They have Radiation DR {n}.")
def let_rip(who, gun, rate, total): return ab("Let Rip", f"Once per combat, {who} may 'let rip' with a volley from their {gun}. This adds the weapon's Fire Rate of {rate} to the weapon's damage for a single attack (for {total}CD total).")
def immune_rad(who): return ab("Immunities", f"{who} is immune to Radiation damage and its effects.")
ROBOT_IMM = ab("Immunities", "The turret is a robot. They are immune to Poison and Radiation damage and their effects. Also, they are immune to all diseases.")
GAMMA = atk("Gamma Gun", "PER", "Energy Weapons", 8, 3, "Radiation", ["Piercing 1", "Stun"], ["Blast", "Inaccurate"], "M", 1)
MACHETE6 = atk("Machete", "STR", "Melee Weapons", 6, 4, "Physical", ["Piercing 1"])
SLEDGE = atk("Heated Super Sledge", "STR", "Melee Weapons", 11, 5, "Energy", ["Piercing 1"], ["Two-Handed"])
MARTYR = ab("Martyr for the Cause", "If an attack targets an ally within Close range, you can spend 1 AP to allow the fanatic to push them out of the way and become the target instead.")
CONCENTRATE = ab("Concentrate Fire", "When the minuteman rifleman makes a ranged attack, they can re-roll up to 2CD of their damage roll.")

ch(name="Wastelander", lvl=2, type=1, keywords=["Human"], xp=17,
   special=[5, 6, 6, 4, 5, 6, 4],
   skills={"barter": 1, "meleeWeapons": 2, "repair": 3, "sneak": 1, "survival": 3, "smallGuns": 1}, tags=[],
   health=8, initiative=12, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARM1,
   attacks=[atk("Machete", "STR", "Melee Weapons", 9, 3, "Physical"),
            atk("Tire Iron", "STR", "Melee Weapons", 7, 3, "Physical", ["Piercing 1"])],
   abilities=[], items=["Tough Clothing", "Machete", "Wealth 1"], description=None)

ch(name="Scavenger", lvl=2, type=1, keywords=["Human"], xp=17,
   special=[6, 6, 6, 4, 4, 6, 4],
   skills={"barter": 1, "meleeWeapons": 1, "repair": 3, "survival": 3, "smallGuns": 1}, tags=[],
   health=8, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARM1,
   attacks=[atk("Pipe Gun", "AGI", "Small Guns", 7, 3, "Physical", qualities=["Close Quarters", "Unreliable"], rng="C", rate=2),
            atk("Serrated Combat Knife", "STR", "Melee Weapons", 7, 4, "Physical", ["Persistent", "Piercing 1"])],
   abilities=[ab("Master Scavenger", "The scavenger gains a bonus d20 when making a Survival or Repair test.")],
   items=["Tough Clothing", "Pipe Gun", "Serrated Combat Knife", "10+5CD .38 Ammo", "Wealth 1"], description=None)

ch(name="Raider", lvl=2, type=1, keywords=["Human"], xp=17, family="Raiders", family_text=RAIDERS,
   special=[6, 5, 6, 4, 5, 6, 4],
   skills={"medicine": 1, "meleeWeapons": 3, "repair": 1, "smallGuns": 3, "sneak": 1, "survival": 1, "unarmed": 1}, tags=[],
   health=8, initiative=11, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARM1,
   attacks=[atk("Pipe Gun", "AGI", "Small Guns", 9, 3, "Physical", qualities=["Close Quarters", "Unreliable"], rng="C", rate=2),
            atk("Tire Iron", "STR", "Melee Weapons", 9, 4, "Physical")],
   abilities=[ab("Let Rip", "Once per combat, the Raider may 'let rip' with a volley from their Pipe Gun, adding the weapon's Fire Rate of 2 to the weapon's damage for a single attack (for 5CD total).")],
   items=["Road Leathers", "Pipe Gun", "Tire Iron", "10+5CD .38 Ammo", "Wealth 1"], description=None)

ch(name="Children of Atom", lvl=6, type=1, keywords=["Human"], xp=45, family=COA,
   special=[5, 5, 6, 8, 5, 5, 4],
   skills={"barter": 1, "energyWeapons": 3, "meleeWeapons": 1, "repair": 1, "sneak": 2, "speech": 3, "survival": 4}, tags=[],
   health=12, initiative=10, defense=1, carry=200, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=2, pois=0, loc=ARM1,
   attacks=[MACHETE6, GAMMA],
   abilities=[rad_res("The Child of Atom", 2, False)],
   options=[ab("Printed variants", "This block is printed several times in the questbook. One copy lists the Gamma Gun attack as \"Tire Iron\"; one says Rad Resistant gives Radiation DR 4; one has HP 10, Initiative 12, an Unarmed Strike (STR + Unarmed, TN 5, 2CD Physical) instead of the Machete, and no machete in its inventory.")],
   items=["Tough Clothing", "Gamma Gun", "Machete", "2d20 Gamma Rounds", "Wealth 1"], description=None)

ch(name="Children of Atom Tinkerer", lvl=7, type=1, keywords=["Human"], xp=52, family=COA,
   special=[4, 6, 6, 5, 8, 6, 4],
   skills={"energyWeapons": 3, "explosives": 4, "pilot": 4, "repair": 3, "science": 4, "speech": 4}, tags=[],
   health=13, initiative=12, defense=1, carry=190, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=4, pois=0, loc=L((2, 2), (1, 1), (1, 1), (1, 1)),
   attacks=[atk("Agitated Recoil Compensated Plasma Gun", "PER", "Energy Weapons", 9, 7, "Physical/Energy", ["Vicious"], rng="C", rate=2)],
   abilities=[rad_res("The Child of Atom", 4),
              ab("Hack Robot", "The tinkerer can use an action to attempt to use a handheld device to take temporary control of a Robot within Short range by making an opposed INT + Science test against it. On a success, the Robot obeys the tinkerer's commands until the device is destroyed or used to hack a different robot. The tinkerer can only control one Robot this way.")],
   items=["Tough Clothing", "Welder's Visor", "Plasma Gun", "10+5CD Plasma Cartridges", "4CD Stimpaks", "Junk (Weird Hacking Device)", "Wealth 2"], description=None)

ch(name="Brother Schumaker", lvl=6, type=2, keywords=["Human"], xp=90, family=COA,
   special=[6, 6, 7, 8, 7, 6, 5],
   skills={"barter": 3, "medicine": 2, "meleeWeapons": 3, "repair": 3, "science": 1, "speech": 5, "survival": 2}, tags=[],
   health=18, initiative=14, defense=1, carry=210, melee_bonus=None, luck=3,
   phys=1, enrg=1, rads=4, pois=0, loc=ARM1,
   attacks=[atk("Surging Staff of Atom", "STR", "Melee Weapons", 6, 8, "Physical/Energy", ["Piercing 1"], ["Parry", "Two-Handed"])],
   abilities=[rad_res("The Child of Atom", 4),
              ab("Negotiator", "When Brother Schumaker makes an opposed test with Speech, the first additional d20 he buys costs 0AP.")],
   items=["Tough Clothing", "Staff of Atom", "Wealth 1"], description=None)

FANATIC = dict(lvl=9, type=4, keywords=["Human"], xp=22, family=COA,
   special=[7, 6, 6, 5, 5, 7, 4],
   skills={"athletics": 2, "meleeWeapons": 4, "smallGuns": 4, "sneak": 4, "speech": 2, "survival": 2}, tags=[],
   health=1, initiative=13, defense=1, carry=220, melee_bonus=1,
   phys=3, enrg=4, rads=IMM, pois=0, description=None)
ch(name="Children of Atom Fanatic (Shotgun)", luck=3, **FANATIC,
   attacks=[atk("Combat Shotgun", "AGI", "Small Guns", 11, 5, "Physical", ["Spread"], ["Inaccurate", "Two-Handed"], "C"), SLEDGE],
   abilities=[immune_rad("The fanatic"), MARTYR],
   items=["Cage Armor", "Heated Super Sledge", "Combat Shotgun", "5CD shotgun ammo"])
ch(name="Children of Atom Fanatic (Grappling Gun)", luck=None, **FANATIC,
   attacks=[atk("Grappling Gun", "AGI", "Small Guns", 11, 5, "Physical", ["Piercing 1"], ["Inaccurate", "Unreliable"], "M"),
            atk("Bolt-Action Pipe Rifle", "AGI", "Small Guns", 11, 5, "Physical", ["Piercing 1"], ["Two-Handed"], "M"), SLEDGE],
   abilities=[immune_rad("The fanatic"),
              ab("Grappling Gun Special", "When the fanatic hits a creature with their grappling gun, the creature must succeed on a STR + Athletics test with a difficulty of 2 or become grappled. The fanatic can use a minor action to pull the target prone and move them one zone closer. A harpooned creature can free themselves of the grapple with a minor action."),
              MARTYR],
   items=["Cage Armor", "Heated Super Sledge", "Grappling Gun", "Bolt-Action Pipe Rifle", "5CD grappling rounds", "5CD .308 ammo"])

ch(name="Minuteman Rifleman", lvl=8, type=1, keywords=["Human"], xp=60, family="Minutemen",
   special=[6, 7, 6, 6, 5, 5, 4],
   skills={"athletics": 1, "energyWeapons": 5, "medicine": 1, "meleeWeapons": 2, "repair": 2, "sneak": 1, "speech": 1, "survival": 4}, tags=[],
   health=14, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=2, rads=0, pois=0, loc=L((0, 0), (1, 2), (1, 2), (1, 2)),
   attacks=[atk("Recon Three-Crank Laser Musket", "PER", "Energy Weapons", 12, 6, "Energy", ["Piercing 1"], ["Two-Handed", "Accurate", "Recon"], "M"),
            atk("Serrated Combat Knife", "STR", "Melee Weapons", 8, 4, "Physical", ["Piercing 1", "Persistent"])],
   abilities=[CONCENTRATE],
   options=[ab("Printed variant", "A second copy (headed \"Minuteman Rioweman\") has Energy Weapons 4 and Unarmed 1, and attacks with an Unarmed Strike (STR + Unarmed, TN 7, 2CD Physical) and the Recon Three-Crank Laser Musket at TN 11 instead of the knife.")],
   items=["Leather Chest Piece", "Leather Leg x2", "Leather Arm x2", "Recon Three-Crank Laser Musket", "Serrated Combat Knife", "2d20 Fusion Cells", "2CD Stimpaks", "Wealth 2"], description=None)

ch(name="Dr. Yarrow", lvl=8, type=3, keywords=["Human"], xp=222,
   special=[5, 10, 6, 7, 10, 9, 6],
   skills={"medicine": 6, "repair": 2, "science": 6, "smallGuns": 4, "sneak": 3, "speech": 1, "survival": 4}, tags=[],
   health=26, initiative=23, defense=2, carry=200, melee_bonus=None, luck=6,
   phys=0, enrg=0, rads=0, pois=0,
   attacks=[atk("Recon Recoil Compensated Syringer", "AGI", "Small Guns", 13, 5, "Physical", qualities=["Two-Handed", "Accurate", "Recon"], rng="M", rate=1)],
   abilities=[ab("Syringer Surgeon", "Dr. Yarrow deals an additional 2CD damage with his Syringer (included). Once per combat, he may re-roll any number of CD after hitting a target with his Syringer."),
              ab("Syringe Ammo", "When Dr. Yarrow attacks with their Syringer, he may choose to use Berserk, Endangerol, Lock Joint, or Yellow Belly ammo. Yarrow can only use Berserk ammo once per combat."),
              ab("Berserk", "When an Effect is rolled, the target frenzies, attacking the nearest living creature (friend or foe) until the end of combat."),
              ab("Endangerol", "When an Effect is rolled, the target's Physical DR is reduced by 2 until the end of combat."),
              ab("Lock Joint", "When an Effect is rolled, add the Stun Effect."),
              ab("Yellow Bellow", "The target must use at least one action each turn to move away from all enemies by the most direct route. This lasts for a number of rounds equal to the Effects rolled."),
              ab("Lab Coat", "Each scene, Dr. Yarrow can re-roll a single d20 on an INT test.")],
   items=["Lab Coat", "Recon Recoil Compensated Syringer", "8+4CD Syringer Ammo (a mix of Endangerol, Lock Joint, and Yellow Belly)", "Wealth 2"], description=None)

ch(name="Brother Scrapjaw", lvl=8, type=2, keywords=["Human"], xp=120, family=COA,
   special=[9, 8, 8, 5, 5, 7, 4],
   skills={"athletics": 4, "energyWeapons": 4, "meleeWeapons": 5, "survival": 2, "throwing": 4}, tags=[],
   health=20, initiative=17, defense=1, carry=230, melee_bonus=2, luck=2,
   phys=5, enrg=5, rads=5, pois=0,
   attacks=[atk("Agitated Recoil Compensated Plasma Gun", "PER", "Energy Weapons", 12, 7, "Physical/Energy", ["Vicious"], ["Close Quarters", "Two-Handed"], "C", 2),
            atk("Curved Ripper", "STR", "Melee Weapons", 14, 7, "Physical", ["Piercing 1", "Vicious"], note="you can spend 2 AP to disarm the target, knocking one held weapon away")],
   abilities=[ab("Rad Resistant", "Brother Scrapjaw can survive moderately high radioactivity for prolonged periods. He has Radiation DR 5."),
              ab("Shock Trooper", "Brother Scrapjaw gains the Close Quarters quality with all ranged weapons and the Piercing effect with all melee weapons.")],
   items=["Reinforced Heavy Combat Armor (Helmet, Chest Piece, 2x Leg, 2x Arm)", "Curved Ripper", "Agitated Recoil Compensated Plasma Rifles", "10+5CD Plasma Cartridges", "2+1CD Flashbang Grenades", "Wealth 1"], description=None)

ch(name="Regina", lvl=6, type=1, keywords=["Human"], xp=45,
   special=[6, 6, 6, 5, 5, 6, 4],
   skills={"athletics": 1, "barter": 2, "medicine": 1, "smallGuns": 4, "sneak": 1, "speech": 1, "survival": 4, "unarmed": 1}, tags=[],
   health=12, initiative=12, defense=1, carry=210, melee_bonus=None, luck=None,
   phys=1, enrg=1, rads=0, pois=0, loc=ARM1,
   attacks=[atk("Unarmed Strike", "STR", "Unarmed", 5, 3, "Physical"),
            atk("Combat Rifle", "AGI", "Small Guns", 10, 5, "Physical", qualities=["Two-Handed"], rng="M", rate=2)],
   abilities=[ab("Deadshot", "Once per combat, Regina can increase the difficulty of a ranged attack by 1. If she hits, she doubles the number of CD rolled to determine damage."),
              let_rip("Regina", "Combat Rifle", 2, 7)],
   items=["Road Leathers", "Combat Rifle", "9+4CD .45 rounds", "Wealth 2"], description=None)

# --- creatures ------------------------------------------------------------
cr(name="Eliza's Dragon", lvl=10, type=2, keywords=["Robot"], xp=148,
   body=9, mind=6, melee=3, guns=3, other=3, health=38, initiative=15, defense=1,
   phys=4, enrg=2, rads=IMM, pois=IMM,
   attacks=[atk("Dragon's Flame", "Body", "Guns", 12, 7, "Energy", ["Burst"], rng="C"),
            atk("Buzzsaw Launcher", "Body", "Guns", 12, 6, "Physical", ["Piercing 1", "Vicious"], rng="M"),
            atk("Ramming Maw", "Body", "Melee", 12, 4, "Physical", note="the target is knocked prone. If this attack hits a prone target, add 4CD damage and the Vicious effect")],
   abilities=[ROBOT_IMM,
              ab("Juggernaut", "The first time each round that Eliza's Dragon misses with an attack, it immediately makes a different attack as a free action without increasing the test's difficulty. Additionally, it only suffers a Critical Hit if an attack inflicts 7+ damage (after damage resistance) in a single hit, rather than the usual 5+."),
              ab("Unleash the Dragon", "Once per scene, Eliza's Dragon can use a major action to attack with its Dragon's Flame, Buzzsaw Launcher, and Ramming Maw without spending AP or increasing the difficulty of each attack test.")],
   salvage="Scavengers can salvage from a destroyed Eliza's Dragon by making an INT + Science test with a difficulty of 2. A success yields 4d20 flamer fuel, 4CD units of Uncommon material with +1CD per AP spent, and each Effect yields 1 Uncommon Material.",
   description=None)

cr(name="Young Gigapede", lvl=12, keywords=["Mutated", "Centipede"], xp=88,
   body=9, mind=5, melee=3, guns=None, other=3, health=21, initiative=14, defense=1,
   phys=3, enrg=1, rads=IMM, pois=IMM,
   attacks=[atk("Pincers", "Body", "Melee", 12, 5, "Physical", ["Vicious"]),
            atk("Caustic Radio-Spittle", "Body", "Other", 12, 4, "Poison", ["Radioactive", "Burst"], rng="M")],
   abilities=[ab("Immunities", "The young gigapede is immune to Radiation and Poison damage and their effects."),
              ab("Burrow", "The young gigapede can tunnel under the ground to strike at attackers. Burrowing into the ground takes a major action, and while burrowing, the gigapede is not visible and cannot be targeted by attacks. It burrows two zones as a major action, moving underneath existing zones. Emerging from its burrow requires a minor action; when it does so, the gigapede inflicts +2CD on all attacks until the end of its turn."),
              ab("Weak Spot", "If an attacker chooses to target the young gigapede's head, it ignores its Physical DR.")],
   butcher="Butchering the young gigapede's corpse requires an END + Survival test with a difficulty of 1. A success yields 2CD portions of gigapede meat (comparable to radscorpion meat). If the test results in at least one Effect, butchery also produces 2CD Rare Materials.",
   description=None)

cr(name="Mutated Mariner", lvl=10, rank="Minion Character", keywords=["Mutated", "Human"], xp=25,
   body=8, mind=5, melee=3, guns=3, other=1, health=1, initiative=13, defense=1,
   phys=1, enrg=1, rads=1, pois=IMM, dr_note="Energy DR: 1 (Arms, Legs, Torso), 0 (Head).",
   attacks=[atk("Bolt-Action Pipe Rifle", "Body", "Guns", 11, 5, "Physical", ["Piercing 1"], ["Two-Handed"], "M"),
            atk("Starving Bite", "Body", "Melee", 11, 5, "Physical", note="the target suffers 1 point of Fatigue")],
   abilities=[ab("Flesh Fruit Metabolism", "When a group of mutated mariners enters the scene, generate 2 AP for the GM's pool."),
              ab("Blow a Steam Pipe", "While inside the USS Germination, the mariner can spend an action to crack a pipe, filling an area within Close range with hot steam. Increase the difficulty of all PER and AGI tests in the area by 1 until the start of their next turn.")],
   items=["Heavy Coat", "Hood", "Pipe Bolt-Action Rifle", "5CD .308 ammo"], description=None)
