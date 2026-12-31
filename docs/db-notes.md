# fallout_db: notes

`crates/db` owns the schema migration and loads data as `fallout_core` types.
Queries are runtime-checked (`sqlx::query`), so it builds without a
`DATABASE_URL`.

## Using it

```rust
// migrates (if needed) and opens; foreign keys are on
let db = fallout_db::Db::open_and_migrate("fallout_2d20.db").await?;

let perks   = db.load_perks().await?;                          // Vec<fallout_core::Perk>
let facts   = db.load_character_facts(&character_id).await?;   // -> fallout_core::derive(&facts)
let traits  = fallout_core::trait_options(&db.load_origin_trait_rows(5).await?, false);
let apparel = db.load_background_choices(BackgroundItems::Apparel, 3).await?;
```

Back up `fallout_2d20.db` before the first `open_and_migrate`. The migration
is applied once and recorded in `_sqlx_migrations`.

## What migration 0001 changes

| before | after |
|---|---|
| `character_special`, `_gifted`, `_training` (302 rows for 9 characters: a new row was appended on every save, one character had 274) | `character_special` (one row per character, final SPECIAL) and `character_special_boosts` (character, attribute, gifted, training) |
| `character_skills` with a column per skill (also duplicated) | `character_skills(character_id, skill_id, ranks)` |
| `character_tags`, `_tags_trait`, `_tags_perk`, per-skill columns | `character_skill_tags(character_id, skill_id, source)` with source `base` / `trait` / `perk` |
| `perk_options` (`bwlk_selection`, `mmcf_selection`) | `character_perk_choices(character_id, perk_id, choice)`; bwlk -> perk 12, mmcf -> perk 110 |
| `character_skills_skilled` | dropped; every row was `[]`. The generator refuses to run if it ever has data |
| no cascade anywhere | `ON DELETE CASCADE` for every table a character owns, including mods and legendary effects (cascade from their owned weapon/apparel/piece) and `party_membership` |
| no level | `characters.level`, filled from xp (level n needs n*(n-1)*50) |

For duplicated tables the row with the highest `id` per character is kept. I
checked the old duplicates: they were identical except `character_skills` for
two characters, where the latest row is the current state.

Verified on a copy of your db: 0 mismatches between each character's latest old
row and the new tables (SPECIAL, skill ranks, tags), `integrity_check` ok,
`foreign_key_check` clean, and deleting a character removes all its rows.

`tools/gen_migration.py` generated `0001_normalize_character_data.sql` from
the live schema. The SQL is committed; you do not need to rerun the generator.

## Migration 0002

* adds the default "no player" row (the "no party" row already existed; it is
  now named `no party`)
* `party_sourcebooks(party_id, sourcebook_id)`; every existing party starts with
  all five sourcebooks
* deleting a player or party hands its characters to the default row; the
  default rows cannot be deleted (and `party_membership` rows of a deleted
  party are removed)

`fallout_db` now also loads sourcebooks, origins, traits, every origin's trait
rows, players and parties, creates players and parties (with sourcebooks), and
`save_origin_step` creates or updates a character's row and traits in one
transaction (it upserts, so going back and changing the origin updates the
same character).

`save_special_step` upserts the final SPECIAL (assigned + origin bonus +
boosts) and sets the `gifted` flags in `character_special_boosts`; it never
touches the `training` counts, which belong to the perk page.

## Migration 0003 and the perk step

`character_skilled_choices` keeps one row per rank of the Skilled perk (+2 in
one skill, or +1 in each of two) so a dropped rank can undo one particular
selection. `save_perk_step` replaces, in one transaction, the character's
final SPECIAL, gifted and Intense Training counts, skill ranks, tags,
Skilled selections, perks (one row per perk, `rank` = ranks taken), flags and
either/or choices.

## Migration 0004, item details and accepting

`characters.accepted` (0/1) marks characters that went through the review
page; everything already in the database is set to 1. `load_item_details`
loads apparel (type, coverage, resistances), weapons (skill, damage, effects,
qualities, ammo, weight), mods and the weight of every item kind.
`accept_character` wears the chosen apparel (matching duplicates one by one),
sets `luck_points` and `current_health` to their starting values and sets
`accepted`, in one transaction.

## Things to know

* The old app looks like it inserted instead of updating on save. The new
  `save_special` / `save_skill_ranks` upsert; anything else that saves must
  do the same (the tables now have primary keys, so a plain insert fails
  instead of piling up copies).
* `characters.level` is a guess for existing rows (xp 131432 gives level 51).
  Set real levels if you have them.
* `load_character_facts` sets `is_ghoul` from the ghoul trait (id 2), since the
  ghoul checkbox is not stored anywhere else. `has_companion` and
  `book_perks_unlocked` are not stored yet.
* Left alone: `characters.party_id` and the `party_membership` table both link
  characters to parties; `active_npc_*.owning_character` does not cascade.
* `fallout_core::Special` holds *final* values (origin bonus, gifted and
  training included), which is what `character_special` stores.

## Tests

Not compiled here, same as core. The db tests run against a copy of your
database and are ignored by default:

    FALLOUT_DB=/path/to/fallout_2d20.db cargo test -p fallout_db -- --ignored

## Whole characters (0.2.0)

`records.rs`: `Db::list_characters`, `load_character`, `insert_character`
(one transaction), `duplicate_character` (new id, " (copy)" on the name) and
`delete_character` (cascades). The shape is `fallout_core::CharacterRecord`.
The ignored integration test in `tests/real_db.rs` covers load, list,
duplicate and delete against a real database.
(Mods, legendary effects, recipes, addictions, diseases, power armor and what's
been read came later.)

`transfer.rs`: `export_character` / `import_character` (JSON, see gui-notes).

## NPCs (2.1): `npcs.rs`
`list_npcs` (creatures and characters with rank, keywords, family and book, sorted by name) and `npc_block` (the full stat block: creature attributes or SPECIAL / skills with tags, HP, initiative, defense, DR overall and by location, attacks, abilities, options, items, and butchery / salvage / scavenging / junk / loot notes). `NpcAttack::test` / `damage_line` and `dr_cell` turn the stored data into the book's wording ("STR + Unarmed (TN 9)", "5CD Piercing 1 Energy damage, Range M, Fire Rate 2, Two-Handed", "3 (Arms, Legs, Torso); 0 (Head)").

The generic content editor (`content.rs`, 0.7.0) is gone; data changes go through migrations.

