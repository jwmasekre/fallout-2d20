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

## D. Not gaps: tables for features not built yet

NPCs, creatures, encounters, settlements, stores, factions and extended tests are empty.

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
