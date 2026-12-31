# fallout_core: notes

`crates/core` is the rules engine: no UI, no db, no dependencies. The db layer
loads rows and builds a `CharacterFacts`; frontends call into it.

| module | what it does |
|---|---|
| `attribute` | SPECIAL attributes, `Special` value container |
| `special` | preset arrays, custom 40-point buy, origin limits (super mutant / nightkin), gifted + intense training |
| `skills` | skill ids and governing attributes, tag slots from traits, per-skill max, point pool, tag overflow |
| `skill_plan` | skill page state: tag slots (trait slots first), ranks, point pool, maximums, tag overflow refund |
| `perk_filter` | the filter boxes on the perk page |
| `crafting` | recipes: materials by complexity, who knows them, difficulty, Ammosmith and Super Duper |
| `store` | stores by type and size: what they sell, caps, rolling stock, availability, prices |
| `encounter_tables` | random encounter tables and the encounter deck: rolling, following on, how many, XP budgets and difficulty |
| `scavenging` | places to search: scales, kinds, loot by degree, level, obstacles and hazards |
| `faction` | reputation: the books' factions and places, what counts for and against, the test, asking for help |
| `settlement` | settlements: what can be built, a day's numbers, the end of the day, trade, reputation |
| `trade` | what a character can sell, a quarter of the value, haggling, Cap Collector |
| `dice_pool` | skill tests (successes, criticals, complications, AP) and combat dice |
| `dice`, `loot`, `inventory` | seedable dice, quantity expressions (`10+5CD`), the loot/oddity/outcast tables, and the starting inventory a background builds |
| `equipment` | the best apparel loadout: layering rules, robots, resistance per limb |
| `derived` | staggered bonus, carry weight, DR, HP, LP, defense, initiative, melee damage, xp curve, perk slots |
| `perks` | parses the db's `reqs`/`limits`, rank level math, `check_take` (returns *why* a perk is blocked), description rendering |
| `choices` | turns `alt_id` links into explicit "pick one" groups |
| `creation` | origin page state: name, level, origin, ghoul checkbox, trait picks, "can we move on" |
| `origin_traits` | forced traits vs. pick-two lists for an origin, selection validation |
| `facts` | `CharacterFacts`, `OriginKind`, limb sets |
| `ids` | trait / perk / origin ids the rules depend on |

## Things in the real db that differ from the spec

* **Perk `reqs`** is `["endurance: 7"]` JSON, but 21 perks store a bare `[Book]`
  (not valid JSON). Parsing is tolerant, so it is read as "book required".
* **Perk `limits`** uses `"Not a Robot"`, `"Not a Ghoul or Robot"`,
  `"Not Immune to Rads"`, `"no companion"`, `"no Daring Nature perk"` (the spec
  says `robot` / `ghoul` / `rads` / `companion`). Perks 158 and 159 have `{}`.
  Both spellings are accepted.
* **Spec says trait 13 gives +1 rad DR.** Trait 13 is Good Natured; Rad Sponge
  is 22. The engine uses 22. Please confirm.
* The ghoul trait (id 2) is named "Necrotic Post-Human" in the db.
* **`characters` has no `level` column.** `xp_to_next_level(level, xp)` needs the
  level, so either add a column or define how it is derived.
* The real db has tables the spec does not mention that matter for the schema
  cleanup: `party_membership` (alongside `characters.party_id`),
  `character_special_gifted`, `character_special_training`,
  `character_publications_read`, `loot_tables` and `loot_rows`.
* The real foreign keys on the per-character tables have no `ON DELETE CASCADE`.

## Perks (0.1.5)

* `perks::perk_kind` recognizes the five perks that need a decision;
  `invalid_taken` lists taken perks that no longer qualify
* `SkillPlan` gained Tag! slots (`add_perk_tag`, `remove_last_perk_tag`),
  Skilled selections (`add_skilled`, `remove_skilled`) and `set_intelligence`
  (the pool can go negative when Intelligence drops)

## Rule decisions to check

* Ghouls are immune to radiation but not poison; robots and super mutants
  (including nightkin) are immune to both. The spec only mentioned "robots or
  mutants".
* Tagging a skill that would end up over its max removes only as many base
  ranks as needed (`tag_overflow`), not always 2.
* `Perk 3` (Adrenaline Rush) is blocked at 10+ STR with a reason string.
* Books: `Requirement::Book` is checked against
  `CharacterFacts::book_perks_unlocked`. `Requirement::Magazine`
  is checked against `magazine_perks_unlocked` (8.4.0): only what was read at the
  level they're at.
* Origins with several trait rows (Survivor 6, NCR 11, Tribal 15) make the
  player pick two (confirmed). See `origin_traits`. A ghoul (checkbox or the
  Ghoul origin) gets the ghoul trait *instead of* the origin's traits, so there
  is nothing to pick (this follows the spec; an earlier version added it on top).
  `creation::OriginDraft` holds the origin page's state and its rules.