## Players and parties (0.8.0): `owners.rs`
`add_player` / `add_party` (name checks via `name_problem`), `rename_player` / `rename_party`, `delete_player` / `delete_party` (one transaction: characters, and for parties `party_membership`, move to `NIL_ID`; returns how many moved), `set_party_sourcebooks`. `CharacterSummary` now carries `player_id` and `party_id`.
- 1.2.0: `load_party_ap` / `set_party_ap` (never below 0) and `award(ids, xp, caps)` (one transaction, never below 0) in `owners.rs`.
- 1.4.0: migration 0005 adds `character_effects`. `effects.rs`: `load_consumables` (heals, rads, effects, duration, addiction), `load_effects`, `use_consumable` (one transaction: one fewer, health, rads, effect; refused with none left), `end_effect`. `delete_character` removes effects first.
- 0006_new_vegas_45_70: the New Vegas `.45-70` becomes the base of the custom `.45-70 Gov't` and `.45-70 SWC` variants; weapons that used Gov't (Lever-action Rifle, Brush Gun, Ranger Sequoia) use `.45-70`. Matched by name and safe to run twice.
- 0007_new_vegas_small_guns: Recharger quality; damage effects, qualities, mod slots and allowed mods for the 16 New Vegas small guns (the SMGs, Riot Shotgun and Service Rifle copy the Submachine Gun, Combat Shotgun and Assault Rifle lists, minus ammo-changing receivers); Marksman Carbine dtype PH -> Ph.
- 0008_new_vegas_energy_weapons: Recharger Pistol, Recharger Rifle, LAER, Laser RCW and Multiplas Rifle with effects, qualities and mods (LAER copies the Laser Gun list); new Laser RCW Recycler capacitor mod (Science 2, recipe complexity 3, uncommon). Recipe rarity: 1 common, 2 uncommon, 3 rare.
- 0009_fix_mod_perk_ids: every weapon-mod and apparel-mod perk requirement moved up one perk id (they pointed at the perk before the right one). Full before/after list in docs/perk-fix-0009.md.
- 0010_new_vegas_big_guns_melee: K9000 Cyberdog Gun, Bladed Gauntlet, Hatchet, Katana, Machete Gladius, Rebar Club, Straight Razor, Thermic Lance, Zap Glove; six unique mods with perks and recipes. K9000 ammo left empty (not given in the book pages).
- 0011_new_vegas_apparel: six outfits, Legionary / NCR / Riot Gear armor, NCR Salvaged Power Armor, four Legionary material mods; K9000 ammo set to .357 Magnum.
- 0012_new_vegas_backgrounds: Sunset Sarsaparilla; the Courier packs (Next Day Delivery, Insured Delivery) and the Three Families packs (The Chairmen, Omerta, White Glove Society). New column `backgrounds.trait_id`: a background with one is only offered to characters with that trait. Items not yet in the database (Grenade Rifle, Dusters, White Glove Society Mask, binoculars, the package) are written into the pack's misc notes.
- 0013_new_vegas_pack_items: Dusters (New Vegas copy of Knuckles) and White Glove Society Mask (New Vegas copy of Formal Hat); Insured Delivery chooses Pump-action Grenade Launcher (4+2CD 40mm) or 9mm SMG (24+4CD 9mm); Omerta chooses Combat Knife or Dusters; White Glove Society gets the mask. Binoculars and the package stay as notes.
- 0014_new_vegas_unique_loot: New Vegas unique weapons (La Longue Carabine, Greased Lightning, Thump-Thump, AER14 Prototype, The All-American, Annabelle, Mercy, Figaro, Golden Gloves, Maria) and the NPC Blade of the East; the Followers of the Apocalypse Lab Coat and Suave Gambler's Hat; bighorner and night stalker food and ingredients; Bighorner Steak and Mushroom Cloud cooking recipes. New qualities Lightning Quick and Targeting. New column `weapons.eff` (JSON list) for a weapon's special rules. Uniques use cost 0 and rarity 9.
- 0015_royal_flush: Royal Flush backgrounds (Former Enclave Scientist / Soldier, Follower Scholar / Doctor, Viper Raider / Priest); Golf Club, Weighted Rubber Chicken and Juggling Pin with their mods; The Splayer; Bozar; NCR Ranger Combat Armor and Helmet; Fiend Totem; T-60j Helm and Chest upgrade mods; Marklee Magic with Rotten Tato Skin, Marklee Magic Mash and two recipes. Bumper Sword and Tesla Cannon already existed (Wanderers, same stats) and were not added again. Choices for gaps are listed at the top of the migration.
- 0016_laser_rifle_two_mods: Former Enclave Soldier's Laser Rifle gets its second mod the usual way, a second Laser Gun row with the Standard stock (both rows point at the Assault Rifle). Background weapons with several mods are listed once per mod; `Inventory::add_weapon` merges them.
- 0017_carried_mods: `character_carried_weapon_mods` / `character_carried_apparel_mods` (character, mod, item it was picked for or NULL, quantity). A carried mod goes on any item that lists it as available; the "picked for" item only labels it.
- 1.6.0 code: `ItemDetails` gains `weapon_mod_slots` / `apparel_mod_slots` (item -> slots, each with the mods that fit), slot names, `apparel_mods`, and `ModDetail.slot`. An item's slots are its `*_slot_available` rows plus the slots of its available mods (the slot lists are incomplete: 7 weapons have mods but no slot rows, and 62 available mods sit in slots not listed for their weapon). Only items with available mods are moddable.
- `attach_weapon_mod(id, index, mod, picked_for)`: takes one from the inventory, moves whatever is in the same slot back to the inventory (picked for this weapon), attaches; one transaction. `detach_weapon_mod` puts a mod back in the inventory. `set_carried_mod` sets a quantity. Export/import carry `weapon_mods` / `apparel_mods`; older files import with none.
- 1.6.0 follow-up: a carried mod only fits the weapon it was added for (`carried_for_slot(slot, item, carried)`; `attach_weapon_mod` refuses a stack made for another weapon). `remove_weapon` puts the weapon's mods into the inventory, made for that weapon. Data audit: `docs/data-gaps.md`.
- 0018_data_fixes: data-gaps.md sections A and C. Six same-name mods relinked to the right slot's version (Automatic, Calibrated, Electrified, Extended, Flamer, Heavy) and the Gatling Laser's own Beam Focuser, including on characters, carried mods, backgrounds and ranged loot; Knuckles mods linked; Laser Gun Full stock and Plasma Gun Long barrel added; Tranquilizer is a Syringe variant; magazine names repaired; head-covering robot Optics renamed "(Head)"; Raider power armor renamed "Raider Power Armor ..."; typos, background casing and "Right  Arm" double spaces fixed; every slot an item's mods use is listed for it.
- 1.6.1: `change_weapon_mod(id, index, change, details)` does an attach or detach and what follows: mods in a slot that closes come off, a mod that adds a weapon (bayonets) adds it or removes the plainest copy; returns the weapon's index afterwards.
- 0019_book_fixes: data-gaps.md section B answers (power armor table, stray slots, Plasma Gun grip, background guns get one roll of their ammo, Mesmetron on Fusion Cells, BB ammo, armor loot 16, Inaccurate text).
- 1.7.0 apparel mods: `OwnedApparel.mod_ids` (from `character_apparel_mods`, kept by duplicate and export/import). Attach/detach/remove are generic over `ModKind` (`attach_mod`, `detach_mod`, `remove_moddable`); `change_apparel_mod` for the window. `ItemDetails::worn_piece` adds the mods' DR to a worn piece; the sheet and campaign view use it. `ApparelModDetail.health` is shown, not yet applied (power armor health is not tracked yet).
- 0020_targeting: Targeting (Annabelle) gets the Targeting Computer sight's text.
- 0021_fatigue: `hunger`, `thirst`, `sleep` are states (0 = full / quenched / well rested; characters never set start sated, hydrated, rested); `hunger_fatigue`, `thirst_fatigue`, `sleep_fatigue` are the Fatigue each caused; `exposure` is Fatigue from exposure. `Db::set_needs`.
- 0022_addictions: `addiction_types` (name, effect, permanent) from the core book; `consumables.addiction_type`. Mentats/Berry/Grape/Orange share Mentat Addiction, Buffout/Buffjet/Bufftats Buffout, Jet/Jet Fuel Jet, Psycho and its cocktails Psycho; Ultra Jet is permanent. Addictive chems from other books (Ant Nectar, Hydra, Party Time Mentats, Steady, Voodoo...) have a kind of their own with no effect text yet. `db/src/conditions.rs`: `load_conditions`, `add_addiction`, `remove_addictions`, `add_disease`, `remove_disease`; record fields `addictions` (consumable ids) and `diseases`.
- 0023_power_armor: `character_apparel.frame_id` (the frame row a piece sits on; ON DELETE SET NULL) and `apparel.is_frame`. A frame's `equipped` means the character is in it. `attach_to_frame`, `detach_from_frame`, `set_in_frame` (getting in one frame gets out of the others). `ItemDetails::worn_set`: in power armor only the frame's pieces count, otherwise worn apparel minus frames and pieces on a frame; `frame_worn`, `piece_health`. The older `character_powerarmor_*` tables stay unused.
- 1.8.0 legendary: `character_weapon_legendary` / `character_armor_legendary` hold at most one effect per item (`set_legendary` replaces); `WeaponItem.legendary_id`, `OwnedApparel.legendary_id` (the `legendary` flag follows it). `ItemDetails.weapon_legendary` / `armor_legendary` with `fits` (weapon skills from the sg/ew/bg/mw/u roll columns, armor locations from head/arm/torso/leg); `legendary_options` lists those that fit, or all when none do.
- 0024_alcohol: Alcohol Addiction; drinks whose effects list "Alcoholic" get addiction 2 and that kind.
- 0025_armor_health: `character_apparel.health_lost` (damage taken; current = max with mods - lost; `set_apparel_damage`, `piece_current_health`, `piece_broken`). A broken power armor piece (0 health) gives no DR in `worn_set`. Addiction kinds with no text say "Ask the GM".
- 0026_core_creatures: `npc_creatures` gains `sourcebook_id`, `xp`, `description`, `family` / `family_text` (shared intro for Mirelurks and Ghouls), `defense_note` ("2 if aiming at the face") and `dr_note` (DR that differs by location). `attacks` is a JSON list of `{name, attribute, skill, tn, damage, effects, type, qualities?, range?}`; `abilities` and `inventory` are JSON lists of `{name, text}`; `butcher`, `junk` and `caps` are text. Immune DR is 255, a dash (Guns -) is NULL, CD stands for the combat die. The 18 core creatures (mutated animals and humanoids, plus the Mongrel Dog variant from the Dog sidebar) are generated by `tools/npc/core_creatures.py`.
- 0027_core_robots_mutants: `npc_characters` gains `sourcebook_id`, `xp`, `description`, `family` / `family_text`, `health`, `initiative`, `defense` / `defense_note`, overall `phys_dr` / `enrg_dr` (the `*_phys_dr` / `*_enrg_dr` location columns are filled only when the book gives DR by location), `dr_note`, `carry_weight`, `melee_bonus` (CD), `luck_points` (NULL for none), `tag_skills` (JSON names), `salvage`, `loot_note`. `inventory` is a JSON list of item strings. SPECIAL and skills go in `npc_character_special` / `npc_character_skills`; ids are uuid5 of `book/name`. Both NPC tables get `options` (optional rules, e.g. Protectron personalities). Attack JSON now uses the weapons table's damage type codes (Ph/En/Rad/Poi), effect and quality names from `dam_effects` / `qualities` (bare Piercing = Piercing 1, Throwing = Thrown) and `rate` for fire rate; the 0026 creatures are rewritten to match. Stingwing initiative 11; Mirelurk Queen Acid Spray is Radiation. Loads the core robots (Assaultron, Eyebot, Protectron, Sentry Bot as creatures; Mister Handy, Miss Nanny, Mister Gutsy as characters) and super mutants (Behemoth as a creature; Super Mutant, Brute, Master, Suicider as characters). Generated by `tools/npc/gen.py 0027`.
- 0028_core_factions: `npc_characters` gains `head/la/ra/torso/ll/rl_rads_dr` (set only when Rad. DR is given by location), `special_note` and `health_note` (Paladin: STR 11 and piece HP in power armor); `npc_creatures` gains `items` (JSON item strings). A location left out of a DR list is 0. Loads the core synths (Synth, Strider, Trooper as creatures; Courser as a character), turrets (seven, family Turrets), Brotherhood of Steel (Elder, Knight, Paladin, Scribe, Lancer) and raiders (Raider, Boss, Psycho, Scavver, Veteran). `tools/npc/gen.py 0028`; regenerating 0027 must give the same file, since applied migrations are checksummed.
- 0029_core_wastelanders: the core wastelanders (Children of Atom, Gunner, Mercenary, Minuteman, Railroad Agent, Institute Scientist, Trader / Caravan Merchant, Vault Dweller, Wastelander; family Wastelanders), the Zetan (creature), and the intro quest NPCs (family Intro Quest, no descriptions): Ghoul, Quartermaster, Scavenger, Jessie Pedigrue (Synth Replica), Chief Scientist as characters; Synth Replica and Incomplete Synth as creatures. The quest's Synth Strider is the core one plus Let Rip, stored as an option on it; its two Synth Replica pages are one entry (the page with Third-Generation Synth and Doppelgangers). The core book is complete: 36 creatures, 32 characters.
- 0030_settlers_npcs: Settler's Guide (sourcebook 3) NPC characters: settlers (Carpenter, Doctor, Farmer, Mama Murphy, Resident Militia, Settlement Leader, Tinkerer), Minutemen (General, Recruit, Veteran, Preston Garvey), NCR (Recruit, Sergeant, Trooper, Craig Boone), Railroad (Informant, Spy, Deacon). Sidebars are options on their NPCs. `tools/npc/gen.py 0030`.
- 0031_settlers_npcs_2: Settler's Guide part 2. Characters: Institute Agent, Institute Worker, X6-88; Armorer, Caravan Boss, Caravan Guard, Chem Dealer, Weaponsmith, Scavenger (a different block from the core intro quest's), Alice McLafferty; Ada. Creatures: Robobrain, Assaultron Invader, Assaultron Dominator and Annihilator Sentry Bot (Mighty), Tesla, Shotgun and Missile turrets. Trade Perks, Trader Inventories and Robobrain Configurations are options. The Settler's Guide is complete: 29 characters, 7 creatures.
- 0032_wanderers_creatures: Wanderer's Guide (sourcebook 4) creatures: Albino Radscorpion, Angler, Cave Cricket, Cave Cricket Piercer, Cazador, Deathclaw Matriarch (Legendary), Floater, Gatorclaw, Gecko, Giant Ant, Giant Mantis, Gulper, Hermit Crab, Honey Beast, Bee Swarm (no attacks), Radrat, Glowing Plagued Radrat, Scorchbeast. DR printed as a dash is NULL (shown "-"). Fire Ants, Gatorclaw Conversion, Hermit Crab Hatchlings and Scorched Plague are options.
- 0033_wanderers_npcs_2: `npc_creatures.rank` (overrides the "<type> Creature" label; the Vengeful Mothman is printed as a Major Character with a creature block). Wanderer's Guide creatures: Grafton Monster, Mega Sloth, Mothman (Mighty), Vengeful Mothman, Sheepsquatch (Legendary), Snallygaster, Wendigo (Mighty), Feral Ghoul Roamer / Stalker, Scorched Wanderer / Berserker, Trog Fledgling / Devourer, Cyberdog, Liberator; characters: Wise Mothman (Major), Colonel Gutsy (Notable). The mothmen share the Mothman family intro; the scorched / glowing mothman sidebar is an option on the Mothman.
- 0034_wanderers_npcs_3: Wanderer's Guide super mutants (Nightkin, The Master; Ancient Super Mutant Behemoth and Swan as Legendary creatures), Enclave (Augustus Autumn, Hellfire Trooper, Soldier, Tesla Soldier, Frank Horrigan) and Gunners (Conscript, Sergeant, Commander, Clint). Damage type `Ph/En` (Physical/Energy). Clint's level and XP are NULL (level line not sent). Glowing Behemoths is an option.
- 0035_wanderers_npcs_4: Clint is level 14, Notable, 204 XP. Caesar's Legion (Recruit and Veteran Legionary, Centurion, Legate Lanius, Caesar) and raiders (Forged, Slag, Trapper, Stalking Trapper; family Raiders). Forged Equipment Rank Up and the Wanderer's Thermic Lance profile are options. The Wanderer's Guide is complete: 22 characters, 35 creatures.
- 0036_atom_npcs: `character_types` 4 = Minion. A second Thermic Lance (Wanderer's Guide, sourcebook 4: 6CD En, Piercing 1, Stun, Recoil (7), Parry, Two-Handed, 20 wgt, 150 caps, rarity 4; type and range copied from the New Vegas one). Winter of Atom (sourcebook 5) questbook NPCs: Wastelander, Scavenger, Raider, Children of Atom, Children of Atom Tinkerer, Brother Schumaker, Children of Atom Fanatic (Shotgun) and (Grappling Gun) as Minions, Minuteman Rifleman, Dr. Yarrow, Brother Scrapjaw, Regina; creatures Eliza's Dragon (Mighty), Young Gigapede, Mutated Mariner (rank Minion Character). Repeated pages are one entry with the printed differences as an option; Brahmin, Yao Guai and Machine Gun Turret Mk I reprints are skipped. The questbook marks no tag skills.
- 0037_atom_npcs_2: Winter of Atom part 2. Characters: Neighborhood Watch, Diamond City Security, Mirage Security Guard, Pilgrim, Thrash, Super Mutant, Mister Gutsy Patriot, Robber, Children of Atom Soldier / Shock Trooper / Handler, Brother Lucius. Creatures: Yao Guai (its own entry, HP 46), Radiod Freak, Protectron Deputy D3N-Z3L (Mighty), Frost Feral Ghoul and Children of Atom Protectron (rank Minion Creature), Gigapede (Legendary, rank Legendary Character), Children of Atom Sentry Bot (Mighty), Sister Dawn (Legendary), Glowing One. Memorial Battle Armor Plating is an option on the Patriot, not an apparel item.
- 0038_atom_npcs_3: Deathskull Radscorpion (Legendary), Children of Atom Berserker, The Last Son of Atom (Major; STR and HP in power armor as notes). The Winter of Atom questbook is complete: 26 characters, 13 creatures.
- 0039_new_vegas_npcs: New Vegas (sourcebook 6): Bighorner, Night Stalker, Spore Carrier, ED-E and Rex (Legendary creatures); Centurion (New Vegas version), Arcade Gannon, Lily Bowen, Raul Tejada, Rose of Sharon Cassidy, Veronica Santangelo (family Companions), NCR Trooper (New Vegas version), NCR Veteran Ranger, Colonel James Hsu (family NCR). Disease Spore Infection (duration 4, sourcebook 6). Caesar, Legate Lanius and Craig Boone reprints are skipped; the bighorner / night stalker food items were already in 0014.
- 0040_new_vegas_npcs_2: New Vegas part 2: Robert House (no attacks; DR Immune), Chairman, Omerta, White Glove, Benny (family The Three Families), Securitron (creature), Victor, Yes Man, Boomer, King Gang Member, Powder Ganger (family Tribes of the Mojave), Marcus, Supreme Commander Tabitha. Craig Boone (Settler's) gains 6+3CD .308 rounds. New Vegas is complete: 21 characters, 6 creatures.
- 0041_royal_flush_npcs: Royal Flush (sourcebook 7) questbook: 21 characters (Lindy, Young Cannibal, Crimson Caravan Guard, False Viper, Jaggers, Ripsaw, Skookum, Ellen / Maxy / Pei Pei as one entry, 'Benny' Benson White, Gun-Toting Goon, Con Artist, Black Eye, Mr. Bolger Tyrell, Casper Mordino, Bishop Ash, Mordino's Army, Ms. Smith, 'Rictus' Vaughn). Pristine Weapons and Jet Fuel sidebars are options.
- 0042_royal_flush_npcs_2: Royal Flush part 2: Grinner Raider / Veteran, Border Patrol Guard, Cho Dae, NCR Trooper (Royal Flush version), Fiend Raider, GutSplayer, Chairmen (Royal Flush version), Otto "The Schnoz" Alderman, Hurq, Major Jean Boulanger; creatures Yao Guai Cub, Mother Yao Guai (Mighty), Mrs. Claws, Cazador (Royal Flush version with DR). Assaultron and Laser Turret 3-Shot reprints skipped. Royal Flush is complete: 32 characters, 4 creatures.
- 0043_starter_set_npcs (2.1.1): sourcebook 8 = Starter Set. Characters Rad Rocky, Doctor Rast (second printed skill list as an option), Mister Gutsy, Miss Nanny Clara, Diamond City Security, Commonwealth Merchant; creatures Synth Replica (Auto Pipe Gun version), Mirelurk Queen, Wounded (HP 28 of 50, noted as an option). Raider, Dog, Feral Ghoul, Mirelurk Hatchling and Super Mutant reprint the core blocks and are skipped.
- `crates/db/build.rs` makes Cargo rebuild when a migration file is added (sqlx embeds them at compile time).

## NPC builder (2.2.0): `npc_edit.rs`, core `npc_rules.rs`
- `fallout_core::npc_rules`: NpcType, XP (table to 20, +7 per level; Mighty / Notable x2, Legendary / Major x3, Minion a third rounded), creature Body + Mind budget, creature HP (Big / Little, Mighty x2, Legendary x3, Minion 1), initiative, defense, character SPECIAL budget, tag counts, skill points (INT + level), HP, initiative (+2 / +4), luck points, carry weight, melee bonus, level-up gains.
- `NpcDraft` (serde): an editable NPC; `npc_draft` loads any NPC, `save_npc` saves as Custom (sourcebook 2): updates when the id is a custom NPC, otherwise inserts (characters get a uuid v7). `delete_custom_npc` never touches book NPCs. `limit_problems`, `budgets`, `derived` / `apply_derived`, `attack_tn`, `level_up` (+1 Wealth per 3 levels for characters), `to_block`.
- Export file: `{"format": "fallout_2d20 npcs", "version": 1, "npcs": [...]}`; `import_npcs` always adds new custom NPCs, adding " (imported)" to a name already used by a custom NPC of the same kind.
- `ability_library` (every NPC ability, first text per name), `perk_library`, `npc_families`.

## Promotions, templates, conversions (2.2.1): `npc_templates.rs`, migration 0044
- `NpcDraft::promotion` / `promote(Option<LegendaryAbility>)` / `add_legendary`; `template_blocked` / `apply_template(Template)`. Each returns notes for the builder. Ability texts are generic ("The mole rat ..." for creatures, the name for characters), written from docs/npc-rules.md; Stalker's +2 Initiative is part of `derived`.
- `npc_creatures.templates` / `npc_characters.templates`: JSON list of template ids (NULL when none), also in the export file. They change the limits: Super Mutant (CHA / INT max 6, STR / END max 12, +4 S.P.E.C.I.A.L., skills max 4), Synth (STR / PER / INT max 11, +3), Scorched characters (CHA / INT 1, no budget, only five skills, no skill-point check, 0 Luck points), Alpha (its level always brings a Body / Mind point).
- One template per NPC, one conversion per character (a character may have both, e.g. a Glowing ghoul); conversions need a non-mutated, non-robot "Human".

## Party NPCs, reputation, companion perks, automatron parts (2.3.0): migration 0045, `party_npcs.rs`, `robots.rs`
- `party_npcs`: the party's own copy of an NPC (`draft`, NpcDraft JSON), `role` (companion / ally / npc), `owner_id` (a character in the party; required for companions and allies; one companion per character), `source` (codex name), live `current_health`, `luck_points`, `injuries` (JSON list of locations), `notes`, `companion_perks` (JSON names), `pending_attributes` / `pending_skills` (companion level-up points not spent), `sort`. Cascades from parties; owner set to NULL if the character is deleted. Replaces the never-used `active_npc_*` tables (left alone).
- `npc_reputation` (party NPC, character): `rank` 0-5 (default 2 Neutral when there's no row), `negative` influences (each +1 complication range), `notes`. Only characters in the NPC's party.
- `PartyNpc::level_companion_to` (Settler's Guide): +1 HP per level; +1 Body / Mind or S.P.E.C.I.A.L. at 3 and every odd level; characters +1 skill per level; a perk at 5 and every 5. `spend_attribute` (Body / END also +1 HP, re-derives Initiative etc. but not HP), `spend_skill`, `add_companion_perk`, `recover` (defeated at 0 HP, back to 1).
- `companion_perks` (17, Settler's Guide). `robot_parts` (torsos, legs, heads, arms, arm attachments, Shock / Stun mods with complexity, perks, rarity, stats; attachments' and mods' `note` is the crafting skill). `robot_plating()` reads the core "Robot" / "Robot, Sturdy" / "Robot, Heavy" apparel.

## Encounters (2.4.0): migration 0046, `encounters.rs`, core `combat.rs`
- Tables are `combat_*` because the original schema already has empty `encounters` / `encounter_tables` (random encounters, for later); those are left alone.
- `combat_encounters` (party, name, `round` (0 = not started / the initiator's turn), `current` combatant, `initiator`, `range_mode` zones / pairs, `ended`, notes). `combat_combatants`: kind character / party_npc / npc; npc ones carry their own `draft` and live HP / Luck / injuries; `initiative`, `tiebreak` (GM's order within a tie), `follows` (acts on that combatant's turn), `zone_id`, `hit_table`, `dying`, `dead`. `combat_zones`, `combat_zone_distances` (1, 2, 3+; unset = 1), `combat_ranges` (pairs mode, band 0-3).
- Characters' HP, Luck, rads, injuries (`set_injuries`, `INJURY_COLUMNS` now public) and ammo are written to the character; party NPCs' to `party_npcs`.
- `turn_order` (initiative desc, tiebreak, added order; followers after their leader), `ties`, `Ranges::between`.
- `fallout_core::combat`: range bands and difficulty, hit location tables (humanoid, quadruped, flying insect, Mister Handy), injury effects, `resolve_hit` (DR, Piercing, immune, critical at 5+), `injuries_from_hit`, `dying_test`.

## Extended tests and variable initiative (2.5.0): migration 0047, `extended_tests.rs`
- Builds on the original, empty `extended_tests` (`breakthroughs` = number needed) and `extended_test_characters` (who's working on it): new columns effort, effort_left, achieved, resistance, difficulty, difficulty_reduction, resistance_reduction (each -2), extra_dice, time_limit / minutes_per_test / minutes_used (minutes; limit 0 = none), extra_test_used, skills (JSON {attribute, skill, note}), notes, ended, created. `extended_test_attempts` logs every attempt.
- `ExtendedTest::resolve`: a success rolls 2 + skill rank (+ challenge dice, + AP) CD; resistance off; `combat::extended::apply` (5+ in one roll and reaching 0 are a breakthrough each; any damage at 0 is two). `ExtendedTest::example` is the toolkit's "scavenging the ruins".
- Encounters: `combat_encounters.variable_initiative`, `advantage` (party / enemies: +1 per Effect), `combat_combatants.roll`. `turn_order` goes by the roll when there is one, and a party combatant goes before an NPC on the same roll; ties are then only within a side.

## LAN play (2.6.0): migration 0048, `sync.rs`, `records.rs` `replace_character`, crate `fallout_net`
- `replace_character`: overwrite a character in place (upsert of the `characters` row, then its record tables rewritten), so encounters, party NPCs, reputation, effects and extended tests that refer to it stay.
- `sync_text` / `record_from_sync`: the character file format without player or party; `fingerprint` (FNV-1a of the sync text) spots changes.
- `remote_links` (client side): local character -> host, host's party and player, host revision last seen, fingerprint at the last sync, offline offer pending. `local_owner` files mirrored characters under a local player and a party named "party (host)".
- `fallout_net`: UDP discovery (47620; hosts answer with their name, version and hosted party names), one JSON request per TCP connection (47621). Server: join (version + join code) -> session token, players, new player, choose, poll (the player's characters with revisions, offers, party cards, companions), pull, push (refused when the host's revision moved: the GM's copy wins), upload (new character), offer (offline changes; the GM accepts or rejects), companion (HP / Luck / injuries / notes), leave. Client: syncs every 2 s; on the first sync after joining, local changes since the last sync are offered instead of pushed. `fallout_net::mark_changed` / `generation` / `changed_after` let open pages (sheet, campaign) reload what the other side changed.
- Test: `FALLOUT_DB=path cargo test -p fallout_net -- --ignored` runs a host and a player against two copies of the database.
- Address fallback: `Request::Hello` answers with the same `Announce` over TCP; `ask_address("192.168.1.20[:port]")`. `local_address()` is what the host screen shows players.

## House rules (3.1.0): migration 0049, `house_rules.rs`, core `rules.rs`
- The official rules reference is code, not data: `fallout_core::rules::RULES` (key, section, group, title, one-line `short`, `text`, core rulebook page). It is written in our own words; book text must not be pasted in, because the repository and the release zips are public. Keep the keys stable: house rules refer to them.
- `house_rules` (section key, `about` = the key of an official rule or NULL, title, text). They never replace an official entry; they show under it, or at the end of their section.
- `extra_rules()`: weapon qualities and damage effects in the database that the core list lacks (from other books or custom).
- Not sent to joined players by the LAN sync yet.

## Pages in the books (3.2.0): migration 0050, `page_refs.rs`
- `page_refs` (kind = the entry's table, item_id = its id as text, sourcebook_id, page = the number printed on the page). 1,723 entries; custom items have none.
- Made by matching each name against the text of the six PDFs, inside the chapter it belongs to: the description's heading first, then the table row, and for NPCs the stat block. Armor pieces point at their armor's page. Page numbers only: no text from the books.
- Without a page (not found in their book): Large Bayonet, Shock Hand, Assaultron Claw, the NPCs Boomer, False Viper and Jagger Skirmisher, the qualities Lightning Quick and Targeting. Weapon and apparel mods aren't covered.
- New official entries need a row here (in a new migration) to get a link.

## Loot tables (3.3.0): migration 0051, `loot_tables()` in `catalog.rs`, core `loot.rs`
- `loot_tables` (id, name, category loot / publications / legendary / junk / places, sourcebook_id, page, dice "2d20" or "" for one that isn't rolled on, note, sort) and `loot_rows` (table_id, low, high, kind, item_id, quantity, label, note, mods, one_of, target). They replace the 17 `core_*_loot` tables and `wanderer_publications_loot`, which are dropped.
- A result is every row the roll falls in; with `one_of`, one of them (armor pieces by hit location). `kind` is the item's table, or caps / prewar (quantity in caps), materials, junk, text, table (roll on `target`), reroll.
- Written by `tools/loot/gen.py`, which holds the books' tables as text, looks every item up by name, and refuses a table with a gap or an overlap. 58 tables, 1,058 rows.
- Fixed on the way: melee and thrown weapons held the food table's ids; food 14 (Squirrel Bits); foraging 2, 13, 15, 17, 19, 20; beverages 15 and 27 (Blood Pack); armor 15, 16, 17; laser rifle and auto pipe rifle had no mods. Loot gives .45 ammo as 9+4CD where the ammunition table says 8+4CD; each keeps its own.
- Glowing fungus, Hubflower and Bloodleaf are text results: the core book has no entry for them.
- `LootTables::roll_on(id)` rolls on any of them, following results onto other tables and "roll again". An oddity roll of 15 (Magazine) therefore gives a background an actual magazine now.
- Not here: how many rolls a given place allows (scavenging locations, 4.2.0).
- Two magazine names corrected (Jerky Vendor, True Police Stories).

## Giving things to a character (3.4.0): `gifts.rs`
- `Db::give(character, &[Gift])` adds to what they have in one transaction: stacks merge, a thrown weapon is only added when they don't have it yet (`WeaponOnce`), caps and junk add up, anything without an item goes in misc.
- 0052_scrounger_notes: the core ammunition notes named the perk wrong (Scavenger is Scrounger).

## Recipes (3.5.0): migration 0053, `crafting.rs`, core `crafting.rs`
- `recipes` (what it makes as kind + item_id, station, complexity, skill, rarity, taught, fits, book and page), `recipe_perks`, `recipe_ingredients` (none: the complexity decides). They replace the 16 old recipe tables, `recipe_materials` and `repair_materials`; `character_recipes` (rare recipes found) replaces the seven `character_*_recipes`. Written by `tools/recipes/gen.py`: 619 recipes.
- Ingredients without an item (Hubflower, Antiseptic, ...) are `named` and looked for in misc.
- Ammosmith recipes aren't stored: `load_recipes` makes one (negative id) for each kind of ammunition up to rarity 5, custom ones included.
- `Db::craft(character, ingredients, gifts)` takes and gives in one transaction, or changes nothing.
- Fixed on the way: the five missing armor upgrades (Lighter Build, Pocketed, Deep Pocketed, Lead Lined, Ultra-Light Build, core p. 136); Laminated / Resin / Microcarbon Upgrade are synth materials listed twice and are no longer offered; Robobrain Arm melee 2.
- `CharacterRecord::recipes` is in exports and synced.

## Storefronts (3.6.0): migration 0054, `stores.rs`, core `store.rs`
- `stores` (one party's, with type, size, rarity limit, caps, price percentage) and `store_stock` (kind + item_id, mods on it, `for_item` for a loose mod, own price or none for the book's). They replace the original `storefronts` / `store_inventory`, which were never used.
- `load_goods` lists everything with its cost, rarity, type and book; `save_store` writes a store and all its stock.
- Prices and rarities were checked against the books' tables; fixed: Assault Rifle, Baton, Walking Cane, Plasma Grenade, Mutfruit Juice, Stimpak Diffuser, heavy combat arms, and core books and magazines (100 caps, rarity 3). Mega Sloth Meat has no rarity in the book and is 3 here. The book prints Synth Arm at rarity 4 and the rest of the set at 3; left at 3.

## Trading (3.7.0): migration 0055, `Db::trade`
- `stores` gains `visible` and `free` (both off), the keeper's haggling numbers (`haggle_target`, `haggle_critical`, `master_trader`) and `rev`, which goes up with each change. `save_store` answers with the new `rev`, or `DbError::Conflict` when someone traded there since the store was read.
- `trade` moves goods and caps both ways in one transaction, and refuses when either side is short. The store keeps what it buys and sells it at the book's price.

## Random encounters (4.1.0): migration 0056, `encounter_tables.rs`
- `encounter_tables` (`dice` is `1d20` or `deck`) and `encounter_rows`: a title, our own summary, `who` turns up (json; the comment in the migration says how to read it) and the table to roll on next (`target`, `times`). `encounter_decks` has the cards out, per party. The original `encounter_tables` was empty and is replaced.
- Sourcebook 100 is the GM's Toolkit: it has no items, so it isn't in `sourcebooks` and nobody can pick it for a party.
- A count with `~` is ours, where the book gives none; the page says so.
- The book's Glowing Sea table prints 17-18 and then 20: 19 counts with 17-18 here.
- The mole rat (core p. 348) was missing from the codex. Its id depends on how many custom creatures there are, so look it up by name.

## Scavenging (4.2.0): migration 0057, `locations.rs`
- `locations`: a party's places, and the books' (no `party_id`), which are only copied from (`copy_location`, with everything inside). `parent` is the place it's inside. Loot, problems and finds are json; the comments in the migration say how to read them.
- A loot line either rolls on its table or has `items` lying there (Wanderer's Guide lists them one by one); what's found is taken off the list.
- The Wanderer's Guide prints "2-4 rolls: 21 junk, +10 per AP"; here that's 1 to 3 rolls, 21 junk first and 10 each after.
- Winter of Atom gives its places no level or scale: level 0 becomes the party's on copying, and the scale goes by how long a search takes.
- The original `scavenging_locations` had only an id and is dropped.

## Settlements (4.3.0): migration 0058, `settlements.rs`
- `settlements.state` is `fallout_core::settlement::Settlement` as json (core has serde behind a feature that only the db crate turns on). New fields need a default, which `serde(default)` gives them.
- A settlement's stockpile is the row in `stores` with the same id; `Db::stores` leaves those out. Things move with `Db::trade` at 0 caps.

## Factions (4.4.0): migration 0059, `factions.rs`
- `factions.state` is `fallout_core::faction::Faction` as json. The books' factions are in the program (`KNOWN`, by `key`), not the database, so renaming one keeps its questions and ranks.
- Party NPCs (`npc_reputation`) and run settlements (`settlements.state`) keep reputations of their own.

## Ammunition (4.5.0): migration 0060
- `ammo.effects`: json list in the words weapon mods use (`parse_mod_effect`); anything it doesn't know is a note. Set for the books' syringes, arrows, bolts and tranquilizers. The Custom kinds have none until the player writes them (`set_ammo_effects`, sourcebook 2 only).
- `character_weapons.ammo_id`: the kind loaded, null for the usual one. `ItemDetails::weapon_ammo` works out what fits (a mod's caliber first, then `ammo_variants`) and ignores a kind that no longer does. Applied after mods, before the legendary effect.
- Data fixes: the crossbow shoots bolts; the Gatling Plasma uses plasma cores, which are no longer a kind of bolt.

## Store keepers (4.5.1): migration 0061
- `stores.keeper_npc`: "party:<uuid>", "creature:<id>" or "character:<uuid>"; `Db::store_keeper` gives the npc as they are now, or None once they're deleted. `keeper` keeps the name, so the GM can call them something else.
- Picking one copies their haggling (`NpcDraft::haggling`): CHA + Barter, or a creature's Mind + Other. Later changes to the npc don't change the store's.

## The GM's own tables (4.5.2)
- In `encounter_tables` / `loot_tables` with the books', as sourcebook 2, category "custom", sort 1000. `save_encounter_table` and `save_loot_table` refuse a book's table. One that another table (or a scavenging place) uses isn't deleted.

## Backgrounds (4.5.3): migration 0062
- Backgrounds that start with a thrown weapon now give one of it to throw.

## Custom ammunition (4.5.4): migration 0063
- `ammo.effects` for the Custom kinds, only where nothing was written yet. "Unreliable 2" is junk ammo's doubled Unreliable. "Against <who>: <mod effect>" changes damage or type for those targets only (pulse rounds, reworded in 0064): `fallout_core::against` reads it and the weapons table marks the number with an asterisk.
- `ammo_variants.effects`: what the pair changes on top of the variant's own (.38 in a .357). `ItemDetails::ammo_effects(usual, ammo)` gives both.
- `.45-70 Gov't` has none: it is the older custom .45-70, now a variant of the New Vegas one. Costs and rarities were left as they are.

## Vehicles (5.1.0): migration 0065, `vehicles.rs`
- `vehicles.data` is `fallout_core::vehicle::Vehicle` as json; sourcebook 2 is the player's own, and the only kind `save_vehicle` and `delete_vehicle` touch.
- `combat_combatants.kind` can be `vehicle`; its `vehicle` column is `Driven` as json (the fight's own copy).
- The Wanderer's Guide has no maximum fuel: 8, or 10 for aircraft, as in Royal Flush. Its APC says Enclosed under cover and Exposed under qualities (Enclosed here); its Vertibird has Exposed as cover, so it's in the qualities too.

## Owned vehicles (5.2.0): migration 0066
- `party_vehicles.owner_id` is null for the party's; deleting the character gives it back to the party. The trunk is the store with the same id, as with a settlement's stockpile, and `Db::stores` leaves it out.
- `Driven::owned` ties a fight's vehicle to it: `combatants` reads HP, injuries, fuel and "destroyed" from the vehicle, and `save_combatant` writes them back. If the vehicle is deleted, the fight goes on with its copy.
- `vehicle_mods`: the books' and the player's own. A vehicle has its own copy of a mod, so editing or deleting one doesn't change vehicles that have it.

## Specific junk (5.3.0): migration 0067
- `character_materials` (character, material name, quantity) and `parties.specific_junk`. Names, not ids: a version that knows more materials doesn't break an older one.
- Taking junk by rarity uses the generic part first, except in crafting with specific junk (`First::Known`). Lowering a total below what's known trims the largest pile.

## Specific junk in recipes (5.4.0): migration 0068
- `recipe_materials` (recipe id, material name, quantity) is empty: recipes without rows use the placeholders. Ammosmith recipes have the ammunition's id below zero, so there is no foreign key.
- `docs/junk-recipes.csv` lists every recipe with its materials. Write it again with `JUNK_CSV=<path>` and the ignored test `recipes_ask_for_specific_junk`. To put corrections in: a new migration that fills `recipe_materials` from the corrected file.

## Companions (6.1.0): migration 0069
- Thirteen codex NPCs at level 1 with the Companion keyword. A party's copy grows with `level_companion_to`: a trained dog's bite too, and a super mutant's Barbarian with Strength.
- `party_npcs.armor` is JSON with the numbers each piece had when it was put on. `dress_dog` and `undress_dog` move pieces between the owner's inventory and the dog; removing the dog gives them back.
- The dog armor has its whole names now (it was Helmet, Light, Medium, Heavy).

## After the fight (6.2.0): migration 0070
- `combat_combatants.grouped`: acts as one with the combatant it `follows`. Without it, following still means a companion or a vehicle on its leader's turn. `group_of` lists a group, its leader first. `remove_combatant` puts the next member in charge when the leader is taken out of the fight.
- `searched` and `rewarded`: the body has been searched, the XP given out. `combat_encounters.haul` keeps the finds as json, the same shape as a scavenging place's.

## On the road (6.3.0): migration 0071
- `travels`: journeys and camps as json, by `kind`. `Db::travels::<Journey>` and `::<Camp>`.
- `parties.parched` (the optional thirst rules; joined players get it with the party's status) and `characters.dehydration` (a bit for each symptom).
- Royal Flush's camping gear (p. 21), Critter Meat, and the desert camp visitors table (p. 22).

## Line endings in migrations
- sqlx stores a checksum of each migration's bytes and refuses a database whose applied migrations differ. Git on Windows may turn line endings into CRLF, so `.gitattributes` keeps `crates/db/migrations/*.sql` at LF everywhere, and a test checks it.

## Ore and treatment (6.4.0): migration 0072
- Seven ores in `gear` with no price or rarity, so no store stocks them, and the `wanderers_ore` loot table. `Need::Gear` lets `craft` spend them.
- `Db::treat` is all or nothing: the patient pays, the store's till gets the caps and its `rev` goes up, so an open store page can't write over it.

## NPC packs (7.1.0): migrations 0073 and 0074
- Sourcebooks 9 Hollywood Heroes, 10 Rust Devils, 11 Enclave Remnants, 12 Reilly's Rangers, 13 Mariposa Military Base: 52 characters, 17 creatures and robots, their weapons, ammunition, armor, food, gear, two weapon mods, a power armor system, a robot mod, four recipes, one damage effect and four qualities.
- Reprints that aren't added again: Bloatfly and Mongrel Dog (core); robot armor, Mr. Handy Buzz Blade, Gauss Pistol, Plasma Caster and its mods, Dynamite, the Vertibird and its rules, Delay, Recoil, Surge (Wanderer's Guide); Arc (Settler's Guide). The Tesla Rifle is added, since the pack's does 5CD and the Settler's Guide's 4CD. The Shovel stands next to the custom one.
- 0074: 15 places (three with zones inside) and four encounter tables. New creatures and items get their ids from the database, so the JSON goes in with @names@ that the last lines of the migration replace.
- Ammunition found by combat dice in the packs' loot tables is stored as the average.
- `tools/android/empty.sql` lists both migrations as applied: without any game data they have nothing to hang on to.

## Quest books (7.2.0): migrations 0075 and 0076

- 0075: sourcebooks 14 (Astoundingly Awesome Tales 1-5), 15 (Into the Abyss) and 16 (One Last Visit), 25 characters and 15 creatures, the weapon quality Aquatic, 7 weapons, 7 pieces of armor, 18 kinds of food and drink, 2 items and the Waterproofing robot mod. Safe to run twice; characters have fixed ids. It also fills in the effect of the Wanderer's Marine Wetsuit and Marine Tactical Helmet, which only Into the Abyss prints, if it's still empty.
- 0076: 36 places (five of them with others inside, two of those two deep) and 3 encounter tables, made like 0074.
- Not added again, since an earlier book has them: Yao Guai, Raider, Raider Scavver, Deathclaw, Sentry Bot, Laser Turret 3-Shot, Wastelander, NCR Trooper, Protectron, Super Mutant, Mirelurk, Mirelurk Hunter, Feral Ghoul, Feral Ghoul Stalker (Wanderer's), Bloatfly, Radroach; radroach meat, irradiated blood, dirty water, beer and whiskey; the marine gear.
- The Warhorse armor's built-in weapons are weapons of their own with no weight or price, because the book prints none.

## Map packs (7.3.0): migrations 0077 and 0078

- 0077: sourcebooks 17 (Map Pack 1: Vault) and 18 (Map Pack 2: Wasteland Locales), 14 characters and 4 creatures, Kay's Cutter, the Better Place gas grenade and the Orb.
- 0078: `locations.map_page`, the page of a place's map in its own book; 26 places and 2 tables. A thing lying in a place can have `"dice"` ("8+4CD") that are rolled when it's found, instead of `"quantity"`. Three places of 0076 now use it, and the West-Tek security cabinet no longer rolls for more than it holds.
- Not added again: Protectron, Machine Gun Turret Mk I and 3 Shot, Vault Dweller, Feral Ghoul, Laser Turret 3-Shot, Deathclaw, Knight, Radscorpion.

## Campaigns (7.4.0): migration 0079

- `campaigns`, `campaign_nodes`, `campaign_links`, `campaign_entries` and `campaign_log`. Deleting a party leaves its campaign (`party_id` is set to null); deleting a campaign or a node takes everything in it along, but a log line only loses its node.
- `Db::save_campaign_changes(before, now)` writes only what differs, in one transaction, so the builder and the main program can be open together, and undo is saving an older version.
- `Db::add_npcs` and `Db::stage_fight` put NPCs in an encounter: the encounter page and the builder both use them.
- Tests on a real database: `campaigns_come_back_as_they_were`, `a_campaign_outlives_its_party`, `fights_are_staged_for_a_party`.

## Publications (8.4.0): migration 0080

- 95 perks (ids 205-299, the magazine's id less 5) with the requirement `["Magazine"]`, worded as what they do once learned, and their pages. A magazine's own `eff` is still what it does once.
- `publication_perks`: which perk a publication teaches. A rare book was matched by its effect, which is the perk's name.
- `character_reading` (character, perk, level read at) replaces `character_publications_read`, which nothing ever used. A rare book stays read. A magazine counts only while they're at that level, so nothing has to be cleared when they go up, and going back down brings it back.
- In character files it's `reading`, left out when it's empty.
- Tests on a real database: `publications_teach_and_are_remembered`, and `publications_are_read_and_learned` on the server.

## Stores on the web (8.7.0): migration 0081, `web_stores.rs`

- The server has its own copy of the stores. `store_text` is what goes there, without sold-out lines. Until 8.15.0 that was only the open ones, without the GM's part.
- `web_stores.agreed` is the store as both sides last had it. `with_trades` adds what differs there since then (caps, and how many of each thing) to the store as it is here; everything else is the GM's. It's saved together with the new `agreed`, so nothing counts twice.
- Settlements' stockpiles and vehicles' trunks don't go up: `Db::stores` leaves them out.
- Tests on a real database: `players_trade_in_stores` and `stores_and_trades_both_ways` on the server.

## Companions on the web (8.8.0): migration 0082, `web_companions.rs`

- The server has its own copy of the party's NPCs. `companion_text` is what goes there. Until 8.15.0 that was without the notes, reputations and which codex NPC it was.
- `web_companions.agreed` is one as both sides last had it. `with_play` adds the HP lost or healed, Luck and injuries since then to the one here. Level, stat block, perks and points to spend go together: taken over, unless they changed here too.
- Vehicles have nothing to bring back, so they go up as they look to players (`fallout_net::web::PartyPage`), into `party_pages` in the server's `accounts.db`.
- Tests on a real database: `companions_go_with_their_character` and `companions_and_vehicles_go_along` on the server.

## Hit locations (8.8.1): migration 0083, `hit_table`

- Creatures have no columns for resistance by location; where the book gives it, it's in `dr_note` ("Face: 1 Phys. DR"). Fights read it from there (`fight::noted_resistance`, 8.25.2), in the app and on the web: a mirelurk's face, a synth's torso, a robobrain's head. A creature of your own can have such a note too.
- `compare.rs` (8.25.3): `character_changes` says in words what differs between two versions of a character. Each part names the keys of the character file it speaks for; a key nobody speaks for shows up as "other", so a new field is never left out silently, but give it words.
- `weapon_rows` (8.26.0) fills `Why` by comparing `WeaponStats` before and after each mod, ammo and legendary effect, and adds one line per perk from `fallout_core::weapon_perks`. A new weapon perk goes in there, with its name: `weapon_bonus` is their sum.
- `Change::Copy` (8.26.0) duplicates a weapon, a piece of apparel or a robot module; copied apparel isn't worn or on a frame.

- `npc_creatures` and `npc_characters` say what kind of body one has, by `HitTable::name`. The books' all have one (`every_npc_has_a_body` checks it); the GM's own can be NULL, which is guessed from name, group and keywords (`NpcDraft::hits`). Copies made before 8.8.1 (party NPCs, fights) are guessed too.
- Humanoid, quadruped and flying insect are core p. 28, Mister Handy core p. 54, Securitron the Settler's Guide. The books have none for the rest: those are ours.
- `InjuryKind::of` says what an injury there does (claws, stinger and limbs as arms; wings, fins and tails as legs; face, eye and sensor as the head). `special_injury` has ours: antennae (a frenzy) and a fusion core (the Self-Destruct).

## Action points on the web (8.10.0): migration 0084, `web_ap.rs`

- The server's own `parties.ap_players` and `ap_gm` are in use now. `web_ap` is what they were when both sides last agreed; `with_ap` adds what was done on the web since. It's saved together with the new `web_ap`, so nothing counts twice.
- With no row in `web_ap` yet, the desktop's are the ones that count.
- `Db::party_ap_max`: six, and one more with Inspirational, as `party_ap_max` in the app.
- Tests on a real database: `the_gm_runs_a_party` and `action_points_both_ways` on the server.

## Fights on the web (8.11.0): migration 0085, `fight.rs`, `web_fights.rs`

- `fight.rs` has the rules of the fight page, for the desktop app and the server: whose turn it is, groups, initiative, what a hit does (`Blow::land`), what somebody can attack with (`Arm`) and how hard that is.
- A `Fight` is an encounter with its combatants, zones and ranges. `fight_text` is what goes back and forth; the server keeps that text in its `accounts.db` (`fights`), not in `combat_*`. An empty one was deleted on the web, until the desktop app has heard.
- `web_fights.agreed` is one as both sides last had it. `with_moves` adds what was done there since: HP and Luck as differences, injuries one by one, the turn as a whole. It's saved together with the new `agreed`.
- `Db::codex` is every NPC, for the server's `codex` table. It's not in the game data, which players get.
- Party NPCs who follow nobody go up as well now, without an owner. `companions` on a sheet only has a character's own.
- Tests on a real database: `the_gm_runs_a_fight` and `fights_both_ways` on the server.

## Settlements and factions on the web (8.12.0): migration 0086, `settle.rs`, `web_places.rs`

- `settle.rs` has what the settlement page does around `fallout_core::settlement`: the end of a day with its loot, eating from the stockpile, what building takes, trading, cashing out, the attack. The desktop app and the server use it.
- A `Town` is a settlement with its stockpile. On the server both are in `game.db`, in the tables they have here; `settlements`, `factions` and `stores` never go into players' game data. One deleted there is in `deleted_places` of `accounts.db` until the desktop app has heard.
- `web_places.agreed` is one as both sides last had it. `with_news` and `with_deeds` add what was done there since, with `pieces::merged` as for fights. If a day ended on both sides, the one here counts, since a day changes nearly everything.
- Tests on a real database: `the_gm_runs_a_settlement`, `the_gm_runs_a_faction` and `places_both_ways` on the server.

## Rolls and places to scavenge on the web (8.13.0): `finds.rs`, `casting.rs`, `scavenge.rs`, `web_tables.rs`

- The rules of three desktop pages, for the server too: `finds.rs` is what a loot roll turned up and what giving it adds to a character, `casting.rs` who's in an encounter and how many, `scavenge.rs` places to scavenge. No new migration here.
- `GmTables` is what the web's GM pages roll on and players' game data never has: the GM's own loot tables, the encounter tables, the books' places. The server keeps it as text in `accounts.db` (`gm_tables`), like the codex.
- A place to scavenge and the encounter deck are two more `PlaceKind`s in `web_places`. `with_searches` adds up searches and finds, `with_draws` the cards. A deck's id is its party's.
- One place can be inside another, so outer ones go first (`outer_first`). Syncing deletes one at a time (`delete_location_only`), and what was inside is by itself then: it's deleted next, unless somebody went on with it.
- What was rolled on the web's rolls page is in `accounts.db` (`rolls`) and isn't synced.
- Tests on a real database: `the_gm_rolls_on_the_tables`, `the_gm_runs_a_place_to_scavenge` and `places_to_scavenge_both_ways` on the server.

## The GM's pages in a browser (8.14.0): `game_data.rs`, `net/src/gm_sync.rs`

- `gm_data` is `game_data` with what only a GM gets (`FOR_GM`): the codex, the encounter tables, the books' places and the GM's own loot tables. The desktop app sends it when `gm_data_rev` changes. On the server it's a file of its own, `gm_game.db`, with its version in `accounts.db` (`gm_game`); `/api/gm/game-data` serves it. No new migration here.
- `GmSync` fills the browser's database with the fights, settlements, factions, places, decks, party NPCs and action points from `/api/gm/app`, and sends what's different. What both sides had last is in the tables the desktop app uses for that, under the host `gm`.
- `run.rs` has what each kind is (`Run`), for `web_sync` and `gm_sync`. The two go about it differently: the server forgets what the desktop app deletes, but notes what a browser deletes until the desktop app has heard.
- With no change of its own a side takes the other's as it is (`adopt`). Putting the two together every time could send small differences back and forth for ever.
- Everything the GM runs is in the browser by now. (Travels, vehicles and extended tests are since 8.18.0, items since 8.19.0, the codex since 8.20.0, tables since 8.21.0, vehicle models since 8.22.0, campaigns since 8.23.0.)
- Tests on a real database: `a_gm_gets_the_codex_and_the_books_places_too`, and `the_gm_s_browser_and_the_desktop_app` on the server.

## Party NPCs and stores from both sides (8.15.0): migration 0087, `net/src/run.rs`

- Both are `Run` now, like fights: either side makes, changes and deletes them. Before, the desktop app decided which there were, and took the rest off the server.
- `web_stores` and `web_companions` keep their row when the thing is deleted here (0087), until it's gone on the web. Without it, the one there looks new and comes back.
- `store_text` and `companion_text` have more in them; what's new has defaults that read as an older version's, so what's only here isn't taken for deleted there.
- `with_trades` and `with_play` take each field that was changed on one side only. A line of stock with only another price (`repriced`) is still the same line: `Stock::key` has the price in it.
- `Fellow` is a party NPC with its reputations. Those are only added or changed, never taken away: a row can be missing because its character isn't there yet.
- What a dog wore goes back to its owner where it's deleted (`remove_party_npc`), and to the other side with the character. So the other side uses `drop_party_npc`.
- Someone who follows a character that isn't in the party stays off the server (`Run::left_out`).
- Players get neither the closed stores nor the notes: `shops::list` and `store_for` look at `visible`, and `ShopView` and `CompanionSheet` have no notes in them.
- Tests on a real database: `the_gm_s_browser_makes_party_npcs_and_stores`, `stores_and_trades_both_ways` and `companions_and_vehicles_go_along` on the server.

## The GM's own items (8.16.0): migration 0088, `db/src/own_items.rs`

- They're rows in the same tables as the books' (`weapons`, `apparel`, `consumables`, `ammo`, `gear`, `robot_modules`, `weapon_mods`, `apparel_mods`), as sourcebook 2. The mod tables have no sourcebook: there, an own one is one with a negative id.
- New ones get a random negative id (`own_id`, 52 bits). A positive one would take the next id, which a later migration gives to a book's item on everyone else's computer. So nothing may take a negative item id for "none". Ammosmith recipes have the negative id of their ammunition: `ammosmith` keeps that for ammunition whose id is negative already.
- `ItemDraft` (serde) is any item with all its parts: `item_draft` loads one, `save_item` writes it, `delete_item` refuses while a character, store, trunk, loot table, weapon or recipe has it. Only the GM's own can be changed or deleted.
- `own_items.secret`: only the GM hands it out. `ItemDetails::secret` has them; the players' lists leave them out (`Rulebook::catalog(gm)`, `items_window::kept_back`), and `load_goods` gives them no rarity, so no roll finds them. It's a spoiler guard, not a lock: the game data a player's browser has does contain them.
- Names are unique within a kind, but not among mods: NPCs' drops and thrown weapons are found by name. An older one that shares a book's name can still be saved under it.
- A thrown weapon is its own ammunition (`Shots::Itself`): a row in `ammo` with the same name, renamed and deleted with the weapon.
- `parse_string_list` reads a quote written as `\"`.
- Tests on a real database: `copies_of_items_are_the_same_as_the_item`, `a_weapon_of_the_gm_s_own`; the page: `making_a_weapon`.

## Players' items (8.17.0): migration 0089, `db/src/item_requests.rs`

- `item_requests` has what players ask for (`ItemDraft` as JSON, state waiting / approved / declined, the GM's words). It's in `KEPT`: the host's database has those of a joined game, the web server's those from browsers. Answers are kept 60 days; a player has at most 20 waiting.
- `ask_item` takes off what this database doesn't know (`trim_item`) and gives the item its id at once: its own, when it has one that's free here, so that a character who carries it already is right later. `save_item` makes a new item with that id. Saving twice is one item.
- `own_items.party_id`: in that campaign only, NULL is every one. `ItemDetails::offered` is asked wherever something is chosen (`items_window`, the terminal's lists, `Rulebook::catalog` and `fits` with a party), mods too. `load_goods` gives them no rarity: no roll finds them. The column has no foreign key, since not every copy has the party.
- `items_for(party, player)` is what a player's app needs: what they can choose, and whatever their characters have, secrets too. `take_items` writes it with the same ids. On the LAN (`into`) the items belong to the local party that stands for the game, and what the GM took away goes, unless someone has it. A book's items are never changed by it.
- Tests on a real database: `a_player_s_item_and_the_gm_s_answer`, `host_and_player_stay_in_step`, `a_player_makes_an_item`, `item_requests_both_ways`; the pages: `making_a_weapon`, `a_new_character_from_the_join_page`.

## Vehicles, travels and extended tests from both sides (8.18.0): migration 0090, `db/src/web_road.rs`

- Three more `Run`s and `PlaceKind`s: `Car` (a party's vehicle with its trunk), `Trip` (a journey or a camp), `Trial` (an extended test with its attempts). What was agreed is in `web_places`.
- `extended_tests.uid` is an extended test's id everywhere; `id` is only this database's number, and isn't in the text.
- `with_rides` adds up HP, fuel and miles, `with_attempts` effort, breakthroughs and minutes. A journey or camp changed on both sides is one side's as a whole.
- A party's own vehicle in a fight: its condition is only in the vehicle. `fight_text` leaves it out and `refresh_owned` puts it back, on the server too (`fights::load`, `Stage::keep`). With it in both, a hit arrived twice. So vehicles go before fights.
- A vehicle whose owner isn't in the party stays off the server (`Run::left_out`), as companions do.
- `PartyPage` and `/api/sync/pages` are gone: the sheet reads vehicles from the game database. Migration 0009 of `accounts.db` drops the table.
- The thirst rules (`parties.parched`) come from the desktop app, so the browser can't switch them.
- Tests on a real database: `on_the_road_both_ways` on the server, `the_open_one_takes_over_what_the_web_did` (twice) and `there_and_a_night_out` for the pages.

## Custom items changed on the web (8.19.0): `db/src/item_changes.rs`

- No migration of the game database; `accounts.db` has `item_changes` (0010).
- An `ItemChange` is one step: the item before and after, as `every_own_item` has it. A thrown weapon's ammunition is in it with its id, so it's the same one on every side.
- `take_item_change` does a step, and done twice it's the same as once. `item_over` puts two versions together; `save_item_over` uses it when an open item was changed meanwhile, in the desktop app too.
- `drop_other_items` takes deleted items out of an open browser's database (`PlayerSync::take`), unless something there has them.
- Tests: `custom_items_from_the_browser` on the server.

## The codex changed on the web (8.20.0): `db/src/npc_changes.rs`

- No migration of the game database; `accounts.db` has `npc_changes` (0011).
- An `NpcChange` is one step on one NPC: before (none: new) and after (none: deleted). It does the same to a database (`take_npc_change`) and to the server's `codex` (`apply`), and done twice it's the same as once.
- `save_npc` keeps the id of an NPC that isn't here yet. Creatures made on the web have a random id below 0, characters a uuid (`NpcDraft::with_id`).
- `NpcDraft::tidy` is the draft as the database gives it back: fields the other kind has are dropped. A new column has to be there too; `npcs_from_the_web` in `real_db.rs` compares them.
- `save_npc_over` keeps what changed elsewhere while the NPC was open. `take_npcs` makes an open browser's own NPCs the same as the server's.
- Tests: `custom_npcs_from_the_browser` on the server, `npcs_from_the_web` in the database, `npcs_on_the_web` and `npcs_on_the_desktop` for the page.

## Tables changed on the web (8.21.0): `db/src/table_changes.rs`

- No migration of the game database; `accounts.db` has `table_changes` (0012).
- `OwnTable` is a loot or an encounter table. A `TableChange` is one step, for a database (`take_table_change`) and for the server's `GmTables` (`apply`).
- The dice and the results of a table are one thing when two versions are put together (`over`): ranges for 2d20 make no sense on 1d20.
- `tidy` is the table as the database gives it back; `tables_from_the_web` in `real_db.rs` compares them.
- Tests: `custom_tables_from_the_browser` on the server, `loot_tables_of_their_own` and `encounter_tables_on_the_web` for the pages.

## Vehicle models and party rules changed on the web (8.22.0): `db/src/gm_changes.rs`

- No migration of the game database; `accounts.db` has `gm_changes` (0013).
- A `GmStep` is a model (`OwnModel`: a vehicle or a mod) or a rule of a party (`PartyRule`). `take_gm_change` does one; the server does those it still has again after the desktop app's game data and after its parties, which bring the old ones.
- The models are in the game data that everyone gets, as before.
- Tests: `custom_vehicles_and_rules_from_the_browser` on the server, `vehicles_of_their_own` for the page.

## Players and parties made on the web (8.24.0): `db/src/web_owners.rs`

- No migration. Two more kinds of `GmStep`: `Player` and `Party`, each with what it `was` and what it is `now`.
- `sync::owners` deletes what the desktop app doesn't list. Not what `GmStep::makes` says was made here and the desktop app hasn't heard of.
- After any step the desktop app sends its players and parties again, so that a name it refused goes back on the server.
- A party from the web gets its row in `web_ap` at once. `remembered_parties` reads those too, so it's online even when the app closed before saving its settings. Taking a party offline removes the row (`forget_ap`).
- A round looks up which parties are online after it took the steps: a character that was put in the new party already would be taken off the web otherwise.
- Tests: `players_and_parties_from_the_browser` in `tests/sync.rs`, `the_gm_s_players_and_parties` in `tests/web.rs`.

## Campaigns on the web (8.23.0): `db/src/web_campaigns.rs`

- No migration: what both sides last had is in `web_places` (kind `campaign`), and one deleted in a browser is in the server's `deleted_places`.
- A campaign is a `Run` like a settlement, as the text of its whole `Outline` (`campaign_text`, sorted by `Outline::tidy`). The model's enums are written as in the database.
- `with_pages` puts two sides together row by row, and a row field by field and answer by answer. Changed beats deleted, and what's kept that way brings back what it's in. The result has to be `sound` (nothing in something that isn't there, or in itself), or this side's is used as it is.
- `party_id` can be null, unlike everything else that's a `Run`. `Run::without_party` lists those. In `web_sync` they, and those that went to a party that isn't online, are taken off the server, after taking over what was written there. In `gm_sync` a campaign whose party is gone isn't a deleted one.
- The server drops campaigns without a party when parties leave (`owners`). Left there, one couldn't come back later.
- `campaigns()` and the log are in the order of their ids (uuid v7, by time), because `created` isn't sent.
- Tests: `web_campaigns::tests`, `campaigns_both_ways` on the server.
