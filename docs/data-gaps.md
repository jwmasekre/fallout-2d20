# Database gaps (audit of 2026-12-19)

Audit of the reference data after all migrations through 0017, run on a copy of the database. Foreign keys all check out; these are content problems. IDs are as of that copy.

## A. Wrong or missing links (fixable from the data itself) - fixed in 0018

All done except the .45-70 Receiver, which is still unlinked (question for the book).

1. **Six mods share a name across two slots, and weapons link to the wrong one.** The second copy of each is linked to no weapon:
   - **Automatic:** Laser Gun, Institute Laser, Plasma Gun and LAER use the small-guns receiver (#5, Gun Nut) instead of the energy barrel (#28, Science). The Standard background already gives its Laser Gun #28.
   - **Calibrated:** Plasma Caster uses the receiver (#4) instead of the capacitor (#201, Science 4).
   - **Electrified:** Baton uses the blade version (#99) instead of the blunt one (#133). The Baton only has a Blunt slot.
   - **Extended:** Tear Gas Launcher uses the Ripper's blade (#104) instead of the barrel (#228).
   - **Flamer:** Chainsaw uses the plasma barrel (#32) instead of #218.
   - **Heavy:** Crossbow uses the .50 cal barrel (#184) instead of the frame (#208).
2. **Mods linked to no weapon:**
   - Beam Focuser (Gatling Laser) #94. The Gatling Laser has Beam Focuser (Energy Weapons) instead.
   - Sharp (Knuckles) #117 and Bladed (Knuckles) #122, for Knuckles and Dusters.
   - .45-70 Receiver #14, unlinked in the original data too. Either delete it or link it.
3. **Mods a background or loot roll gives that the weapon doesn't list:**
   - Laser Gun lacks Full (Energy Weapons) stock; Ex-knight and Nightkin give it.
   - Plasma Gun lacks Long (Energy Weapons) barrel; ranged loot roll 34 gives it.
4. **Tranquilizer** isn't recorded as a Syringer ammo variant (`ammo_variants`).

## B. Needs the book

Answered 2026-12-19 and fixed in 0019:
- **5:** power armor set from the book table (weight and cost, plus DR, health and rarity); Frame 150 / 4500.
- **6:** stray slots removed; the Plasma Gun takes the Laser Gun's Sharpshooter's grip.
- **9:** a background gun with no ammo gets one roll of its ammo.
- **10:** the Mesmetron uses Fusion Cells.
- **11:** BBs added (14+7CD, weight 0, cost 1, rarity 0, Custom) for the Red Ryder.
- **12:** armor loot roll 16 is the Vault-Tec Head.
- **13:** Inaccurate's text is rewritten; Targeting reads as the Targeting Computer sight (0020).

Still open:
- **7:** the recipes say which mods need no perk (3.5.0).
- **8:** done in 3.5.0 (`recipes`). Mods no book has a recipe for are listed at the end of this file.
- **Fat Man:** custom mods may come back.
- **.45-70 Receiver:** custom data to find.

5. **Core power armor weight and cost:**
   - Raider, T-45, T-51, T-60 and X-01 look swapped (e.g. T-60 Torso weight 750, cost 20).
   - T-51 legs read weight 10, cost 15, which doesn't match the other T-51 pieces either way.
6. **Slots listed with no mods.** Either the slot is wrong or the mods are missing:
   - Gauss Rifle: Magazine
   - Plasma Gun: Grip
   - Gamma Gun: Barrel
   - Fat Man: Barrel, Sights, Muzzle
   - Flamer: Sights, Muzzle
   - Heavy Incinerator: Barrel, Sights, Muzzle
   - 12.7mm SMG: Grip
   - Tear Gas Launcher: Receiver
7. **Mods with no crafting perk:** 53 weapon mods and 24 apparel mods. Some legitimately need none; check these before crafting.
8. **Recipe tables are empty** (only `cook_recipes` has rows): `weapon_recipes`, `apparel_recipes`, `powerarmor_recipes`, `chem_recipes`, `robot_armor_recipes`, `robot_module_recipes`, plus their skills, perks and ingredients tables. Crafting needs them.
9. **Background guns with no ammo:**
   - Trooper: 10mm Pistol
   - Servomech: Tesla Rifle
   - US military model: Laser Gun
   - Caravan guard: Laser Gun
10. **Mesmetron ammo:** the weapon uses Gamma Round, but Servomech, US army model and Errant personality give Fusion Cells with it.
11. **Weapon fields:**
    - Detonator (Wanderers): no damage type, blank range.
    - Red Ryder BB Gun (Custom): no ammo.
    - Flash Bang, Smoke Grenade and Grappling Gun have no damage type or ammo, which may be right.
12. **Armor loot table:** roll 16 has no entry.
13. **Quality text:** Inaccurate is just "Cannot aim". Targeting has no rules text in New Vegas.

## C. Cleanups (no book needed) - fixed in 0018

The Optics copies (15) turned out not to be duplicates: the originals cover a robot's Optics and the copies cover Head. The copies were renamed "... Optics (Head)" instead of deleted. Raider power armor is now "Raider Power Armor ...". Double spaces are gone, so new migrations use "Right Arm". After the slot backfill (18) only the book questions in item 6 remain.

14. **Five magazine names were split at their commas on import:**
    - #239 Grognak the Barbarian - Demon Slaves, Demon Sands
    - #251 Guns and Bullets - Take Aim, Army Style
    - #269 Tesla Science Magazine - What is Plasma, anyway?
    - #293 US Covert Operations Manual - FH 5-06 Squeaky Floorboard, Sudden Death
    - #295 US Covert Operations Manual - FH 5-08 Bushes, Boxes, and Beehives: Camouflage Special
15. **Eight robot armor Optics are duplicated** with identical stats (#358–365 copy #247, 258, 269, 280, 291, 302, 313, 324). No background or loot table uses the copies; characters might.
16. **Raider power armor pieces (#190–195) have the same names as Raider armor (#41–45).**
17. **Typos and casing:**
    - AluminumBaseball Bat
    - Biocommmesh
    - Boosted Photon Agitator (Gatling Gun), which is on the Gatling Laser
    - Pool cue
    - Robot and other backgrounds in sentence case (Miss nanny, Us army model, Caravan guard, Ex-knight...)
    - 33 "Right  Arm" names with a double space. Code and migrations match on these names, so fix both together.
18. **Incomplete slot lists.** The app now works these out, so this is only tidiness:
    - 8 weapons with mods have no slot rows: Minigun, Missile Launcher, Boxing Glove, Deathclaw Gauntlet, Knuckles, Power Fist, Cryojet, Dusters.
    - 22 weapon/slot pairs are missing.
    - 15 Legionary armor pieces are missing their Upgrade slot.

## F. Found in 1.8.0

- **Addiction effects not entered:** Ant Nectar, Fire Ant Nectar, Ant Queen Pheromones, Coyote Tobacco Chew, Hydra, Party Time Mentats, Steady and Voodoo are addictive, but their addiction text isn't in the database. All eight are in the Custom sourcebook. Each has a kind of its own until it's known. Party Time Mentats may belong with Mentat Addiction.
- **Ghouls and chems:** not applied. A possible house rule, a toggle for ghouls to roll one die fewer on addiction rolls (stacking with Chem Resistant), is planned.
- **Legendary rolls:** a flat roll among the effects that fit (1.8.1). The roll columns are used only to tell which effects fit.

## D. Not gaps: tables for features not built yet

NPC characters, encounters, settlements, stores, factions and extended tests are empty. Core creatures are loaded (2.1.0).

## G. Core creatures: printed numbers that don't match the rules

Note (from the NPC rules, docs/npc-rules.md): Notable characters add +2 Initiative and +LCK HP, Major +4 Initiative and +2 x LCK HP, so most Initiative / HP gaps listed below for Notable and Major characters are correct as printed.

Entered as printed, except where marked fixed. Creature HP is Body + Level (Little: Body + half Level, rounded up; Big: + Level again), Initiative is Body + Mind, an attack's TN is its attribute + skill.

- **Stingwing** Initiative 1 (Body 6 + Mind 5 = 11). Fixed to 11 in 0027.
- **Mutant Hound** HP 10 (9 + 4 = 13), Initiative 10 (14), Bite TN 9 (12). All three fit Body 6 better than the printed 9, except HP (6 + 4 = 10 fits; Initiative 11 doesn't).
- **Glowing One** HP 21 (8 + 9 = 17), Initiative 12 (13), Unarmed TN 12 (13).
- **Bloodbug** Proboscis TN 9 (6 + 1 = 7).
- **Brahmin** Headbutt TN 6 (6 + 1 = 7).
- **Mirelurk Hunter** Pincers TN 14 (8 + 5 = 13).
- **Radscorpion** Claw and Sting TN 11 (7 + 5 = 12).
- **Mirelurk Queen** Acid Spray says "Piercing Radioactive damage": Radiation damage with Piercing 1 (0027).
- **Stingwing** Barbed Stinger "Persistent Poison Physical damage": entered as Physical with Persistent (Poison). The Radscorpion's Sting ("Persistent Poison damage") is Poison with Persistent.
- **Eyebot** HP 5 (Little: 5 + 1 = 6).
- **Sentry Bot** HP 40 (10 + 15 = 25).
- **Super Mutant Behemoth** Missile Launcher is BODY + Melee (TN 14), the Sentry Bot's line (12 + 5 = 17).
- **Mister Handy / Mister Gutsy** Initiative 17 / 18 (PER + AGI = 13 / 14). Mister Gutsy's attack TNs are all 10 (Pincer 9, Auto Pistol and Flamer 11).
- **Super Mutant Master** Initiative 15 (13).
- **Super Mutant Suicider** Pipe Bolt-Action Rifle TN 8 (AGI 7 + 2 = 9); carry weight 130 lbs. (150 + 10 x STR 8 = 230).
- **Super Mutant** Rad. and Poison DR are printed 0, but it has Immune to Radiation and Immune to Poison.
- **Super Mutant Brute** head Energy DR isn't printed; entered as 2 (the helmet is Physical only, like the Master's).
- **Synth Trooper** 52 XP at level 16 (the Strider, level 7, is also 52).
- **Machine Gun Turret Mk V** Initiative 15 (9 + 5 = 14).
- **Characters' Initiative** (PER + AGI) printed higher: Synth Courser 17 (15), Elder 19 (15), Paladin 17 (15), Raider Veteran 17 (15).
- **Characters' carry weight** (150 + 10 x STR) printed lower: Knight 110 (210), Raider 110 (210), Raider Boss 130 (230), Raider Psycho 130 (220), Raider Veteran 210 (220). Paladin 360 is in power armor (STR 11 gives 260).
- **Elder** melee bonus printed "-" with STR 7 (+1CD).
- **TNs**: Paladin Improved Long Laser Rifle 11 (AGI 6 + 4 = 10), Raider Psycho Molotov 7 (PER 6 + 0 = 6), Raider Scavver Unarmed Strike 7 (STR 6 + 3 = 9).
- **Scribe / Lancer** Unarmed Strike does 5CD (other STR 5-6 characters do 2CD).
- **Paladin** HP "20 (10 Head, 10 Legs, 21 Torso)" and STR "7 (11)": stored as 20 and 7, with the power armor values in notes.
- **Railroad Agent** Hunting Rifle is printed as Energy damage (entered as printed).
- **Gunner** Unarmed does 4CD; **Mercenary** Combat Rifle does 2CD (the Gunner's does 5CD).
- **Institute Scientist** Institute Laser has no range; **Chief Scientist** Institute Laser Pistol has no fire rate (its Let Rip says 3).
- **Children of Atom** Rad. DR 2 (All): Atoms Glow's +2 looks included.
- **More Initiative mismatches** (PER + AGI): Institute Scientist 12 (13), Trader / Caravan Merchant and Quartermaster 13 (11), Vault Dweller 10 (12), Wastelander 11 (12), intro Ghoul 16 (14), Jessie Pedigrue 16 (14), Chief Scientist 14 (12).
- **Not Just Smoothskins** (any NPC character as a ghoul: Ghoul keyword, Immune to Radiation, Ghoul ability) isn't stored; it suits a toggle in the codex or NPC builder.
- **Settler's Guide (0030)**, entered as printed:
  - Carpenter 10mm Pistol TN 5 (AGI 4 + 1) and Let Rip "Fire Rate of 1" (the pistol's is 2); Doctor 10mm Pistol TN 5 (4 + 1) and Scalpel TN 6 (5 + 1).
  - Farmer Hunting Rifle TN 6 (5 + 1).
  - NCR Recruit carries a Combat Rifle but attacks with a Hunting Rifle; DR is 2 (Head) physical, 1 (Arms, Legs, Torso) energy.
  - NCR Trooper Combat Knife and Gun Bash are "STR + Melee" (read as Melee Weapons).
  - Tinkerer Phys. DR 2 (All), Energy DR 2 (Head).
  - Initiative (PER + AGI) printed differently: Carpenter 9 (9), Mama Murphy 20 (16), Settlement Leader 15 (13), Minuteman General 17 (15), Preston Garvey 21 (17), NCR Sergeant 16 (14), Craig Boone 23 (19), Railroad Spy 16 (14), Deacon 21 (17). Several Major / Notable characters seem to add their Luck or a bonus.
- **Settler's Guide part 2 (0031)**, entered as printed:
  - Armorer lists Speech twice (2 both times). Caravan Boss's Let Rip says "the Caravan Guard". Assaultron Dominator's salvage says "Assaultron Invader".
  - X6-88 10mm Pistol TN 5 (AGI 10 + 1 = 11); Institute Agent Rad. DR is Immune (all locations) though he's human (the Hazmat Suit).
  - Annihilator Sentry Bot Unarmed TN 15 (11 + 4); Assaultron Invader Electro Claws TN 16 (10 + 6); Mighty creatures' HP is well above Body + Level, as Mighty allows.
- **Wanderer's Guide creatures (0032)**:
  - Gatorclaw: the book gives Body, Mind, HP, Initiative, Defense, DR and Diver, and says to use the core Deathclaw otherwise. Its Melee 5 / Other 3, attacks (Claws and Slam TN 16, Heavy Object TN 11) and Big, Keen Senses, Rend, Weak Spot and Massive Strength are the Deathclaw's, with TNs from Body 11.
  - Cazador and Gecko DR are dashes; Hermit Crab Poison DR and Guns / Other are dashes. Honey Beast DR has no "(All)".
  - Angler Spit TN 14 (Body 9 + Guns 5), Bite 13 (9 + 4); Gulper Bite / Slam TN 15 (8 + 5 = 13); Cave Cricket Piercer TN 12 (7 + 3 = 10); Radrat Bite TN 10 (7 + 3); Scorchbeast Wing Strike TN 15 (11 + 4); Matriarch Heavy Object TN 15 (12 + 5 = 17).
- **Wanderer's Guide part 2 (0033)**, entered as printed:
  - Vengeful Mothman is labeled "Major Character" with a creature (BODY / MIND) block: stored as a creature with that rank. Wise Mothman's melee bonus is printed 0; Colonel Gutsy's 2 (STR 8 gives +1).
  - Cyberdog DR has no "(All)"; Mega Sloth Mind 4 with Rad. DR 9.
  - Grafton Monster Sticky Tar / Heavy Object TN 9 (Body 9 + Guns -); Mega Sloth Claw TN 15 (10 + 5), Dirt Throw 13 (10 + 3); Wendigo Scream TN 15 (11 + 4), Claws 16 (11 + 5); Snallygaster TN 12 (8 + 4); Wise Mothman TN 15 (PER 10 + 5); Colonel Gutsy Buzzsaw 12 (8 + 4), Laser 15 (10 + 5), Flamer 11 (END 7 + 4).
- **Wanderer's Guide part 3 (0034)**:
  - **Clint**: level line added in 0035 (14, Notable, 204 XP).
  - The Master's AGI and carry weight / melee bonus are dashes (AGI stored 0); Nightkin LMG has no range; Gunner Commander's and Frank Horrigan's plasma rifles do Physical/Energy.
  - Power armor wearers (Hellfire Trooper, Enclave Soldier / Tesla Soldier, Gunner Commander, Clint) print STR "7 (11)", HP with piece values and carry "220 (260)": base values stored, the rest in notes.
  - Enclave Soldier HP 11 at level 5 with END 8 (8 + 5 = 13); Gunner Sergeant Let Rip says "the Gunner conscript".
- **Wanderer's Guide part 4 (0035)**:
  - **Thermic Lance**: the Wanderer's Guide version is a second weapon of that name (0036); the New Vegas one stays. The Harpoon Gun already matches (Settler's).
  - Legate Lanius: Rad. and Poison DR "3 (Head)" only; Poison by location isn't a column, so it's in the DR note.
  - Stalking Trapper Harpoon Gun TN 7 (END 6 + Big Guns 1); melee bonus and luck printed 0. Trapper's type line reads "Human, Raider Normal".
  - Caesar's inventory says Dispatcher Glove, his attack Displacer Glove.
- **Winter of Atom questbook (0036)**:
  - Skipped as reprints: Brahmin (Headbutt TN 7, butchery 1 meat + 2 uncommon), Yao Guai (HP 46 where the core has 37), Machine Gun Turret Mk I.
  - Children of Atom is printed four times: one calls the Gamma Gun "Tire Iron", one says Rad Resistant gives DR 4, one has HP 10 / Initiative 12 / Unarmed Strike. Minuteman Rifleman is printed twice (once as "Rioweman", EW 4, Unarmed Strike, musket TN 11). Mutated Mariner twice (same).
  - No tag skills are marked on any questbook block. The Fanatics are "Minion Characters" (HP 1); the Mutated Mariner is a Minion with a creature block.
  - Brother Schumaker's staff TN 6 (STR 6 + Melee 3 = 9); Regina Unarmed TN 5 (6 + 1); Scrapjaw's inventory says "Plasma Rifles", his attack "Plasma Gun".
- **Winter of Atom part 2 (0037)**:
  - Repeats: Mirage Security Guard (twice, same), Children of Atom Soldier (twice: Rad. DR 3 with Rad Resistant, or Immune with Immunities; the second is an option), Children of Atom Fanatic (Shotgun, luck printed "-" here and 3 in 0036), Minuteman Rifleman (luck 3 here, "-" in 0036).
  - Copy slips kept as printed: Radiod Freak's Immunities says "The brahmin"; the Super Mutant's ability names Thrash; Shock Trooper has Rad. DR Immune but Rad Resistant says DR 5.
  - Memorial Battle Armor Plating stays a note on the Mister Gutsy Patriot (your call).
  - Gigapede is labeled "Legendary Character" with a creature block; Radiod Freak Forked Tongue TN 7 (Body 8 + 3 = 11); Sister Dawn Debris Throw TN 12 (Guns -).
- **Winter of Atom part 3 (0038)**: The Last Son of Atom's overall Phys. / Energy DR is stored as the torso's (11 / 9) with the rest by location; the Berserker has Rad. DR 5 (All) with Rad Resistant (DR 5).
- **New Vegas (0039)**:
  - Not added again: Caesar and Legate Lanius (same as the Wanderer's Guide), Craig Boone (same as the Settler's Guide, plus 6+3CD .308 rounds).
  - Added as New Vegas versions: Centurion (Javelin TN 13, Thermic Lance OR Anti-Material Rifle) and NCR Trooper (Initiative 10, Gun Bash / Knife TN 7).
  - Veteran Ranger's Anti-Material Rifle is printed "AGI + Melee Weapons"; Colonel Hsu's Colonel ability says "When Tsu Mutates"; Rex has Rad. DR 0 (not Immune) as a robotic dog.
- **New Vegas part 2 (0040)**: Robert House has no attacks and AGI "-" (stored 0). Benny's Unarmed Strike is printed "STR + Melee Weapons". Victor and Yes Man's 9mm SMG is "BODY + Guns" on a character block; their Gatling Laser TN 7 (PER 7 + EW 0). Boomer DR: Phys 2 everywhere, Energy and Rad 1 / 2 except the head.
- **Royal Flush (0041)**, entered as printed:
  - Ripsaw / Skookum DR "3; 2 (Arms, Legs, Torso)": read as torso 3, arms and legs 2.
  - Lindy's Energy / Poison DR are dashes; Young Cannibal has no carry weight. Crimson Caravan Guards list Survival twice (2 and 1; stored 2).
  - False Viper: HP 20, Initiative 17, DR 5 and luck 2 at level 2 look like a Notable block.
  - Con Artist's Let Rip names a Pipe Gun it doesn't carry; Ellen / Maxy / Pei Pei have Rad. DR 0 with Immune (Radiation).
- **Royal Flush part 2 (0042)**:
  - Skipped as reprints: Assaultron (same as core) and Laser Turret 3-Shot (core, but Guns 8 here). The Splayer, Bozar, Bumper Sword and Fiend Totem were already items.
  - Otto's DR "3, 2 (Arms, Torso, Legs)" read as head 3, rest 2; Fiend DR "2,3 (Head)" as head 3, rest 2.
  - Cho Dae's Nuka-Grenade has no attribute or skill; Hurq's Pain Train says "difficulty of 2m"; Boulanger's Power Fist TN is "13 with power armor".
- **Starter Set (0043)**: Doctor Rast is printed twice with different skills (the second is an option); his inventory says Laser Pistol, his attack Laser Rifle. Rad Rocky's Let Rip names a Pipe Gun (he carries a Pipe Revolver). The Synth Replica's attacks read "Body + Small Guns / Melee Weapons" on a creature block.
- **NPC packs (0073)**, entered as printed (HP and Initiative by the rules: END + level, plus LCK for a notable character and twice LCK for a major one; PER + AGI, plus 2 or 4):
  - Lucy MacLean (p. 6): Initiative printed 16, by the rules 17.
  - Knight Titus (p. 16): HP printed 18, by the rules 17.
  - Knight Titus (p. 16): Initiative printed 15, by the rules 16.
  - Dr. Wilzig (p. 22): Initiative printed 15, by the rules 13.
  - Slim (p. 25): HP printed 8, by the rules 7.
  - Slim (p. 25): Initiative printed 10, by the rules 11.
  - Rust Devil Cutter (p. 9): HP printed 13, by the rules 14.
  - Rust Devil Fiend (p. 10): HP printed 13, by the rules 14.
  - Mister Handy Annihilator (p. 19): Self Destruct: printed TN 7, END + Explosives is 8.
  - Sentry Bot Butcher (p. 26): Missile Launcher: printed TN 12, Body + Guns is 17.
  - Ahab (p. 27): Missile Launcher: printed TN 12, Body + Melee is 16.
  - Ahab (p. 27): Self Destruct: printed TN 12, Body + Melee is 16.
  - Captain Kreger (p. 7): Initiative printed 22, by the rules 21.
  - Cannibal Johnson (p. 12): Unarmed Strike: printed TN 9, STR + Unarmed is 12.
  - Arcade Gannon (p. 16): HP printed 17, by the rules 19.
  - Arcade Gannon (p. 16): Initiative printed 13, by the rules 15.
  - Arcade Gannon (p. 16): Plasma Gun: printed TN 10, PER + Energy Weapons is 11.
  - Arcade Gannon (p. 16): Ripper: printed TN 9, STR + Melee Weapons is 8.
  - Arcade Gannon (p. 16): Unarmed Strike: printed TN 6, STR + Unarmed is 5.
  - Brick (p. 11): HP printed 21, by the rules 24.
  - Probationary Ranger Brawler (p. 13): HP printed 15, by the rules 14.
  - Probationary Ranger Brawler (p. 13): Initiative printed 11, by the rules 12.
  - Probationary Ranger Scout (p. 13): Chinese Rifle: printed TN 10, AGI + Small Guns is 9.
  - Super Mutant Miner (p. 6): Power Fist: printed TN 12, STR + Unarmed is 11.
  - Super Mutant Miner (p. 6): Spiked Knuckles: printed TN 12, STR + Unarmed is 11.
  - Melchior the Magnificent (p. 10): Wattz 2000 Laser Rifle: printed TN 9, PER + Energy Weapons is 11.
  - Arcade Gannon is printed as a Major character, with a notable one's XP and luck points: stored as Notable. New Vegas has him too, as Major.
  - "Piercing" without a number is stored as Piercing 1, as in the core book. Butcher's submachine gun Let Rip says 6CD, where 4 + 3 is 7.
  - The Fiend's attack is a pipe bolt-action rifle, the inventory has a hunting rifle. Johnson (level 7) attacks with a combat knife that isn't in his inventory: added.
  - Eugene: Fire Rate 4 in the table, 3 in Brick's block, where it also has Gatling. The weapon has 4 and Gatling.
  - The Plasma Caster has Range C in the Hauler's block, M in every table. The Welding Torch's Fuel is set to its base damage, 4.
  - Ahab Sentry Head: the table's columns have slipped (weight "Repair", cost 4, rarity 6, perks right). Stored without a weight.
  - No complexity is printed for the 10mm Receiver, the Serrated Shovel and the Integrated Flight System, so there's no recipe for them: they can be fitted, not crafted.
  - Moldaver's Raider is the core Raider with the changes from p. 5; the melee weapon is a baton of our choosing. Maximus in Titus' armor follows p. 14.
  - Mariposa refers to its own pages by the PDF's numbers, two more than the ones printed on them.
- **Wanderer's Guide NPC creation guides**: the book has guides for making NPCs; use them for the NPC builder (2.2.0).
- **Mister Handy line**: Miss Nanny (medical) is its own entry from the sidebar (Repair 1, Medicine 2, Medicine tagged instead of Speech). Protectron personalities are stored as options on the Protectron.
- **Mongrel Dog** is built from the Dog sidebar: Body 6, Mind 4, HP 9 and Bite TN 9 recomputed, XP kept at 24.


## E. App side, not data (1.6.1)

- "Allows Muzzle mods" (Bracketed Short / Long on the Laser Musket): the slot is closed until a mod that allows it is on; taking that mod off takes the muzzle off too.
- "Add Bayonet / Large Bayonet / Shredder Bayonet weapon": attaching the mod adds the weapon; taking it off (or swapping it out) removes one.
- "Weapon type becomes Explosives" (Party Favor): the weapon uses that skill.

Still shown as notes:

The parser understands every weapon mod effect. These 14 are rules text and show as notes:
- +N Ammo/Atk
- Allows Muzzle mods
- Add Bayonet weapon
- Weapon type becomes Explosives (Party Favor; the skill isn't switched yet)
- and similar

## Mods with no crafting perk (item 7)

Some need none. Check before crafting.

### Weapon mods with no crafting perk (53)

| id | mod | slot | weapons |
|---|---|---|---|
| 1 | Hardened | Receiver | .44 Pistol, 10mm Pistol, Assault Rifle, Combat Rifle +36 more |
| 4 | Calibrated | Receiver | 10mm Pistol, Assault Rifle, Combat Rifle, Hunting Rifle +20 more |
| 151 | M79 Launcher | Receiver | Broadsider |
| 15 | Snubnose | Barrel | .44 Pistol |
| 18 | Long (Energy Weapons) | Barrel | Institute Laser, Laser Musket, Laser Gun, LAER +1 more |
| 19 | Long (Flamer) | Barrel | Flamer |
| 23 | Sawed-Off | Barrel | Submachine Gun, Double-Barrel Shotgun, Pipe Bolt-Action, Syringer +8 more |
| 24 | Shielded | Barrel | Gauss Rifle, Gauss Pistol, Gauss Shotgun |
| 26 | Bracketed Short | Barrel | Laser Musket |
| 27 | Splitter | Barrel | Plasma Gun |
| 152 | Crystallizing | Barrel | Cryolator |
| 43 | Full (Small Guns) | Stock | Assault Rifle, Combat Rifle, Hunting Rifle, Submachine Gun +15 more |
| 44 | Full (Energy Weapons) | Stock | Laser Musket, Recharger Rifle, Laser RCW, Multiplas Rifle +1 more |
| 47 | Recoil Compensating (Junk Jet, Cryolator) | Stock | Cryolator |
| 48 | Standard | Stock | Pipe Bolt-Action, Pipe Gun, Pipe Revolver, Institute Laser +3 more |
| 156 | Recoil Compensating (Harpoon Gun) | Stock | Harpoon Gun |
| 41 | Comfort (Small Guns) | Grip | .44 Pistol, 10mm Pistol, 5.56mm Pistol, 14mm Pistol +5 more |
| 229 | Tactical | Grip | Tear Gas Launcher |
| 153 | Fusion (Cryolator) | Magazine | Cryolator |
| 154 | Barbed Harpoon | Magazine | Harpoon Gun |
| 49 | Reflex (Small Guns, Energy Weapons, Cryolator) | Sights | .44 Pistol, 10mm Pistol, Assault Rifle, Combat Rifle +47 more |
| 51 | Short Scope (Small Guns, Energy Weapons) | Sights | .44 Pistol, Assault Rifle, Combat Rifle, Gauss Rifle +24 more |
| 56 | Gunner (Junk Jet) | Sights | Junk Jet |
| 57 | Gunner (Minigun) | Sights | Minigun, Gauss Minigun |
| 157 | Gunner (Harpoon Gun) | Sights | Harpoon Gun |
| 61 | Bayonet | Muzzle | Combat Rifle, Hunting Rifle, Combat Shotgun, Pipe Bolt-Action +10 more |
| 76 | Beta Wave Tuner (Energy Weapons) | Capacitors | Institute Laser, Laser Gun, Plasma Gun, LAER |
| 77 | Beta Wave Tuner (Gatling Laser) | Capacitors | Gatling Laser |
| 78 | Boosted Capacitor (Energy Weapons) | Capacitors | Institute Laser, Laser Gun, Plasma Gun, Pulse Gun +1 more |
| 79 | Boosted Capacitor (Gatling Laser) | Capacitors | Gatling Laser |
| 84 | Three-Crank | Capacitors | Laser Musket |
| 89 | Napalm | Fuel | Flamer |
| 141 | Caustic | Fuel | Acid Soaker |
| 90 | Large (Flamer) | Tank | Flamer, Cryojet |
| 91 | Huge (Flamer) | Tank | Flamer, Cryojet |
| 142 | Large Ampoule | Tank | Acid Soaker |
| 143 | Large Vial | Tank | Acid Soaker |
| 92 | Compression | Nozzle | Flamer |
| 93 | Vaporization | Nozzle | Flamer |
| 94 | Beam Focuser (Gatling Laser) | Nozzle | Gatling Laser |
| 103 | Curved | Blade | Ripper |
| 106 | Extra Claw | Blade | Deathclaw Gauntlet |
| 107 | Barbed (Bat) | Blunt | Baseball Bat, Aluminum Baseball Bat |
| 109 | Barbed (Cane) | Blunt | Walking Cane |
| 110 | Spiked (Bat) | Blunt | Baseball Bat, Aluminum Baseball Bat |
| 111 | Spiked (Board) | Blunt | Board |
| 112 | Spiked (Lead Pipe) | Blunt | Lead Pipe |
| 113 | Spiked (Rolling Pin, Cane) | Blunt | Rolling Pin, Walking Cane |
| 114 | Spiked (Boxing Glove, Knuckles) | Blunt | Boxing Glove, Knuckles, Dusters |
| 115 | Sharp (Bat) | Blunt | Baseball Bat, Aluminum Baseball Bat |
| 116 | Sharp (Pool Cue, Rolling Pin) | Blunt | Pool Cue, Rolling Pin |
| 117 | Sharp (Knuckles) | Blunt | Knuckles, Dusters |
| 131 | Hooked | Blunt | Pipe Wrench |

### Apparel mods with no crafting perk (24)

| id | mod | slot | apparel |
|---|---|---|---|
| 170 | Ballistic Weave | Weave | Casual Clothing, Military Fatigues, Formal Clothing +6 more |
| 175 | Insulated Jumpsuit Lining | Jumpsuit | Vault Jumpsuit |
| 1 | Welded | Material | Raider Torso, Raider Left Leg, Raider Right Leg +12 more |
| 2 | Tempered | Material | Raider Torso, Raider Left Leg, Raider Right Leg +12 more |
| 5 | Boiled | Material | Leather Torso, Leather Left Leg, Leather Right Leg +12 more |
| 6 | Girded | Material | Leather Torso, Leather Left Leg, Leather Right Leg +12 more |
| 10 | Painted | Material | Metal Head, Metal Torso, Metal Left Leg +33 more |
| 15 | Reinforced | Material | Combat Head, Combat Torso, Combat Left Leg +24 more |
| 19 | Laminated | Material | Synth Head, Synth Torso, Synth Left Leg +15 more |
| 156 | Reinforced Legion | Material | Legionary Recruit Torso, Legionary Recruit Left Arm, Legionary Recruit Right Arm +16 more |
| 160 | Welded Marine | Material | Marine Armor Torso, Marine Armor Left Arm, Marine Armor Right Arm +3 more |
| 164 | Reinforced Scout | Material | Scout Torso, Scout Left Arm, Scout Right Arm +2 more |
| 180 | Reinforced (Legionary) | Material | Legionary Head, Legionary Torso, Legionary Left Arm +3 more |
| 23 | Laminated Upgrade | Upgrade | Raider Torso, Raider Left Leg, Raider Right Leg +79 more |
| 26 | Padded | Upgrade | Raider Torso, Raider, Sturdy Torso, Raider, Heavy Torso +22 more |
| 83 | T-60b Helm | Upgrade | T-60 Head |
| 84 | T-60b Chest | Upgrade | T-60 Torso |
| 85 | T-60b Arm | Upgrade | T-60 Left Arm, T-60 Right Arm |
| 86 | T-60b Leg | Upgrade | T-60 Left Leg, T-60 Right Leg |
| 103 | X-01 Mk II Helm | Upgrade | X-01 Head |
| 104 | X-01 Mk II Chest | Upgrade | X-01 Torso |
| 105 | X-01 Mk II Arm | Upgrade | X-01 Left Arm, X-01 Right Arm |
| 106 | X-01 Mk II Leg | Upgrade | X-01 Left Leg, X-01 Right Leg |
| 152 | Treated Lining | Upgrade | Underarmor Suit |

## Mods with no recipe in any book (3.5.0)

- Settler's Guide weapon mods (Broadsider, Cryolator, Harpoon Gun, Acid Soaker, Alien Blaster, Cryojet, M60 / M79), Winter of Atom's (Grappling Gun, Tear Gas Launcher, Staff of Atom) and Royal Flush's (Golf Club, Weighted Rubber Chicken, Juggling Pin)
- core Gauss Rifle: Shielded barrel, Full Capacitors, Capacitor Boosting Coil
- Gatling Plasma: the Wanderer's Guide p. 70 prints the Gatling Gun's recipes there by mistake
- Legionary armor materials (New Vegas), T-60j, Biomechanical Bladed Tendrils, 12.7mm, .45-70 and Shotgun Receivers, Overcharged (Cattle Prod)
- Wanderer's Guide p. 71 prints the wrong names for the Gauss Minigun's recipes; matched by order and perks

## Companions (6.1.0): printed numbers that don't add up
Entered with the number the rules give; the printed one is in brackets.
- **Super Mutant Muscle** Long Pipe Rifle TN 7 (8). **Minuteman Ally** Laser Musket TN 8 (5).
- **Brotherhood Squire and Field Scribe** Laser Pistol, and the **Eyebot Sentry's** Laser: the skill that fits the printed TN is Energy Weapons and Guns (Small Guns and Melee).
- **Mutant Hound:** its Immune to Radiation describes poison and both resistances are 0; it's immune to both, like the core one. HP 6 is as printed (Body 6 + 1 would be 7).

## Quest books (0075 and 0076)
Entered as printed; what the rules would give is in brackets.
- **Deathclaw Alpha Male** Heavy Object TN 10 (11). **Lee Winters** Unarmed TN 12 (11). **The Overseer** Shock Baton TN 7 (8). **Farrah** shotgun TN 9 (11), HP 17 (15). **Ghoul Competitor** HP 11 (12), Initiative 11 (12). **His Intimidating Eminence's Mister Handy** HP 15 (16).
- **Z** Initiative 16 (20). **Revenant** Initiative 13 (12). **Mr. Frothy** HP 16 (19), and 90 XP.
- **Abomination:** Radiation and Poison DR are printed as 0, but its abilities make it immune to both, and so it is here.
- **Robot assassins** (Awesome Tales p. 94): 11 to 13 belong to two rows; they're the eyebot. **One-Eyed Ike's shootout** (One Last Visit p. 20) prints 15-20 and 16+; the Revenants win on 15 or more here.
- **Yao guai** at the Super-Duper Mart (p. 16): "Sneak + Survival", read as AGI + Sneak.
- **Atomatoys Factory Scavenging Table** (p. 77) isn't printed anywhere; junk stands in for it.
- **Waterproofing** robot mod: the quest gives its recipe, but no complexity or materials are printed, so it can't be crafted in the app. **Stalker meat** (p. 80) has no price, weight or rarity.
- **The coast road** (Into the Abyss p. 9) lists three encounters without numbers; the d20 ranges are ours.

## Map packs (0077 and 0078)
Entered as printed; what the rules would give is in brackets.
- **Initiative:** Vault Security, Ariana Sinclair and the Followers of the Orb 10 (12), Cam Angel 14 (16), Lug and Nut 15 (14).
- **HP:** Mr. Meecham 34 (38), Cam Angel 26 (21), Jet Streamer Scavver 10 (13), Lug and Nut 20 (23), 'Vada 28 (33).
- **TN:** Lug and Nut Unarmed 13 (11), Paladin Lysander Unarmed and laser rifle 14 (13), 'Vada Unarmed 7 (4).
- **XP:** the Eightfold Speaker 32 (24), Cam Angel 122 (120). The scavvers are printed as notable, with a normal character's numbers, and are normal here.
- **The Concierge** has no stat block: it's the core Protectron with the three mods the book names. No book has rules for its Electroshock Paddles.
- **Jet Streamers** (p. 17): seven under Cam, four of them in the barn; the other three are the farmhands.
- **Security office** (Vault p. 10): 2 to 6 oddities, but only five are listed; a sixth is rolled.
- **Better Place gas grenade** has no weight, price or rarity printed. Rarity 5 is ours.