## alt_id choices

`resolve_choices(rows, kind)` was prototyped against every row of
`background_apparel`, `background_weapons`, `background_consumables` and
`background_robot_modules` before being ported; the unit tests use real rows
(Mercenary torso-or-limbs, Protectron factory body, Nurse Handy, Nukatron
4-or-2). Patterns handled: pair, loop, shared-target bundles, one item listed
once per alternative, a universal item vs. one pick from each of several pairs,
and stackable quantities.

Not handled yet: a weapon with several mods that is *also* part of a choice
(the mod duplicate rows like 90/91 are fine as fixed rows).

## Not verified

Nothing has been compiled: the environment I wrote this in has no Rust
toolchain. Run `cargo test -p fallout_core` and send me any errors.

## Perk effects (0.5.4): `perk_effects.rs`
Perks that depend on hp, junk, what is worn, or the weapon in hand. Plain stat additions stay in `derived.rs`.
- `CharacterFacts` gained `current_health: Option<i32>` (None = full) and `junk: u32`.
- `effective_facts`: Adrenaline Rush sets STR to 10 while current hp < max hp. Sheet and weapon table use it.
- `defenses(facts, worn)`: per-limb P/E/R = apparel + base perk DR + Nerd Rage (hp < 1/4 max, +rank P and E) + Junk Shield (min(rank, junk/5)) + Ironclad (any armor worn, not power armor; 8.26.0) + In Shining Armor; poison adds Funky Duds 5/8/10 (full set). Junk Shield, Barbarian, Evasive and Ninja stop in power armor, Evasive also while encumbered.
- `CharacterFacts` has `power_armor`, `encumbered` and `full_set` (8.26.0). `ItemDetails::geared` fills them from what's worn and carried: anything that shows resistances or weapons has to call it (`Rules::facts` does).
- "Full set" = one type of armor ("Leather, Sturdy") on every location that type has a piece for in the data, among those the character has.
- `situational(facts)`: what perks add only against some enemies or at some moments, in words.
- Radicool and Overly Generous count quarters of the maximum HP as it is now, with the radiation taken off, like Nerd Rage.
- `for_perks` and `after_healing` (`consumables.rs`): what perks change about food, drink and RadAway. The foods are listed by name; `perks_know_the_gear_and_the_food` checks that each is in the data.
- Not applied: Life Long Best Friends, Nuke-the-Man! and Advice from Married Men count for whoever learned them, not for the whole party, since a player's copy doesn't have the others' perks. Slow Metabolizer and Dromedary: using food doesn't move hunger or thirst. All Night Long and Happy Camper: no time of day or campfire. Fusion core charges aren't tracked.
- In Shining Armor: "Metal ..." pieces +2 energy on the limbs they cover (rank 1); eyewear named sunglasses/glasses/goggles/shades +1 energy on the head (rank 2). Perk id 200 is not in the supplied db.
- `weapon_bonus(facts, WeaponInfo)`: extra CD, vicious, piercing, rate, remove-unreliable. Iron Fist's rank-1 die is in `derived` already. Rifleman gives +rank CD, and at rank 2 also +1 piercing. Gunslinger/Rifleman are guns only. Fire and bladed weapons are recognized by name.
- Junk weighs `JUNK_WEIGHT` (2) each, halved (rounded up) by Pack Rat.

## Forced origin traits (0.7.0)
`trait_options_for(origin_id, rows, is_ghoul)`: origins 18 and 19 always grant trait 31 and 40. The player picks one more from the rest (two traits in all, like the other multi-trait origins); with only one other trait both are granted. Ghouls are unchanged. Table: `FORCED_ORIGIN_TRAITS`.

## Weapon mods (0.7.5): `weapon_mods.rs`
`parse_mod_effect` reads a mod effect string; `apply_mod(&mut WeaponStats, effects, &EffectNames)` applies one mod. Damage never drops below 1, rate below 0; range moves along C, M, L, X (reach is left alone). Gains add to an existing value, losses subtract or remove. `show_with_value` fills "X" placeholders.

## Record helpers (1.2.0)
`CharacterRecord::facts(perk_name)` and `CharacterRecord::plan()` build the rules facts (current health and junk included) and the restored skill plan from a saved record; the campaign page uses them for every party member.

## Consumables (1.4.0): `consumables.rs`
`use_consumable(info, health, full, rads, gained)` (`full`: maximum HP before rads; `gained`: rads from `irradiated`) -> new health and rads: cured first ("-4RadDam", "Heals 2 Radiation damage"), then healing up to what the rads left allow, then the new ones; a lasting `NewEffect` for rules-text effects (unless the duration is instant, when they become one-time notes). "+N HP" effects count as healing; "+N MaxHP" does not. Duration codes: I instant, B brief, L lasting, anything else until ended.

## Mod slots (1.6.0): `mod_slots.rs`
`build_slots(listed, available)` merges an item's listed slots with the slots of its available mods (id order). `carried_for_slot` filters carried mods to one slot; `attached_in_slot` finds what is on it. `CarriedMod { mod_id, for_id, quantity }` lives on `CharacterRecord.weapon_mods` / `apparel_mods`.
- 1.6.1: `ModEffect::SetSkill` ("Weapon type becomes X"; `WeaponStats.skill`, used by the weapons table), `AllowsSlot` ("Allows X mods"; `closed_slots`) and `AddsWeapon` ("Add X weapon"; `weapon_added_by`). `Skill::from_name`.
- 1.7.2 `needs.rs`: `Need` tracks and their states, `Needs { states, fatigue, exposure }` with `step` (worse into starving / dehydrated / weary / exhausted gains 1 Fatigue), `end_of_scene`, `sleep`; `fatigue_hp_loss`. `consumables.rs`: `roll_addiction(rng, doses, rating)` (one combat die per dose; Effects >= rating is addicted).
- 1.8.1: `can_wear_power_armor` (robots, super mutants and nightkin can't; the general `usable` still keeps power armor out of normal apparel). `ConditionMods` on `CharacterFacts.conditions` (`condition_mods`: well rested +2 max HP; "+/-N Carry Weight", "+N max HP", "Gain N Fatigue" from diseases and active effects) feeds `max_health` and `max_carry_weight`. `addiction_rules` (Party Boy/Girl immune to alcohol; Chem Resistant 1 one die fewer, 2 immune to chems; Blood Cleanser re-roll), `addiction_cure` (all / one), `is_alcoholic`.
- 1.8.2: `legendary_mod_effects` turns the unconditional parts of a weapon legendary effect into mod effect strings for `apply_mod` (Incendiary, Irradiated, Mighty, Penetrating, Plasma Infused, Poisoner's, Powerful, Rapid, Staggering, Two-Shot, Violent's +2CD, Wounding). Conditional parts stay as text.
- 1.8.4: `max_health` adds 1 for each level after the first.

## The GM's own tables (4.5.2)
- `custom_tables`: totals of any number of d20s, spreading results over them by chance, and what's off with the ranges. `EncounterTable::d20s` is how many it rolls (the books' roll 1).

## From an npc (4.5.3)
- `SpecialAssignment::suggest` scales an npc's S.P.E.C.I.A.L. above the minimum down to the 40 points; `SkillPlan::suggest` takes their tags (highest rank first) and spends points where most is missing. Both stay inside the rules and leave what's over to spend.

## Vehicles (5.1.0): `vehicle.rs`
- `Vehicle` is a stat block, `Driven` one in a fight (fuel, crew, how it's being driven). HP and injuries stay with the combatant and are passed in.
- Royal Flush's rules (pp. 28-34) wherever it and the Wanderer's Guide (pp. 127-131) differ: passengers are only hurt by an injury on an Effect, a hit engine leaks fuel instead of burning, an explosion at 0 HP needs an Effect. From the Wanderer's Guide alone: Ram Through and Watercraft.
- What an injury does goes by the location's name (`Part::of`). `rules::RULES` has the vehicle rules in `Section::Vehicles`; `Rule::book` says which book a page is in.

## Owned vehicles and mods (5.2.0)
- `vehicle::Owned` keeps the vehicle as it came and its mods apart; `built` puts them together. Change mods with `change_mods`, so more HP or a smaller tank carries over.
- A mod's effects are lines read by `Change::parse`: "+1 Speed", "3 Speed", "Gain Rugged", "Lose Exposed"; anything else is a note.
- `trip` remembers the miles driven since the last point of fuel. Five bottles of liquor are 1 fuel.

## Specific junk (5.3.0): `junk.rs`
- A character's three totals (`junk`) always count everything; `materials` says what part of them is known. Generic is the difference, so switching a campaign either way loses nothing, and stores, trunks and settlements keep working with the totals.
- 33 materials: the Wanderer's Guide's (p. 126) plus coal, iron, crystal and gold, which its own item table uses. 123 junk items with what they break down into (`parts`; more than one way for some).
- `crafting::have` only counts known materials while the party plays with specific junk (`CharacterRecord::specific_junk`, read with the character).

## Specific junk in recipes (5.4.0): `recipe_junk.rs`
- The books give only amounts by rarity. `ROWS` guesses which materials from the workbench, category and name (first match counts) and shares the book's amounts out over them. They are placeholders.
- `Recipe::specific` (from `recipe_materials`) replaces the placeholder for one recipe. `needs(torso, specific)` and `repair_needs(station, rarity, specific)` give `Need::Specific` instead of `Need::Material`.
- Super Duper gives back half of each rarity, from the materials used.

## Companions (6.1.0): `companion.rs`
- `KINDS`: which companions each perk gives and the origins they're for. "Wastelander" is taken as survivors, Minutemen, NCR, tribals, couriers, the Three Families, Followers and Vipers. The others can still be picked.

## GM helpers (6.2.0): `rewards.rs`, `leavings.rs`, `hazards.rs`
- `rewards`: XP for quests and challenges by level. The book prints 1640 for a major quest at level 11; every other row is double the minor one, so it's 2640 here.
- `leavings` reads stat blocks: `line` for an inventory line ("10+5CD .38 Ammo", "Leather Leg x2", "Wealth 2"), `yields` for a sentence ("This yields 2CD portions of angler meat with..."), and `exact`, `within`, `ammo` and `armor` to find the app's own item. `plain` holds the other names the books use for the same thing; add to it when something isn't recognized.
- `hazards`: every trap, dangerous object, hazard and winter hazard in our own words with the page. `roll` counts Vicious into the damage and Piercing as DR ignored. Meant for the journeys of 6.3.0 too.

## On the road (6.3.0): `journey.rs`, `camp.rs`, `exposure.rs`, `weather.rs`, `needs.rs`
- `journey`: three ways to travel, each from its own book. The Toolkit has a test for each day (hours from the ground and the slowest AGI, Fatigue past END + 2 hours); Winter of Atom and Royal Flush have one test for the whole way. `resolve` moves a journey on and says how long it took.
- `camp`: the levels cost the same in both books. The tests, failing, visitors and what's recovered depend on `Style`. A failed Royal Flush camp only gives back a level 1 camp's materials.
- `Needs::pass` lets hours go by on every track, from the beginning of the state each is in. Meals and drinks are spread over the hours, one step each. `Climate::fatigue` reads the core rule as 1 Fatigue each time that many hours pass, not just once; no ranks in Survival count as one.
- The optional thirst rules are `Needs::parched` (read from the party) and `symptoms` (kept with the character). Use `go` rather than `step`, so dehydration rolls its symptom. Weakness takes 50 off carry weight; the other symptoms are shown as text.

## The rest of the audit (6.4.0): `gambling.rs`, `mining.rs`, `clinic.rs`, `faction.rs`
- `gambling`: `Settled` says how each game ends. The books give doubling down no price, so it's 1 AP each time. Caps round down when the stake is halved.
- `mining`: ore is gear, and coal is found as the material. The sidebar (p. 94) calls acid uncommon and the material list (p. 126) rare: with generic junk smelting takes an uncommon material, with specific junk it takes acid.
- `clinic`: the vendor's numbers and prices by store size. The stimpak heals even when First Aid fails.
- `Faction::ratings`: outlook, defenses and water of a place, `None` until the GM keeps track. `RATINGS` has the words. Where Royal Flush prints a number that doesn't match its word (Arsenal), the word counts.

## Rads and maximum HP (6.4.1)

- `derived::full_health` is the maximum before radiation, `max_health` takes `CharacterFacts::rads` off it (never under 0). `health_with_rads(full, rads, health)` cuts current HP to what's left. Core rulebook p. 31.
- `CharacterRecord::facts` fills in the rads, and now also counts what diseases and active effects say about maximum HP (`condition_texts`, read with the character), so the campaign page and the sheet agree.
- `irradiated(rng, info, lead_belly, immune)`: `consumables.rads` is a number of combat dice, not rads; each Effect is 1 rad, whatever they wear (p. 35). Lead Belly rolls again at rank 1 and ends it at rank 2.

## Campaigns (7.4.0): `campaign/`

- `model`: an `Outline` is a campaign with its nodes (chapter > quest > act > scene), links, entries (people, places, factions, clues, deadlines) and log. `slots`: the questions, by kind; `templates`: the shapes; `ideas`: d20 tables. All of it is our own wording. The books are only pointed to, by number and printed page.
- `pacing::pace` is where every level comes from. It plays the campaign in order (the GM's, but nothing before what unlocks it), adding the XP of fights, challenges, finished quests and a chapter's allowance; every character gets all of it (core p. 334). `At::level` is with what's expected, `low` and `high` with only what's required and with everything. Of several choices only one counts: the one taken, the likely one, or the first.
- A quest's reward goes by the quest's own level: what it's written for, else its enemies' average (core p. 329). Going by the party's level makes every reward raise the next, and a campaign meant to end at 16 ended at 34.
- With a linked party that has started, what's finished keeps its planned levels and the rest is counted from the characters' average XP.
- `Gap::short` only counts what's missing once the gaps before it are filled. `templates::fill_gap` makes the side quests that `fill_text` suggests; tests check that they do close it.
- `check` is advice, never a limit.
