# fallout_app: notes (0.5.3)

    cargo run -p fallout_app --release      # binary: fallout_2d20
    cargo test -p fallout_app

Settings are stored in `<config dir>/fallout_2d20/settings.json`
(`~/.config/...` on Linux, `%APPDATA%` on Windows).

## What is in the shell

* top bar: theme (radio buttons when the window is wide, a dropdown when not;
  `custom` is a button that opens the palette editor), CRT toggle, settings, about
* six themes (capital, mojave, commonwealth, nuclear winter, nuclear shadow,
  custom). The first time `custom` is picked it starts as a copy of the active
  theme; named palettes can be saved, loaded and deleted
* settings window: database path (with connect), font file, font size, every
  CRT parameter from the spec, reset button, shader status line
* about pop-up (placeholder text)
* main menu: new character, manage characters, manage parties, manage players,
  exit. Plain buttons, so Tab / Shift+Tab / arrows / Space / Enter work. The
  other screens are placeholders with a back button (Esc also goes back)
* database: on start it checks the file. An older file triggers a prompt that
  backs the file up (`<name>.bak-<unix seconds>`), then migrates it. The status
  line under the menu shows the state
* window starts at 1366x1024, minimum 800x600

## New character (0.1.2)

* **setup page**: pick a player (default "no player", or create one) and a
  party (default "no party", or create one with the sourcebooks it may use)
* **tabs** across the top (origin select, special assignment, skill assignment,
  perk select, stat calculation, background select, character review) and
  back / next buttons along the bottom, always visible. A tab is enabled only
  when every page before it is complete; the next button names its target
* **origin select**: name, starting level (minimum 1; the character starts
  with that level's xp), an origin dropdown grouped by sourcebook with origins
  from disabled sourcebooks shown but not selectable (and saying why). Choosing
  an origin shows its description and trait. Origins that can be ghouls get a
  checkbox that replaces the trait with the ghoul trait; origins with several
  trait options need exactly two picked
* pressing next saves the character (row + traits) to the database; going back
  and changing things updates the same character, and the later tabs lock until
  next is pressed again. The pages after origin are placeholders
* the name is not required to move on (the spec's conditions are only the
  origin and the trait picks)

## SPECIAL assignment (0.1.3)

* pick Balanced / Focused / Specialized / Custom (the arrays are shown in the
  radio labels). Presets show `Available: [6] [6] ...`; each attribute has a
  dropdown with each remaining value once (a `-` entry puts a value back).
  Custom shows `Points remaining`, `[-] value [+]` per attribute, every value
  starting at 5 (minimum 4, maximum 10)
* each row ends with `-> final (+modifier)` and the attribute's maximum.
  Modifiers are the origin bonus (super mutants and nightkin: +2 STR and END,
  and INT/CHA capped at 6 or 8, so presets only offer values that fit), plus
  Gifted. Hover an attribute for its description from the database
* Gifted (trait 7): choose two attributes; each gets +1 unless it is already
  at its maximum
* moving on needs every value assigned (and both gifted picks when the trait
  is there). Next saves the final SPECIAL and the gifted picks. Changing the
  origin later rebuilds the page when it changes the limits or the gifted
  trait; otherwise your assignment is kept and the page just needs saving again
* Intense Training (perk 45) boosts are applied on the perk page (0.1.5); the
  SPECIAL page already includes them in its numbers and leaves the saved
  `training` counts alone
* not done yet: reopening a half-finished character does not restore the
  assignment (only the final values are stored), which matters once "continue a
  character" exists

## Skill assignment (0.1.4)

* **tag skills** first: one dropdown per slot. Slots from traits come first
  (Educated, Vault Kid, More Than Human: any skill; Good Natured: two from
  speech / medicine / repair / science / barter; the two Chain traits: energy
  weapons / science / repair; United We Stand: energy weapons / small guns).
  The ghoul's survival tag is filled in and fixed. The three ordinary tag slots
  stay locked until every trait slot is filled. A skill can be tagged once,
  and Nomad cannot tag science
* **points**: 9 + your final Intelligence, spent with `[-]` / `[+]` on each skill.
  The row shows the governing attribute, the final value (`-> 5 (tagged +2)`),
  the skill's maximum and the target number (attribute + skill). Hover a skill
  for its attribute, examples and description from the database
* **maximums**: the character's level clamped to 3..6, checked against the
  final value (ranks + tag bonus), so a tagged skill's bought ranks stop 2
  lower. Good Natured caps every skill outside its list at 4; Forced Evolution
  and Stealth Boy Addict cap everything at 4
* **tagging a skill that would end up over its maximum** takes back only as
  many ranks as needed (not always 2) and returns them to the pool, with a
  note on the page. If you want exactly 2 every time, say so
* moving on needs every tag chosen and every point spent. Changing the level,
  traits or Intelligence on an earlier page rebuilds this page
* Skilled (perk 83) and Tag! (perk 92) belong to the perk page

## Perk select (0.1.5)

* **counters and filters** at the top: perks taken of the number owed (the
  character's level plus one for the `Perk` trait). Filter boxes: `show taken`
  (on by default), `only taken` (checking it checks the first; unchecking the
  first unchecks it), `only eligible`, `only flagged`, one box per attribute
  (off hides perks with a requirement in it) and `X` for perks with no
  attribute requirement
* **perks by sourcebook**, each with its levels per rank, ranks taken, the
  description (per-rank text shows only unlocked ranks, `(Rank)` becomes the
  number taken), requirements and limits, and the buttons `take` / `rank+`,
  `drop` / `rank-`, `flag` / `unflag`. Perks from a disabled sourcebook are
  shown and marked. A disabled `take` button explains why when hovered
  (level, attribute, robot/ghoul/rad-immune/companion limits, mutually
  exclusive perks, the book requirement, Adrenaline Rush at 10+ Strength, or
  no picks left)
* **perks that need a decision** open a pop-up:
  * Intense Training: pick an attribute that is not at its maximum (dropping:
    one it raised). Intelligence changes your skill points
  * Skilled: +2 in one skill or +1 in two, only skills that would stay under
    their maximum (dropping: choose which earlier selection to undo)
  * Tag!: pick a skill to tag; ranks over the maximum go back to the pool
    (dropping removes the tag)
  * Black Widow / Lady Killer and Mechanical Menace / Class Freak: pick one
    of the two (dropping shows what is removed)
* perks reach back into the earlier pages: they change the final SPECIAL, the
  skill pool and the tag slots. The skill assignment page keeps working with
  those changes (an overspent pool shows how many ranks to take back)
* moving on needs: exactly the owed number of perks, none of them failing its
  requirements any more (for example after Strength changed), and the skill
  pool settled. Next saves perks, flags, choices, boosts, skills, tags and
  Skilled selections in one transaction
* going back to change the origin, level or traits rebuilds the SPECIAL or
  skill pages and clears the perk picks (flags stay)
* known gap: perks that need a book can never be taken at creation, since
  nothing links a book to its perk yet

## Stat calculation (0.1.6)

A read-only summary with nothing to decide (no conditions for moving on):

* **derived stats**: max carry weight, max health, max luck points, defense,
  initiative, the four damage resistances (99 shows as `immune`) and melee
  damage (with the unarmed-only and sneak-attack-only extras when you have
  them). The rules are in `core::derived`
* **special**: the final value of each attribute
* **skills**: every skill with points (or tagged), with its final value, the
  governing attribute and a `tagged` marker
* **perks**: each taken perk with its rank, the description for the ranks you
  have, and your choices (either/or perks, Intense Training boosts, Skilled
  selections, Tag! skills)

Two rule points to confirm, since this page makes them visible:

* the spec gives +1 radiation resistance to trait 13 (Good Natured); the code
  uses trait 22 (Rad Sponge) because that is the trait named for it in your db
* ghouls show radiation `immune` (but poison is not)

## Background select (0.1.7)

* a dropdown of the backgrounds for the chosen origin (from disabled
  sourcebooks: shown, not selectable). Selecting one shows its description and
  what you start with: caps, loose items, junk and gear
* **weapons, apparel, consumables, robot modules**: items you always get are
  listed; each either/or is a `choose one:` group of radio buttons, resolved by
  `core::choices` (pairs, loops, "these two or that one", the leather armor
  "torso or one arm and one leg", and "4 of one or 2 of another" for
  consumables). A weapon listed twice with different mods is one weapon
  carrying both
* **ammo that comes with a weapon** is rolled once when the weapon becomes part
  of your selection (`10+5CD` style quantities; a combat die is worth 1, 2, 0,
  0, 1, 1) and shown under "ammo for your weapons"
* **rolls**: one row per roll the background gets on each table (trinket, food,
  foraged food, beverage, chem, ammo, aid, oddity, outcast), each with a roll /
  reroll button and the result. Food, beverage, chem, aid and ammo are 2d20,
  foraging, trinket and outcast a d20, the oddity table 3d20. Rolls can find
  consumables, gear, ammo, caps, pre-war money, robot modules, weapons,
  apparel or text
* moving on needs a background, every either/or settled and every roll made.
  Next saves the background and replaces the character's starting items
  (weapons with their mods, apparel, consumables, gear, ammo, robot modules)
  plus caps and loose items in one transaction

Decisions to check:

* money from a roll adds to caps, but **pre-war money** is saved as a loose item
  ("Pre-war money: N") since the database has no column for it
* a background's **junk** count is saved to the common junk column
  (`junk_c`); the spec does not say which junk type it is
* the old code summed money dice as 0-19 per die; this uses 1-20, like every
  other d20 roll
* nothing is equipped yet (apparel and modules are saved unequipped)

## Character review and acceptance (0.1.8)

The last tab is a read-only review. The bottom button is `accept character`
(instead of next), enabled once every page before it is complete.

* **identity**: name, level, xp (level * (level - 1) * 50), origin, background,
  poison resistance, defense, initiative, health and the melee modifier
* **special** with the number of luck points; **skills** with points, tagged
  ones marked
* **damage resistance**: a row per limb the character has (by origin: robots
  show body, optics, arms, thruster, wheel or tracks as in the spec), with the
  resistance the worn apparel gives. The best equipment is worn automatically:
  most physical resistance, then energy, then radiation, ties going to fewer
  pieces. Layering: a limb takes one outfit, or one clothing piece plus one
  armor piece, plus one headgear piece; robots wear robot armor only; power
  armor and dog armor are never worn. Every piece is listed as worn or not
  worn with what it covers
* **weapons** table: name (with its mods), skill, target number (attribute +
  skill), tagged, damage (in combat dice; melee and unarmed weapons add your
  melee modifier), effects, damage type, fire rate, range, qualities, ammo,
  weight. Mod effects are listed, not yet applied to the numbers (the spec
  marks that as a TODO)
* **traits and perks**: the kind of character with the origin in brackets,
  every trait with its description, every perk with its rank and choice
* **inventory**: weight and quantity of ammo, apparel, consumables, robot
  modules and gear, then caps and loose items, and current weight against max
  weight. Current weight adds weapons (and mods), apparel, gear, consumables,
  ammo and modules, each weight times quantity

Accepting saves the worn apparel (duplicates handled), sets starting health
and luck points on the character and marks it accepted. The spec says review
should open the character sheet; that does not exist yet (0.2.5), so a
"character created" screen with a main menu button comes up instead.

## How the CRT effect works

egui cannot post-process its own output, so the last thing drawn each frame is
a paint callback in the top layer. It copies the finished frame out of the
framebuffer, clears it and draws the copy through the shader (distortion,
chromatic aberration, scanlines, roll bar, phosphor tint, vignette).

Distortion moves things, so pointer positions are pushed through the same
function the shader uses (`crt::remap_pointer`, applied in `raw_input_hook`
before egui sees the event), and the OS cursor is replaced by a cursor drawn in
UI space, which the shader bends along with everything else.

Needs OpenGL 3.3. If the shader fails to compile the UI is drawn without the
effect and the settings window shows the error.

## Not verified

Nothing here has been compiled or run (no Rust toolchain where it was written),
and the GL pass is the part most likely to need a fix. It targets
`eframe`/`egui` 0.31; if your other projects use a different version a few
names may differ. If the CRT looks washed out, black or misaligned, tell me
what you see.

## Manage characters, opening and the sheet (0.2.0)

* `manage_page.rs`: list from `Db::list_characters` (name, player, party,
  origin, level, ready/unfinished). Buttons: back (Esc), open/continue,
  duplicate, delete (with a confirmation window). Import opens a window
  asking for a file path (0.2.3).
* `Creation::from_record` opens a saved character. Accepted ones go straight
  to the sheet. Unfinished ones are rebuilt page by page (origin, SPECIAL,
  skills, perks, background) and each page counts as saved only if its data
  was stored and still passes its checks; the character then resumes at the
  first page that is not saved.
* SPECIAL comes back as custom values: only the final numbers are stored, not
  the array they were assigned from.
* The background page cannot rebuild its choices and rolls (not stored). A
  reopened character keeps its inventory; picking the background again from
  the list redoes the choices.
* `sheet_page.rs`: read-only sheet. Identity, origin/background/notes
  expanders, SPECIAL, skills with luck points, combat block with the limb
  grid, weapons table (shared with the review page through
  `review_page::weapons_table`), inventory, traits and perks.
  The export, notes, xp, hp/lp, equip and add/remove buttons arrive in 0.2.4 and
  0.3.x; export and level up are shown disabled.
* Nothing in 0.2.0 has been compiled by the author; it is the next thing to
  build and run.

## Export and import (0.2.3, 0.2.4)

* Export: the sheet's export button opens a window with a path (default:
  Documents or home, named after the character). Saving over an existing file
  asks for a second press. There is no native file dialog yet; a path box
  needs no extra dependencies. `rfd` can replace it later.
* Import: manage characters, import, type the path. The file becomes a new
  character with a new id, owned by the default "no player" and "no party".
* The format lives in `db/src/transfer.rs` (`format_version` 1). Items, perks
  and traits are stored by database id, so files import cleanly only into a
  database with the same catalog. Bad files are refused with a message and
  nothing is written.

## Player and party (manage characters)

* "player / party" on the manage characters screen opens a window with a
  player and a party drop-down (including the default "no player" and "no
  party"). Saving calls `Db::set_character_owner`. Import selects the new
  character, so importing and then reassigning is two clicks.
* Moving a character to a party with different sourcebooks does not check
  that its origin, background or perks are still allowed there.

## Sheet editing (0.3.1 - 0.3.3)

* Equip / unequip (0.3.1): the `[x]` / `[ ]` toggles in the apparel and
  module tables. Putting apparel on goes through `fallout_core::can_equip`
  (one outfit, or one clothing plus one armor, plus one headgear per limb;
  robots wear robot armor, others do not; dog and power armor are refused).
  A refused item shows a message at the top of the sheet. The limb blocks now
  show exactly what is worn, not the best possible set.
  Taking apparel off is always allowed.
* hp, lp, rp (0.3.2): `[-]` / `[+]` steppers. lp and hp stay between 0 and
  their maximum; radiation has no maximum.
* xp (0.3.3): "add / remove xp" opens a window with an amount and add /
  remove buttons. xp never drops below 0. The level does not change on its
  own; the level-up workflow is 0.4.x and the button stays disabled until then.
  Caps use the same window.
* Notes: the notes button opens a text window; saving writes to the database.
* Every change is written to the database first and the screen copy updated
  only if that succeeded. Apparel and modules are addressed by position in
  the order they were added (`ORDER BY id`).

## Level up and de-level (0.4.1 - 0.4.5)

* The sheet's xp line turns into a **level up** button when xp reaches the
  next level (`xp_for_level`), and shows **de-level** when xp is below the
  current level's threshold. Either opens a window (`levelup_flow.rs`) over
  the sheet. Nothing is written until the last step is confirmed.
* Level up (0.4.1 - 0.4.4): choose a skill to raise one rank (not past that
  level's maximum, which includes the tag bonus); take the owed perk(s) (a
  level, plus one for the "Perk" trait); review; accept. Several levels of
  xp are taken one level at a time.
* De-level (0.4.5): choose a skill rank to give back (every skill must fit
  under the lower level's maximum afterwards), give back the perk rank(s)
  that are no longer owed (what is left must still qualify), review, accept.
  xp is left alone.
* The skill ranks, perks and new level are written in one transaction
  (`Db::save_level_change`, which reuses the perk-step writer).
* Perks that need a decision of their own are handled in the perk step
  (0.5.3): Intense Training (attribute raised or lowered, within the origin's
  maximum), Skilled (+2 in one skill or +1 in two, or which selection to
  undo), Tag! (the skill to tag, or removing the last perk tag) and the
  either/or perks (the option, or removing it). The picks are applied in
  order to a working copy (`LevelChange::apply`), so each later pick sees the
  attributes, tags and skills the earlier ones changed. The review step checks
  that every perk kept still qualifies and refuses to accept otherwise.
* Current hp and luck are not changed by a level change; use the steppers.
* Rules live in `fallout_core::levelup` and `level_change` with unit tests.

## Add / remove weapons and items (0.5.1, 0.5.2)

* `items_window.rs`. "add / remove weapons" lists what is carried (with
  remove) and the whole weapon catalog grouped by the skill each uses, with a
  search box. Weapons are added without mods.
* "add / remove items" has a tab for ammo, apparel, consumables, modules,
  gear and misc. Stackable kinds show a quantity with `-` and `+`; going to 0
  removes the item. Misc is a text box (Enter or add) with remove buttons.
* Every change is written to the database and the character is read back, so
  the sheet always shows what is stored. Sourcebook limits are not applied to
  what can be added.
* New items arrive not equipped; equip them with the sheet's toggles.

## Perk effects on the sheet (0.5.4)
- SPECIAL row shows effective values, `*` where Adrenaline Rush changes one.
- Limb blocks show apparel + perk DR; poison DR includes Funky Duds.
- `weapons_table` applies `weapon_bonus` (damage dice, vicious/piercing in effects, rate, unreliable removed).
- Weight line includes junk (Pack Rat halves it). Inspirational shows a note only: party AP does not exist yet.

## Scaling to the font size (0.6.1)
- `scale.rs`: `px(ui, n)` / `px_ctx(ctx, n)` turn a layout number written for the 16 pt reference font into one for the current body font. All fixed gaps, column widths, scroll heights, dialog widths and menu buttons go through it.
- `scale_spacing` (called from `apply_text_sizes`) scales egui's own padding, item spacing, widget heights and icon widths from egui's defaults by the same ratio, so buttons and rows grow with the text. At 16 pt nothing changes.
- Factor is clamped to 0.5x..4x. New layout numbers should use `px`, not bare literals.
- Left for 0.6.3: the top bar's `RADIO_MIN_WIDTH` and the window minimum size.

## Reactive layout (0.6.3)
- `layout.rs`: `columns_that_fit(ui, min_px, max)` says how many columns of at least `min_px` layout pixels fit the width left (scaled by the font size). `column_count_for` is the pure, tested version.
- Sheet: skills and combat sit side by side from ~700 px of room and stack below that; perks use 1 to 3 columns of ~420 px. The top bar's theme radios switch to a dropdown below a font-scaled 780 px.
- Rehoming (0.6.2) was dropped: the module layout is already organized by page.
- Not done: a width cap/centering for very wide windows; the other pages already flow with the window. Window minimum stays 800x600.

### 0.6.3 fixes
- Creation tabs: the tab row sets `wrap_mode = Extend`, so each tab stays on one line and the row wraps between tabs.
- Weapons table: wide enough (~1150 layout px) it is the 12-column grid; narrower, each weapon is a card with its stats on wrapped lines, so nothing is hidden. Rows are built once by `weapon_rows`.
- Sheet columns: skills and combat sit side by side when each column gets ~460 layout px (was 700). egui measures in points, so on a scaled display (125%/150%) a 1366 px window is about 910 to 1090 points wide.

## High DPI (0.6.4)
- egui lays out in points and eframe takes the OS scale factor, so text, widgets, the software cursor and pointer remapping already follow the display scale. The CRT pass was the exception.
- CRT scanlines: the shader now gets `u_px`, the display scale rounded to a whole number (`crt::scanline_scale`), so one scanline pair spans the same number of points at 100%, 150% and 200% instead of becoming hairlines on 4K. Whole numbers avoid shimmer at 125%/150%.
- The CRT copy and viewport are in physical pixels (`viewport_in_pixels`), so the shader's resolution is already right.
- First frame: if the 1366x1024 starting window is bigger than the monitor (in points), `fit_window` shrinks it once to fit (96% x 88% of the monitor, never below 800x600).
- No separate UI-scale setting: the font-size slider scales layout and spacing (0.6.1).

## UI/UX cleanup (0.7.0)
- File dialogs: `files.rs` wraps `rfd` (system dialogs; the desktop portal on Linux). "browse..." buttons beside the database and font paths (settings), the import path, the export path and the CSV path. Typing a path still works.
- Title bar: the OS bar is off by default (`with_decorations(false)` from the saved setting). `topbar::titlebar` draws a drag area (double-click maximizes) and minimize / maximize / close. The "system title bar" checkbox in the top bar switches live and is saved (`native_titlebar`). Windows resizes undecorated windows from the edges; on Linux, use the system title bar if edge-resizing does not work.
- Content editor: removed in favor of the NPC codex (the database is edited through migrations now).
- NPC codex (`npc_page.rs`, main menu "npc codex"): filters on top (search on name, keyword or family; book; creatures / characters; level range; clear), the list on the left (header kept above its scroll area, one padded monospace line per row, no book column (the filter and the stat block show it), as wide as its rows up to half the page) and the selected stat block on the right, laid out like the book: name, level line, book, description, the family's intro in an "about ..." expander, BODY/MIND/MELEE/GUNS/OTHER or SPECIAL plus skills (* tag), HP/INITIATIVE/DEFENSE, CARRY WEIGHT/MELEE BONUS/LUCK POINTS, the four DRs (by location, wrapped to 12 characters), attacks, special abilities, optional rules, inventory. Stat tables pad each column to its widest text and center values under the headers.
- Perk cards are tinted: taken (green), eligible (blue), eligible with no picks left (amber), not eligible or book off (gray), taken but no longer qualifies (red); flagged cards get an amber outline. A key sits above the list.
- Descriptions: `/n` and a literal backslash-n become line breaks (`fallout_core::fix_newlines`, applied when descriptions are loaded). `/n` followed by a letter or digit is left alone ("and/not").
- Stat calculation and review: derived stats / identity use `widgets::pairs_grid` (two or more columns); SPECIAL is one wrapped line (`special_strip`); stats shows skills and perks side by side (stacked when narrow), taken perks as expanders in two or more columns; review lists the worn apparel next to each limb and follows the sheet's order and form for inventory (tables per category), traits (expanders) and perks (expanders in columns).

## Sheet layout changes (0.7.1)
- Header: name/player and xp/level on line one, party and xp-to-next / add-remove xp (and level up / de-level) on line two, export and notes stacked at the right. Origin and background share a line.
- Luck points sit on the skills title row. Defense, initiative and melee modifier are on one row, poison dr, health and radiation below (3 columns).
- Damage resistance blocks are three lines (limb, P/E/R, worn apparel) on a 3 by 4 grid: one block in a row goes in the middle column, two at the ends, three across (`block_columns`).
- Equip refusals show under the apparel tables (`equip_note`), not at the top.
- Apparel is grouped by type (armor, power armor, robot armor, headgear, outfit, clothing).
- Junk: common / uncommon / rare steppers under caps (`set_junk`); the totals feed Junk Shield and Pack Rat.
- Perk card tints are about half as strong.

## Sheet alignment (0.7.2)
- Header is three zones per line: name (with the back button) / xp and level / export on line one; party / xp to next and add-remove xp / notes on line two. The middle zone uses `widgets::centered_row`, which centers a row of mixed widgets using the width it took last frame.
- Luck points follow LCK on the SPECIAL line. Skills get a fixed ~260 px slice; combat gets the rest. DR block lines are centered.
- Inventory tables (and the equip tables) share column widths (`widgets::inv_widths`, `fixed_cell`) so name, weight and last columns line up across tables.
- The add/remove items dialog groups apparel by type (armor, power armor, robot armor, headgear, outfit, clothing, dog armor), in both the carried list and the add list.

### 0.7.3 fixes
- Identity block: a right-to-left layout with centered alignment placed directly in a column takes the column's whole remaining height and centers in it, which pushed export halfway down the window. The right zones are now a one-row `horizontal` first. The close button is back at the top right with a fixed width; notes is offset by that width so it lines up with export.
- Combat stats use the same `ui.columns(3)` as the DR blocks, each value centered, so they sit over the block columns.
- 0.7.4: `fixed_cell` is a `horizontal` with a minimum width. The earlier version allocated a zero-height box, which clipped labels and made inventory rows uneven.

## Notes round (0.7.5)
- Creation: the bottom navigation buttons use `widgets::inverted` (text and background colors swapped).
- Stat calculation: derived stats in the order max health, defense, initiative, melee damage, damage resistance (one line: `Ph: X  En: X  Rd: X  Po: X`), max carry weight, max luck points. Skills get a ~320 px slice and perks the rest.
- Perk descriptions put each rank on its own line (`render_description`), on stat calculation, review and the sheet.
- Weapons: mods are applied by `fallout_core::weapon_mods` before perks (damage set/add, rate, range steps C-M-L-X, damage type, ammo, gain/lose effects and qualities sorted by the `dam_effects` and `qualities` names, anything else kept as a note shown with the qualities). The weapon name carries the mods' prefixes; hovering it lists the mods. Values fill the "X" in names such as "Piercing X".
- Sheet: origin, background and notes share a three-column line; the notes text shows under the notes button. Junk is one line: `junk: [-] X [+] common | ... uncommon | ... rare`. Table header rows use `widgets::header` (inverted colors) in the inventory and weapons tables and the skills table. Skills are one monospace line each, the name padded to the rank with dots.

## 0.7.7
- Stat calculation: the resistance line is labeled `DR`, immune shows as `imm`.
- Sheet: the notes button is back on the second header line; the notes open as an expander under it, at the right of the origin / background line. Skill lines have a space after the tag column (`* Small Guns........3`).
- Weapons table: skills as two letters (At, BG, EW, Ex, MW, SG, Th, Un), tagged column `T` with `*`, melee/unarmed bonus folded into the dice (`3 CD +2` -> `5 CD`), range as R/C/M/L/X, qualities wrapped between names at 16 characters (`wrap_list`). Rules-text mod effects show only in the weapon name's tooltip.

## Manage players and parties (0.8.0)
- `owners_page.rs`, one page type for both (`OwnerKind`). The list (with character counts) sits beside the selected entry, stacked when narrow.
- Add (names must be new and not empty), rename, delete with confirmation. Deleting moves the characters to "no player" / "no party"; the defaults cannot be renamed or deleted.
- Parties: sourcebook checkboxes when adding (all on by default) and for the selected party ("save sourcebooks"). Changing them does not recheck characters already in the party.
- The selected entry lists its characters (level, origin, and the other of player/party); clicking one opens it (sheet, or creation where it stopped). Escape leaves the page unless a text box has focus.

## Manage campaign: GM tools (1.1.0, 1.2.0)
- Main menu "manage campaign" -> `campaign_page.rs`. Pick a party (the "no party" row is left out).
- Party viewing: one card per character. The name opens the full sheet; "combat", "special / skills" and "weapons / gear" toggle panels under the card (any combination). Combat: defense, initiative, melee, poison DR and the per-limb DR table with worn apparel. Special / skills: the SPECIAL line (Adrenaline Rush applied) and every ranked or tagged skill with its TN. Weapons / gear: the shared weapons table, then worn apparel, ammo, consumables, gear, misc, caps and junk.
- Party stat management: party AP (max 6, 7 with Inspirational in the party) and GM AP steppers saved to `parties.ap_players` / `ap_gm`; hp, luck and rads steppers on each card; XP and caps awards (negative takes away) for the ticked characters in one transaction. Cards show "level up ready"; levelling still happens on the sheet.

## Consumables (1.4.0)
- Sheet inventory: each consumable has a `use` button; hovering the name shows what it does and how long. Using one removes one, heals (never past max health), adds its rads, and, when it has rules-text effects, adds an active effect. Instant text effects (Antibiotics' "Cure Illness") are shown once in the note line instead.
- "active effects" sits under the SPECIAL line: name, duration (brief / lasting / until ended) and effects, each with an `end` button. Effects are listed, not applied to the numbers.
- Not yet: addiction rolls (1.5.0); effects are not exported with the character or shown on the campaign page.

## Trait-tied backgrounds (1.4.1)
- `background_page::offered`: a background with a `trait_id` is only listed for characters with that trait. When it is the only one offered (a Three Families pack) it is picked automatically; a picked pack that no longer matches the traits is dropped.
- Origin page: each trait with a pack shows an "equipment: <pack>" expander listing what it gives (`background_page::equipment_summary`: fixed items, "one of: A / B" choices, ammo, mods, gear, notes and table rolls).
- 1.4.2: weapon special rules (`weapons.eff`) show when hovering the weapon's name, above the mods; a name with something to show is marked with `*`.

## Weapon mods (1.6.0)
- Sheet weapons table: a "mods" button before each weapon that takes mods (`weapons_table(..., Some(&mut clicked))`; review and campaign pass `None`). Card layout puts it beside the name.
- `mods_window.rs`: the weapon's slots on the left ("Receiver: Hardened", "-" when empty); the chosen slot on the right shows what is on it (remove) and the carried mods that fit it (attach, or "swap in" when the slot is taken). Mods on the weapon that fit none of its slots are listed under "other mods on it".
- Items window, new "mods" tab: carried mods with -/+ quantities, then every weapon and piece of apparel that takes mods, grouped as on the weapons window and apparel tab. Picking one opens a page of its slots, each with the mods that fit and an add button; "< back" returns.
- Carried mods are listed in the sheet inventory ("mods" table) and count toward carried weight.
- 1.6.1: the mods window body scrolls and is capped at half the screen (380 px at most), so the close button stays in reach. Closed slots show "Slot: closed" and say which mod opens them; attach is disabled there. The items window's slot page notes "only with ... on" for such slots.
- 1.7.0: the sheet's apparel tables have a "mods" button for pieces that take mods; names with mods are marked `*` and list them on hover; weight includes the mods. The mods window serves weapons and apparel (`ModsState { kind, index }`).
- 1.7.1: weapon names in the weapons table wrap between words at 24 characters (`wrap_words`).
- 1.7.2: the SPECIAL line ends with right-aligned "Addictions: N", "Diseases: N" and "Fatigue: X" buttons (`conditions_window.rs`). Fatigue: a state stepper per track ("+" is worse), a Fatigue stepper once a track is a source or has Fatigue, exposure as a stepper, and end-of-scene / sleep buttons. Using an addictive consumable asks "I'll roll" (then: addicted?) or "roll for me" (doses this session, then the dice and the result). Addictol cures every curable addiction. Diseases: roll d20 on the core table or pick one, apply, remove.
- 1.8.0: apparel tables: a frame row has "get in" / "get out" in place of [x] and a "pieces" button (`gear_windows::frame_window`: the six locations with piece, DR, health, take off; inventory pieces by location with put on / swap in); a piece on a frame shows "on frame" and can't be worn on its own. Every weapon and non-frame apparel row has a "legendary" button (`legendary_window`: current effect with remove, fitting effects with set / swap, search). Legendary names go in front of the item name; the effect is in the hover text.
- 1.8.1: needs steppers: "+" is better (food, drink, rest). Picking a disease shows its effect before applying. Weapons table buttons are "M" (mods) and "L" (legendary). Legendary window: "roll (1 in N)" picks evenly among the effects that fit, then "set". Get in checks `can_wear_power_armor` (the old per-piece check refused all power armor, so get in never happened); refusals show in the frame window. Addiction prompt: immune characters get no roll, Chem Resistant rolls fewer dice, Blood Cleanser offers one re-roll; alcohol asks for drinks this session. Party Boy/Girl heals 2 HP per alcoholic drink. Cure-all consumables clear curable addictions; Chem Suppressant opens the addictions window to cure one. Fatigue counts Sludge Lung.
- 1.8.2: frame window: health now / max per piece with damage (-) and repair (+), "repair all", broken pieces marked. Weapon legendary effects that always apply change the weapons table's numbers.
- 1.8.3: tables say `wgt`, `qty`, `eq?`; the font is monospaced, so columns are aligned by padding (`widgets::pad_right` / `pad_center` / `text_width`): weight, quantity, TN, damage, rate and range right-aligned; skill, T, type and equipped centered. Weapon effects wrap at 12 characters. A power armor piece on a frame shows a grayed-out box (ticked while the frame is worn). In power armor, each DR block shows the frame's piece with its health and -/+ (damage / repair). Notes editor is 20 rows by up to 960 px. Inventory: a "two columns" box next to add / remove items puts apparel in its own column (kept in egui memory); `inv_widths` narrows the name column to fit. The sheet scroll sticks to the bottom when something below grows. Level up: the perk step has the perk page's filters (starting with "only eligible"), tint key, tinted cards (radio to choose; grayed with reasons otherwise) and flag / unflag (saved at once, `Db::set_flagged`). Using a chem the character is already addicted to (that kind) skips the roll; a disease already had can't be caught again (UI and `add_disease`).
- 1.8.4: clicking the health number (character, a power armor piece on a DR block or in the frame window) opens an add / remove box (`SheetDialog::Health` / `PieceHealth`, `health_box`). Table cells get the header's one-space margins (`widgets::cell`) so values sit under the header text; `[x]` and the eq? buttons are nudged to match (`button_offset`); column widths come from the font's character width (`char_width`, `button_width`), so "get out" no longer widens a table. Equipment tables have two fixed button columns (mods / pieces, legendary) and the weapons table keeps M's place, so buttons line up across tables. The sheet follows its bottom itself (only when it was at the bottom and has grown; egui's stick_to_bottom also jumped a newly opened sheet to the end). Checked on screen in a virtual display.
- 2.0.1: no console window in release builds (`windows_subsystem`). `settings::resolve`: a relative database or font path is looked for next to the program, then in the folder it was started from (`Settings::db_file`); checked by starting the release build from another folder.

- NPC builder (`npc_builder.rs`, 2.2.0): opened from the codex with new creature / new character / copy and edit (any NPC; saves as a Custom NPC, the way to level one up) / edit (Custom only). Codex also has export (one custom NPC), delete (with confirmation), export all custom and import. Editor sections on the left (basics, level up, attributes, skills, derived statistics, damage resistance, attacks, special abilities, optional rules, inventory), the stat block preview on the right (the codex's `block_ui` on `NpcDraft::to_block`). "ignore limits" off: each frame derived values and attack TNs are recomputed and an edit that breaks `limit_problems` is undone with a message; on: everything is editable, the problems are listed on the status line and the box can't be unchecked until they're fixed. A draft opened with problems (most book NPCs differ somewhere) starts with it checked. Level up adds N levels (`NpcDraft::level_up`), shows the gains, and gives +1CD buttons on attacks and +1 buttons on DR for creatures. Attacks: add from the weapons table (TN, damage incl. melee bonus, effects, qualities, range, rate filled in) or a natural attack. Abilities: library of every NPC ability name plus perks. Codex list cuts names at 28 characters (hover shows the whole name).

- Builder "PROMOTE, TEMPLATES AND CONVERSIONS" section (2.2.1): promote (Normal / Mighty creature to Legendary, Normal / Notable character to Major) with a Legendary ability picked from a combo (hover shows its text; characters can take perks instead), or "add Legendary ability" once at the top. One button per template (Alpha, Glowing, Rabid, Scorched) and, for characters, conversion (Super Mutant, Third generation synth, Ghoul); disabled ones say why on hover. After applying, a list says what changed and what's left (tags to pick, the Legendary item, ...). If the result is outside the rules with the limits on, the limits are turned off instead of the change being undone. Alpha's +1CD / +1 DR buttons are one-or-the-other.

- Party NPCs (`party_roster.rs`, 2.3.0): manage campaign has "characters | party NPCs". The roster adds an NPC from the codex as a companion / ally (of a party character) or recurring NPC. Each card: order, name, role and owner (changeable), HP stepper (defeated at 0, "after the fight: 1 HP"), Luck points, injuries (pick a location, click one to remove it), and toggles for stat block, reputation (per party character: rank 0-5 with hover text, negative influences, notes), notes, and for companions level / perks (level up to the owner, spend attribute and skill points, take companion perks). "edit" opens the NPC builder on the party copy (saving writes back to the party; the preview says "party copy"). The character sheet's "companion / allies" button opens the same roster in a window, only that character's NPCs, without edit.
- Automatron builder (`automatron.rs`, 2.3.0): "build automatron" in the codex. Torso, head, legs (none = Immobile), 2 arms (3 with a Mister Handy torso), each holding a hand, an attachment or a weapon (Melee, Unarmed, Small / Big Guns, Energy), with a Shock / Stun mod on melee; plating tier per torso / head / arms / legs; self-destruct. Left: parts, then "to build it" (perks at their highest rank, rarity, the INT + Science test at the highest part complexity, attachment / mod tests, plating). Right: the robot's stat block. "open in the NPC builder" to check and save it as a custom NPC (then add it to a party from the roster).

- Encounters (`encounter_page.rs`, 2.4.0): manage campaign's third view. List (create / open / delete), then the tracker: header with round, start (pick who started the fight: they take a turn before round 1), next turn, end. Left: add to the fight (party characters with their companion and allies, party NPCs, codex NPC x N, a new creature / character built on the spot, kept only with the encounter), range (zones with a zones-apart grid, or a pair-by-pair grid), turn order (initiative editable, tie ^ / v, HP / Luck steppers, zone, injuries; click a name for combat stats, hit table, dying / dead, remove). Right: the damage helper (target, damage, type, piercing, location or roll d20, shows DR; applies criticals, injuries, dying), then whose turn: dying test, ammo (-1, -(rate+1), +1), ranges to everyone with each ranged weapon's difficulty, the combat stats, and followers. AP stays in the campaign header. The sheet's limb blocks show injuries.

- Extended tests (`extended_page.rs`, 2.5.0): manage campaign's fourth view. List (create blank / from the toolkit's example / open / delete). Page: progress line (effort bar, breakthrough boxes, current difficulty and resistance, time), left: the test's settings, possible skills (attribute + skill + what it represents), who's working on it; right: an attempt (who, test (the possible skills, or any attribute + skill), their TN and the CD a success rolls, AP options: extra damage 0-3, reduce time, additional test once, taken from the party pool), failed / succeeded: roll / succeeded with a typed total, the breakthrough benefit choice, and the attempt log. Both GM pages keep one status line so the layout doesn't jump.
- Encounters, variable initiative: before the start, "variable initiative" and which side has the advantage; at the start everyone rolls (followers take their owner's roll; anyone added later rolls when added). The roll replaces the initiative number in the turn order and can be lowered.

- Host / join (`lan_page.rs`, 2.6.0): main menu "host a game" (host name, start / stop, parties to host with join codes and "new code", players connected with "disconnect", offline changes to accept / reject, a log) and "join a game" (hosts found on the network with their parties and a version warning, join code, pick or add a player, then: your characters with "open", bring in a character from this computer, the party overview, companions and allies with HP / Luck / injuries and their stat block, and what happened). The hosting / playing state stays while you use the rest of the app; the main menu's status line shows it, and the app repaints every second while either is on so changes from the other side show up.
- "see changes" beside accept and reject (8.25.3) lists what accepting would do to the GM's copy: `Host::offer_changes`, read again every 2 seconds while it's open. The GM's own changes since the last sync are in it too, since accepting undoes them.
- Weapons (8.26.0): `WeaponRow::why` has where each column's number comes from. The wide table underlines what's changed and tells on hover (`explained` in `review_page.rs`); the narrow cards list it.
- Item drawings (8.27.0): `wireframe.rs` reads SVGs with `usvg` into lines, and `mods_window.rs` (`drawing_ui`) puts the dropdowns and lines around them. `build.rs` lists what's in `assets/wireframes`; a file in the settings folder's `wireframes` goes first and is read again when it changes. The names to use are in `assets/wireframes/README.md`. An item without a drawing keeps the list.
- `wrap_combo` must not be called in a grid: its `end_row` starts the grid's next row, and since the dropdown fits again there, it does so every other frame (the flickering reputation list). `the_reputation_list_holds_still_and_npcs_get_names` draws a few frames and compares them.
- `scale::fit_dropdowns` sets the height of every dropdown each frame: 8 rows and a half, fewer when that's over half the screen. A longer one asks for `scale::dropdown(ctx, 16)`, never for pixels.
- egui remembers a window's size under its id: for a new default size to reach people who already have the app, the window needs a new id ("settings 8.26").
- A party NPC's `title()` is "Mario Luigi (Doctor)". It's for the GM: players see `name()`, and combatants are called that, because what it was copied from can give something away.
- After a fight, `After::kept` has each body's last list of finds by name, for "put it back". It's gone when the encounter is closed.
- Join a game, once a player is picked (8.0.0): "new character" starts one for that player and party at the origin page; finishing it brings it into the game (`JoinPage::bring`), and leaving goes back to the join page. A started one shows as "finish ...". The characters on this device are read again every second, so one made or imported on another page is there to bring in. "stores" in the sheet's inventory (not on sheets opened from the GM's tools, nor in a browser) opens the joined game's stores in a window (`JoinPage::stores_window`), the same shopping page as "visit" on the join page. A character made here can't change player or party (`Creation::lock`), and the hosted party's sourcebooks come with each sync (`Status::sourcebooks`). While hosting, the top bar shows the join codes after "about".
- Host screen shows this computer's address; join screen has "not listed? connect by address" under the list of games found.

## Terminal version (2.7.0)

- `crates/app/src/tui/`: `mod.rs` (start-up, menu, character list, the
  console on Windows, opening it from the GUI), `ui.rs` (colors, the row
  list with cursor and detail pane, pickers, text prompts, checklists).
- Each page is a child module of the GUI page it mirrors (`#[path]` into
  `tui/`): `creation::tui` (page_creation.rs), `special_page::tui`,
  `skills_page::tui`, `background_page::tui`, `levelup_flow::tui`,
  `conditions_window::tui`. Being children, they use the same private state,
  checks and save calls; nothing about the rules is written twice.
- `Creation::load_sheet` and `Creation::sheet_facts` were split out of
  `sheet_ui` so both front ends load and read the sheet the same way.
- Colors: `Look::from_palette` (the active theme) or `Look::terminal`
  (named ANSI colors, reverse video for the cursor), by
  `settings.tui_terminal_colors`.
- Not in the terminal: GM tools, editing a party NPC's stat block (the NPC
  builder), and the party's whole NPC roster (the sheet's companion / allies
  window is there).
- 2.7.1: the sheet's windows have terminal versions too, each a child of its
  window module: `items_window::tui` (page_items.rs), `mods_window::tui`
  (page_mods.rs), `gear_windows::tui` (page_gear.rs: frame and legendary),
  `conditions_window::tui_conditions` (page_conditions.rs),
  `party_roster::tui` (page_roster.rs). `Creation::apply_item_action`,
  `apply_mod_action`, `apply_condition_action`, `apply_gear` and
  `conditions_view` were split out of the GUI's window functions so both
  front ends write changes the same way. Returning from a window puts the
  sheet's cursor back where it was.

## Rules reference (3.1.0)
- `rules_page.rs`, opened with F1 or the top bar's "rules" button. It docks on the right, but always leaves the page 800 px (what pages are made for); with less room it floats, and "pop-out" makes it a separate viewport. Open / popped out are kept in the settings.
- Search: every typed word must start a word in the entry. A new search looks in all sections.
- The terminal has the same with F1 over any screen (`tui/page_rules.rs`); house rules are read-only there.
- Sheet fix: a right-to-left layout at the end of a wrapped row does not wrap, it pushes the whole page wider. The Addictions / Diseases / Fatigue buttons now measure themselves and go to the next line when there's no room; under about 1140 px the xp, companion and notes buttons share one wrapped row.
- Encounter page: the turn column's range table scrolls sideways and the ammo buttons come first, so both work beside the docked rules.

## Rule hints (3.1.1)
- `hints.rs`: `hint(response, &[rule keys])` on any label gives the tooltip and the click that opens the first rule in the reference; `hint_with` adds a line about the character; `describe` is for buttons (tooltip only). The rules page publishes the house rules and other books' qualities each frame, so pages pass nothing along; with the setting off nothing is published and every hint is a no-op.
- Several rules get a line each; a single one shows in full.
- `trait_list` draws a weapon's effects or qualities as separate labels, each with its own hint.
- Which rules a skill, attribute or injury is about is in core `rules.rs` (`about_skill`, ...), with a test that every key exists.
- Hints use `Sense::CLICK`, not `Sense::click()`, so Tab still goes only between real controls.
- Testing tooltips with scripted input: glide the pointer. After a teleport egui thinks the mouse hasn't moved since the last click and shows no tooltip.

## "What can I do?" (3.1.2)
- The rules are core `options.rs`: `options(&Situation)` gives groups of choices, each with the rule behind it, the character's numbers and, when it can't be done now, why (`blocked`). `warnings` is what weighs on the whole turn (injuries, load, fatigue). Pure and tested; the terminal can use it as is.
- `options_panel.rs` builds the `Situation` from a character record and draws it: on the sheet (between combat and weapons) and on a character's turn in an encounter (`in_combat` leaves out Lucky junk and Trinket). NPCs keep their stat block only.
- Counted in the numbers: Action Boy/Girl, Dodger, Healer, Fast Shot, over-encumbrance, injuries, ammunition, Gatling. Other perks and traits whose text mentions actions, AP or luck are listed with their own text.
- It never spends anything; AP and luck are still changed with their steppers.
- The sheet reads the party's AP once a second. A host sends it with each poll (`Status::ap`), and the player's copy of the party stores it; the GM's own pool isn't sent.
- In `ui.columns` labels are justified; wrap them in a left-aligned layout.

## Sourcebook PDFs (3.2.0)
- `books.rs`: settings (`Settings::books`: path and offset per sourcebook id, viewer, arguments), finding books by file name, opening a page, and what pages use: `line(ui, table, id)` (a "Core Rulebook p. 96" link, nothing when the page isn't known), `source(label, table, id)` (hover and click on a name), `page_link(ui, book, page)`.
- PDF page = printed page + offset. Defaults fit the publisher's PDFs (core and Winter of Atom 2, the others 4).
- No operating system can pass a page to "the default PDF program", so each viewer is told its own way: browsers `file:///...#page=N`, Acrobat and PDF-XChange `/A page=N file`, Foxit `file /A page=N`, Sumatra `-page N`, okular / evince / zathura their own. Automatic on Windows: the default PDF program from the registry (`reg query`) when it's a known one, else Edge. Anything else can be given arguments with {page}, {path}, {url}.

### On the web (8.25.0)
- `fallout_core::books` has the list of books, their offsets and the file names, for the server too. `books::open` in a browser calls `openBook` in `crates/app/web/index.html`, which opens a tab or shows the frame `#book`; the canvas gets narrower and egui follows by itself.
- `books::on_the_site` fills `BookSettings::links` from `AppState::books`, so links look and work as in the desktop app.
- The viewer is `web/src/routes/book`. It's the only page that may be in a frame, and only in this site's own (`pages::BOOK`). `web/pdfjs.mjs` copies its fonts and decoders to `static/pdfjs/<version>`. The "legacy" build of PDF.js is for older iPhones.
- Themes: `Palette` is in `fallout_net::web`, since the account keeps one for "custom" (8.25.2). `web.rs::follow` takes the account's theme at the start, `tell_theme` sends one that's chosen; `web/src/lib/theme.ts` paints the site with it.
- `booksBeside` in `index.html` says whether there's room for a book beside the app; not on phones, whichever way they're held (8.25.1). `openBook` then opens a tab, whatever the setting is.
- Pages of the site use `web/src/lib/Page.svelte` with a table and id, like `books::line` in the app; `Told::of` carries those for perks, traits and the like.
- PDFs are left out of the compression (`packable`): PDF.js asks for parts only when the answer isn't compressed.

## Loot tables page (3.3.0)
- `loot_page.rs`, from the main menu. A search keeps the tables that have a match (by table name, the item's name or the book's name for it), dims the other rows and adds up the chance. `path` remembers the way through tables that lead to others.
- The main menu scrolls when the window is too short for its buttons.

## Rolling loot and dice (3.4.0)
- `loot_page.rs`: each roll is a `Haul` (the `Outcome` from core plus editable `Item`s) in the FOUND list, which stays while tables change: beside the table when there's room, above it when narrow. -/+ moves the first roll with `outcome_at`; it stops once something from the roll was given.
- `gifts()` turns a find into `fallout_db::Gift`s, or `None` when it can't be given (legendary properties go on an item with L on the sheet). Thrown weapons add one weapon line and the number as ammunition. Ranged weapons from the core table bring their ammunition's standard quantity as a second line.
- Loot perks (`LOOT_PERKS`) are only shown as a reminder; the quantity is changed by hand. `mark_changed` after giving makes open pages and joined players read the character again. The character list is read again each time the page opens.
- `dice_window.rs`: state lives in the App. `options_panel::show` offers the character with `dice_window::lend`, which works the numbers out only while the window is open; a different character fills the test in. The last one lent stays after leaving the sheet.

## Crafting page (3.5.0)
- `crafting_page.rs`, from the main menu or "craft" beside the junk on a sheet (`Exit::Craft`; the sheet stays open behind it and is read again on return). Without a character it is only a guide.
- A mod is made for one item: what they own is offered first. Power armor chest pieces and robot bodies take one more uncommon.
- `finish()` spends and gives: a failure costs ingredients only at a cooking or chemistry station. "They have it" waives an ingredient the app doesn't track; it isn't taken.
- The junk counts are the materials (named ones: 5.3.0 and 5.4.0).

## Storefronts (3.6.0) and the icon
- `store_page.rs`, a view on the manage-campaign page. Changes are saved at once, but not in the middle of a drag. Rolled stock leaves out things with no price, one-offs (rarity 9) and books the party doesn't use; anything can be added by hand.
- How many goods a size starts with, and rarity 2 for a traveling merchant, are ours; the rest is from the books.
- `build.rs`: `crates/app/assets/icon.png` becomes the window icon (`cfg(app_icon)`) and, on Windows, an .ico in nine sizes put in the exe with `winresource`. Without the file nothing changes.
- A combo box doesn't wrap in `horizontal_wrapped`: start a row with it.

## Trading (3.7.0)
- `trade_ui.rs`: `basket_ui` (both sides' goods), `Review` (haggling, the GM's own price, the last word) and `TradeDesk` (requests over any page while hosting, drawn from `App::windows`). The storefront page uses `Review` without a request.
- Players shop on the join page (`visit_ui`). A free store takes purchases at once; anything sold still waits for the GM.
- A character whose offline changes wait for the GM can't trade: accepting those replaces the GM's copy, and would undo the trade.
- The open storefront page reads its stores again when a trade changes them.
- Not listed for sale: what's worn or installed, legendary or damaged things, frames with pieces on them, and anything without a price.

## Random encounters (4.1.0)
- `encounter_tables_page.rs`, a view on the manage-campaign page. A roll replaces what's there; "roll one more" and cards add to it. "To the tracker" hands a `Fight` to `EncounterTab::receive`, which makes the encounter (or adds to one), its NPCs, its notes and the party.
- Where the book leaves the number open, `fit` fills an average fight (Winter of Atom p. 42), at most two for each character. NPCs who aren't out for a fight don't count toward the difficulty.
- The GM's Toolkit can be linked in settings like the other books (`books::TOOLKIT`).

## Scavenging (4.2.0)
- `scavenging_page.rs`, a view on the manage-campaign page. The open place is saved whenever it differs from what was saved, but not in the middle of a drag.
- The finds are a `LootPage` of its own, used only for its list (`find_on`, `find_lying`, `finds_ui`) and kept with the place as json (`export_finds`).
- The Toolkit leaves to the GM where the degree's points come off, and what a problem is: both are by chance here, and open to change. The number of inhabitants is the party's, within the range for the scale.
- "Fresh again" lets rolled loot be found again; what a book lists one by one stays gone until that line is empty, and is rolled for after.

## Settlements (4.3.0)
- `settlement_page.rs`, a view on the manage-campaign page. Work stays assigned from day to day.
- `Settlement::end_day` does the book's steps in order. An attack on its way is only on the GM's page; `settlement_view` (net) picks what players get, and `settlement_ui` on the join page shows it with nothing to click, on purpose: they say what they do, the GM runs it.
- The book's New'k has 13 Water with 54 crops, which by its own rule would drink 18; the place gives 18 to make up for it.
- Not worked out: supply lines between settlements (Local Leader 1) and Contractor ranks 2 and 3. The page warns when nobody has the perk or skill, and lets the GM go on.

## Factions (4.4.0)
- `faction_page.rs`, a view on the manage-campaign page. A character without a rank of their own uses the party's; the party tests with its best CHA.
- What a character with their own rank did alone counts for them and not for the party. This split is ours, not the books'.
- Two tests: factions (Toolkit p. 8) and settlements (Winter of Atom p. 39). By the Toolkit, no good influences means no dice, so nothing changes; the page says so.
- A die at or under the rank counts double, so at rank 0 none does, not even a 1.

## UI cleanup (4.5.0)
- `Screen::GmTools` is the main menu page with other buttons (`menu.rs`). A sheet opened from manage campaign closes to it.
- `weapons_table` takes the carried ammo; the ammo button and stepper only show where the table has buttons (the sheet).
- Two inventory columns need 1040 layout pixels, or it stays at one.
- Items window: what's carried takes at most 38% of the height, the list has the rest.

## Codex groups (4.5.1)
- An npc is listed under each of its tags. "Robot" and "Robotic" are both printed in the books and stay apart.

## Table editors (4.5.2)
- `table_editor.rs`, for both kinds. A copy of the encounter deck becomes a 3d20 table, since 52 cards don't fit d20s evenly.
- Rows of a loot table with the same range are one result there.
- Messages have one fixed line: when it came and went, the page jumped under the pointer.

## Characters and npcs (4.5.3)
- `convert.rs`. Character to npc: a Major character with the sheet's own numbers (perks and worn apparel counted), so the builder opens with limits off. The player's notes aren't copied.
- Npc to character: `Creation::from_npc` keeps the draft while creating and fills a page when it's built. An unfinished one opened again later is an ordinary character. Abilities, inventory and description go in the notes on accepting.

## Vehicles (5.1.0)
- `vehicles_page.rs`: list, stat block (`block_ui`, also used in encounters) and builder. `vehicle_fight.rs` is a child module of `encounter_page.rs`, so it can use the tracker's private parts.
- A vehicle `follows` its pilot (or whoever the pilot follows) in the turn order and never has a turn itself. Everyone aboard shares its zone (`move_to`), and `Tracker::range` measures from the vehicle.
- Damage to people is never applied on its own: it goes in `pending`, and "use" fills in the damage form.
- `a_chase` (ignored, needs FALLOUT_DB) runs the tracker without a window.

## Owned vehicles (5.2.0)
- `garage_page.rs` is the campaign's vehicles tab. It and an open encounter change the same vehicles, so switching tabs makes both read again (`refresh`).
- `settlement_page::stock_rows` and `stock_weight` list and weigh a stockpile or a trunk.
- Players get `VehicleView` in `Status`, without the GM's notes.

## Specific junk (5.3.0): `junk_ui.rs`
- The switch is in the header of manage campaign. Switching to specific names who still has generic junk; each card gets "sort out junk", and a sheet asks once by itself when it's opened.
- With specific junk the sheet's junk line becomes a section: materials by rarity, add material, what's still generic, and break down for junk items among the misc entries.
- Joined players follow the host's switch. The terminal version lists the materials and can only fill generic junk in at random.

## Specific junk in crafting (5.4.0)
- `CraftingPage::by_name` decides: the character's party, or "show specific junk" when nobody is chosen. Below the materials it says what the book asks for, and that they're a placeholder. Repairs ask which workbench.
- Settlements still count by rarity.

## Back and close buttons (6.0.0)
- `widgets::inverted` for everything that goes back a page or closes a window: back, close, cancel, later, leave, the x's, main menu and exit. "keep" and "no" beside a delete question stay plain, and so do the small x's that take something off a list.
- egui's own window x has no style, so `widgets::invert_close(ctx, shown.as_ref())` paints over it. Call it after `show` on any window with `.open(..)`, and look at it again after an egui upgrade.

## Companions (6.1.0)
- The roster offers "choose a dog / robot / someone" to characters with the perk and no companion. The armor counts by hit location in the encounter tracker (`PartyNpc::armor_at`) and shows in the stat block (`dressed`).
- The sheet's three-column line needs more room when "de-level" is there: it was running off the right edge.

## GM helpers (6.2.0)
- `aftermath.rs` (part of the encounter tracker): "after the fight" takes the place of damage and turn on the right. It holds the XP, the bodies and the finds. `leavings.rs` (part of the loot page) fills the finds and uses the loot page's own list to hand them out. The ignored test `every_body_can_be_searched` prints which inventory lines stay plain text (`SHOW=1` prints everything).
- A group's turn goes on as long as one of its members stands, even when the one it's listed under is down (`first_in`, `standing`).
- `hazards_page::HazardList` is shown in GM tools and under DAMAGE, where a roll fills in the damage, type and piercing.

## On the road (6.3.0): `travel_page.rs`
- A campaign tab with four views. It never changes the campaign page itself: `show` returns a `Wish` (roll on an encounter table, go to scavenging, read the characters again, switch the thirst rules) and `CampaignPage::grant` does it.
- Time and exposure shows what will happen before it does. Dehydration needs dice, so `Hours::seed` makes the preview and the real thing roll the same.
- `TablesTab::roll_on` opens a table and rolls on it for another page.

## Gambling, smelting, treatment, ratings (6.4.0)
- `gambling_page.rs`: a campaign tab. Nothing changes until "settle" or "pay up"; characters can't go below 0 caps, so a debt is only a warning.
- Smelting is a tab of its own in crafting. It shares the dice with the recipes, so switching to or from it clears them.
- `clinic_window.rs` opens from a medical storefront ("treat someone") that's at least a first aid station. Rads lower the most HP it can heal to (everywhere else too since 6.4.1).

## Rads and HP (6.4.1)

- Changing rads always goes through `Db::set_rads`, which saves rads and current HP together: the sheet's stepper, the campaign cards and radiation damage in the tracker (`Member::set_rads`). A character loaded with more HP than their rads allow is read as being at the maximum.
- Campaign cards show the maximum without rads in dim text ("10/10 of 15"); on the sheet it's in the health hover.
- Radiation damage that leaves 0 HP starts dying, like any other damage. With a maximum of 0 the tracker says they can't be stabilized yet.
- Using a consumable keeps its place in the list, so clicking `use` twice uses the same thing twice.

## The phone version (7.0.0)

- `docs/android.md` has how the app gets onto a phone and what's different there. On a computer, `--phone` shows it in a phone-sized window.
- The app is a library now (`lib.rs`); `main.rs` only starts it. New modules: `platform` (computer or phone) and `android` (only compiled there).
- The top bar's theme, crt and about are in the settings window on a phone; the menu has new character, characters and join a game.
- `settings_ui::show` returns `Wants`, what the settings can't do by themselves (connect, other game data, save a copy, palette, about).
- Long notes scroll in their window (they used to push the save button off a small screen).

## The sheet's sections and pinned lines (7.3.1)

- Weapons and inventory open and close like "what can I do?" (`sheet_page::fold`), open at first.
- `sheet_page::pinned` draws the name, level and SPECIAL over the top of the page once the real SPECIAL line has scrolled under it. It's drawn after the scroll area, in the same layer, and takes the clicks that would go through.
- In one column, the buttons for xp, companions and notes are beside the name.

## Letter spacing and the scroll bar (7.3.2)

- egui can only space out single pieces of text, so `font::spread` changes the font's own table of widths (`hmtx`) as it's loaded, in every font the app uses. Everything that measures text follows by itself.
- `scale::px` and `layout` count a font with wider letters than the built-in one as a bigger font, so tables turn into cards in time.
- The scroll bar has 10 points of its own (`floating_allocated_width`), everywhere.
- Encounters are renamed in the list or on their own page. "remove" in the turn order asks first; it used to be under a combatant's details.

## The campaign builder (7.4.0): `crates/campaign`

    cargo run -p fallout_campaign --release      # binary: fallout_campaign
    FALLOUT_DB=/path/to/fallout_2d20.db cargo test -p fallout_campaign -- --include-ignored

- It borrows the main program's look: `fallout_app` is a library whose `shell` (connection, style, window size, CRT), `topbar::titlebar` and `look`, `settings`, `settings_ui`, `theme`, `widgets`, `scale`, `files` and `books` are public. Its icon comes from `crates/app/build.rs` too.
- It has the main program's settings: the same bar, settings window and palette editor, on the same `settings.json`. Only the campaign and page it was on are its own, in `campaign_builder.json` beside it.
- `settings::SettingsFile` lets several programs change one file. `save` writes only what was changed since the file was last read, on top of what it says now, and `refresh` takes in the others' changes without losing one that isn't saved yet. Both programs refresh when their window gets the focus back (`Shell::came_back`). When the other one chose a different database, the builder connects to it by itself; the main program says so in the settings and waits for "connect", since a sheet may be open.
- A sourcebook the settings don't have yet is looked for in the folder of one they do, and added when it's there. One that was cleared stays that way.
- The pages change `Open::o` freely. `Open::settle`, once a frame, works the levels out again when something differs and saves it when they pause. A new page needs nothing more than that.
- The ignored tests run the whole program without a window: they look for text on the screen and click it.
- The Starter Set's adventure booklet is book 101 in `books::BOOKS`.

## Running a game (8.0.1)

- `App::sheet_from` is the page a sheet was opened from (manage campaign, npc codex, manage parties, manage players); leaving goes back there, and `Creation::home` names it on the button. `CampaignPage::returned` reads the party again without losing the view, the open encounter or the ticks. From "manage characters" a sheet still leads to the main menu.
- `Settings::campaign_party` is the party manage campaign opens on.
- `CampaignPage::party_changed`: besides changes to a member, someone new in the party (or gone from it) reads it again. Newcomers are ticked for awards, the others keep their tick.
- Attacks in the encounter tracker: `attack.rs` (a child module of `encounter_page.rs`) for the panel, `fallout_core::attack` for the numbers. Characters' weapons, NPCs' attacks and a manned vehicle gun all become an `Attack`. Rolling to hit takes the attack's own round (ten for Gatling, X for Ammo-Hungry), extra shots go with the damage, and damage rolled without a test takes both. An attack is rolled once; "new attack" starts the next. Damage with a target goes into the damage form with a random location and still has to be applied. NPCs' ammunition isn't tracked.
- `app::tests::running_a_fight` (ignored, needs `FALLOUT_DB`) goes through all of it in the whole program, without a window.

## Updates (8.0.2)

- `fallout_net::updates` asks GitHub for the newest published release (`releases/latest`: no drafts or pre-releases), or a certain version's. Only addresses under this project's own downloads are kept. Nothing is installed: the app opens links in the browser.
- `updates.rs` in the app looks once at the start (`Settings::check_updates`) and when asked in the about window. A newer version shows above the menus; failing to look only shows in the about window.
- The files are found by the end of their name: `-windows-update.zip` (no database) and `-android.apk`. Without one, the button opens the release's page.
- `fallout_net::mismatch(host, player)` words what's said when versions differ. The host sends it to whoever is refused (so older apps show it too) and logs their version.
- `updates::tests::github_has_the_releases` (ignored) asks the real GitHub.

## New versions of a character (8.0.3)

- "new version" on manage characters and beside "open" on the join page: `Creation::again`. The pages are filled in from the finished character (`Source` in `creation.rs`), and nothing is written until the review page is accepted; then all steps are saved at once, or none.
- Another origin or level keeps what it can (`carry_over`): SPECIAL within the new limits, tags, ranks, and perks. Perks that don't qualify any more are marked on the perk page, as always. Ranks from going up in level are on top of the pool (`SkillPlan::set_extra`).
- They keep what they carry unless "start over with the background's equipment" is picked (`Source::hand_over`), and their notes and recipes. They start healthy.
- `Db::outside_books` lists a character's origin, background and perks from books a party doesn't use. It's shown when bringing one in and in "player / party", and the host's log has it. It never stops anything, and it doesn't look at items.
- `CharacterSummary::title` is "Gwen (Nightkin)".
- `creation::tests::a_new_version` (ignored) makes every character of a database again, as they are and as every other origin.

## One-click upgrade (8.0.4)

- `updates::Upgrade` is one button for the menu's notice, the about window and the join page. The join page asks for the host's version, which needn't be the newest. Only for newer versions: never back.
- Only the version number comes from the host. The file is this project's own release on GitHub, over https, and has to match GitHub's checksum (`fallout_net::updates::fetch`).
- Windows (`upgrade.rs`): the `-windows-update.zip` is unpacked in memory, and only the program, the campaign builder, readme.txt and LICENSE are taken from it; never a database. Everything is written as `.new` first; the old files are renamed to `.old` (a running program allows that) and removed at the next start. If one can't be replaced, all go back.
- It restarts by itself from the menus and the join page, when nobody is hosting or playing and no character is open; else there's a "restart" button. The new one starts after the window has closed (`restart_now`), so settings are saved and the database is free.
- Android doesn't let an app replace itself unasked: the button downloads the apk by its usual name (`fallout_2d20-<version>-android.apk`), and the player opens it. Elsewhere there's the release's page.
- `upgrade::tests::a_real_release` (ignored) downloads 8.0.3 from GitHub.

## The sheet for play (8.1.0)

- The rules behind the sheet's buttons are in `fallout_db::play` (`Change`, `Db::play`), no longer in `Creation::apply_sheet_action`: the app, its terminal version and the website all use them. A change says by how much, not what it becomes, and names the item at a place in a list, so an old screen can't change the wrong thing. Buttons that only open a window stay in the app.
- What the sheet and the review page print (weapon rows, carried mods, weight, mod names) is in `fallout_db::rows`.
- `Rulebook::sheet` makes the whole sheet as plain values for the web page.

## Inventory and mods on the web (8.2.0)

- The add / remove windows, the mods window, the frame window and the legendary window make their changes with `Db::play` too (`Change::Add`, `Attach`, `OnFrame`, ...). The rules the windows only showed are now checked there as well: a mod has to fit the item, a closed slot stays closed, a legendary effect has to be one of the item's.
- `Played::at` is where a weapon is after a mod change: taking a bayonet off removes a weapon, which can move the others.
- `fallout_db::items`: the catalog for "add things", what fits an item, and the slots of an item they have. Groups (`apparel_group`, `ammo_groups`) are in `rows`.
- What a custom kind of ammunition does is about the game, not a character, so players can't change it on the web.

## Level up on the web (8.3.0)

* `core/src/level_change.rs`: `LevelChange` (up or down, the skill, the picks
  with their decisions) with `apply`, `working`, `problem` and `check`, moved
  from `levelup_flow.rs`. The window and the terminal keep only what's on screen
  and build one of these; the web page (`Level.svelte`) does the same.
* `Change::Level { from, change }` goes through `Db::play` like everything else.
  `check` goes over all of it again: the xp, the skill, how many perks, each
  perk in order. `from` keeps a second tap or another device from adding a
  second level. `Change::Flag` flags a perk.
* `POST /api/characters/{id}/level` changes nothing: it's given the choices so
  far and says what there is next (`Rulebook::levelling`), with the decisions a
  perk can have, ready to send back.
* Two fixes for every version: flags on perks they don't have yet were lost with
  a level, and a perk from a magazine or book that they already had blocked
  going up.
* A character in no party can take perks from every sourcebook when none are set
  for "no party" (on the web's server).

## Publications (8.4.0)

* `Change::Use` of a publication (`ConsumableInfo::teaches`) also calls
  `Db::set_read` with the level they're at. A magazine still works once as an
  active effect; a rare book does nothing but open its perk.
* `Change::Read { id, on }` adds or removes one by hand, by the perk it teaches:
  the "publications read" window (`ConditionsWindow::Reading`), its page in the
  terminal and `Reading.svelte`. Master Infiltrator is in no book, so the GM says
  when it's marked.
* The names, texts and how each stands come from `play::publications` and
  `play::reading`; `ReadingState` is in `core/src/record.rs`.
* `PerkFilter::unread_magazines` is off to start with, or 95 perks nobody can take
  would fill every list. Flagged ones are always shown. The web leaves them out.
* "only publications" (8.4.1, `PerkFilter::only_publications`): perks they can take
  now from something they read. The box is only there while there is one;
  `offer_publications` switches it off when the last one goes, or the list would
  stay empty with no box to change it.
* Learned perks that always count are in the numbers: `derived.rs` (damage
  resistance, maximum health) and `perk_effects.rs` (combat dice). Those for the
  whole party only change the one who learned them: the others add theirs by hand.
## Character creation on the web (8.5.0)

* What the special and background pages decide moved out of the app, and both
  sides use it: `SpecialDraft` in `core/src/special.rs`, and `Kit` in
  `crates/db/src/background.rs` (choices, rolls, ammunition, the inventory). The
  egui and terminal pages only draw them.
* `crates/db/src/making.rs` has the web's side. The page holds a `Draft`, which is
  only what was chosen; each answer is worked out from it from the start, and
  what no longer goes together is dropped, with a note for perks and skill points.
* Rolls are kept in the draft as seeds, so they stay the same between answers and
  their results come from the server's tables.
* Perks are chosen as for a level up from the level below with none taken
  (`LevelChange`). A perk can add skill points, so the skills step can be open
  again after it.
* An unfinished character is saved like the app's, with the steps that are done.
  Reopened, its background says "chosen and saved" (`Chosen::kept`): the record
  has the things, not the choices.
* `creation::tests::made_on_the_web` (ignored) makes one of every origin that way,
  opens it in the app with every page done, and compares what both make of it.

## New versions and players on the web (8.6.0)

* What goes along to a new version is in `crates/core/src/again.rs`, for the app
  and the web: skill ranks from levels, skills and perks as far as the new origin
  allows, and what's handed over at the end.
* `making::Basis` says what there is already: nothing, an unfinished character, or
  a finished one that's made again. `Draft::again` remembers which origin, level
  and traits the choices were filled in for; with others they're filled in again.
* Nothing is stored on the way, as in the app. The page keeps the draft in the
  tab (`sessionStorage`), so a reload doesn't lose it.
* `creation::tests::made_again_on_the_web` (ignored) compares it with the app's.
* A GM's `PUT /api/gm/characters/{id}/place` sets player and party. The desktop
  used to send its own over that; now `remote_links` has the player and party both
  sides last agreed on, and whichever side changed counts. When both did, the
  desktop does. A party that isn't online there is never taken over.

## Stores on the web (8.7.0)

* `crates/server/src/shops.rs` uses what the LAN host does: `shop_view`,
  `trade_summary`, `quote`, `settle`, `Db::trade`. What a character brings to
  haggling is `trade::haggler`, for the app's `Review` and the web's page.
* A trade is made on the server, also when the desktop app answers it
  (`WebSync::answer_trade`), so there's one place where goods can't be sold twice.
  `TradeDesk` takes a `Counter`: this network, or the web. With requests at both,
  the ones at the table come first.
* The page asks the server for the sum, and sends the caps it showed: a purchase
  at another price is refused. `once` is the page's name for a trade, so a lost
  answer doesn't buy twice.
* Requests are in `accounts.db` (`trades`). Answers show for a day and are kept
  for thirty.

## Companions and vehicles on the web (8.8.0)

* `crates/db/src/company.rs` makes both into plain values, and has the players'
  changes: they're `Change`s like the rest of the sheet, so taps add up, and one
  sent twice counts once. The rules are `PartyNpc`'s own.
* `web/src/lib/Party.svelte` is the sheet's "party" tab, there only when there's
  something in it.
* `web_sync.rs`: stores and companions go the same way (`Both`): take over what
  was done there, then send what's here. What isn't theirs any more goes first.
* A companion changed by its player marks its owner as changed, on the web and on
  the LAN: an open sheet, the party's list and a fight read it again.

## Settlements and factions on the web (8.9.0)

* The server makes them with what the LAN host uses (`settlement_views`,
  `faction_view`), so both show the same. Since 8.12.0 from its own database, not
  from the game database (8.18.0).
* `reputation` in the server's `sheet.rs` picks this character's own rank: the
  others' never leave the server.

## The party page (8.10.0)

* `crates/server/src/party.rs`: a change is one of the sheet's (`play::Change`)
  with `who` it's for, or for the pools. `sheet::change` makes them for both
  pages, with the same history.
* `web/src/lib/play.svelte.ts`: `Taps` is what adds up taps, sends them and tries
  again; `Play` is a sheet and `PartyTable` a party. The next GM pages go on it too.

## The fights page (8.11.0)

* `crates/server/src/fights.rs`: a `Stage` is the fight with its people; `act` does
  one thing in it, `shown` is all the page needs. What a character loses goes
  through `sheet::change`, so it's in their history.
* `next` says which turn it saw, so two devices don't skip somebody.
* `web/src/lib/fight.svelte.ts` is `Taps` again. A damage roll fills in the damage
  form; nothing is taken off anybody until "apply".
* The desktop app's fight page reads the fight again before each change, since the
  web can change it in the meantime.

## The places page (8.12.0)

* `crates/server/src/places.rs` and `factions.rs`, with a `Stage` as for fights.
  `act` does one thing, and it's saved after each, since taking something from the
  stockpile changes a character too.
* `end_day` says which day it saw, so two devices don't end two. Text says what it
  was before, and is refused if somebody else wrote there meanwhile.
* Things in a list are said by their place in it and what should be there.
* The desktop app's pages keep `saved`, the one they read. `store` adds what the
  web did since (`with_days`, `with_deeds`), and `refresh` runs when it did.

## The rolls page, and places to scavenge on the web (8.13.0)

* `crates/server/src/rolls.rs` and `scavenging.rs`, with `finds.rs` for the list
  of finds that both have. `gm_book` is all they roll on, kept until the tables, the
  codex or the game data change.
* New finds and encounters come in front, so the pages count them from the end, and
  say which table or title should be there.
* A search sends the dice that stay, and `null` for those to roll. "Find it" says
  how many searches it saw, so two devices don't take it twice.
* `LootPage` keeps a `Loot` for rolling and naming things. `PlacesTab::keep` saves
  the open place with what the web did there since.

## "Manage campaign" in the browser (8.14.0)

* `CampaignPage` is compiled for the browser, since 8.18.0 with all its views.
  `refresh_shared` has every tab read again what changed elsewhere; a tab first
  saves what's open. Of `trade_ui` only the players' requests (`TradeDesk`)
  aren't compiled: they need a host. "Trades" on the site has them.
  Anything that would be saved nowhere but in the page has to be hidden as well,
  such as "copy and edit" on an encounter table.
* `WebApp::campaign` stays while a character is open, so "back" goes there. The
  address is `/app/#campaign/<party>`.
* `keep_up` runs `GmSync` after the characters. `Link::unsaved` is for the question
  when the page is closed.

## Custom items (8.16.0): `workshop_page.rs`

* Under gm tools. A tab for each `ItemKind`; the list has the books' items too, to
  look at and to start from.
* `Editor` holds the draft, and what it does as text (one to a line). On a wide
  window the item as it is so far is beside the form, else under it.
* The mods of a slot are those that go on something with the same skill (or type of
  apparel), and any already chosen; "every mod" has the rest.
* On the web it's there for the GM since 8.19.0 (`Desk::Gm { web: true }`): saving and
  deleting are `Wish`es, the server does them, and the page shows them with the next
  news. Nothing is saved in the browser's own database first.

### The codex on the web (8.20.0)

* `NpcPage::on_the_web()`, at `/app/#codex`, only for a GM. `Save` and `Delete` come
  back as an `NpcAction`, `done` says how it went, and the list is read again when
  `fallout_net::NPCS` is marked. The builder has `web` for this: `outgoing` is what's
  to be sent, and it only closes when that's saved.
* Files go through `files::ask_file` / `picked` / `give`.
* A character made from an NPC goes back to the codex.

### Vehicle models on the web (8.22.0)

* `VehiclesPage` at `/app/#vehicles`: with `web` set, saving and deleting are a
  `ModelWish`, and `done` says how it went. "save" keeps the editor open, so after it
  the next one is a change to what was sent.
* `CampaignPage::rule_wish` is a rule to change; the button is chosen once the news has it.
* The garage and an open fight read the models again when `fallout_net::MODELS` is marked.

### Tables on the web (8.21.0)

* `LootPage` at `/app/#loot`, and `TablesTab` in the campaign page. With `web` set,
  saving and deleting are a `TableWish`; `table_done` says how it went. The editor
  can't be used while it waits.
* Both read the tables again when `fallout_net::TABLES` is marked, but not under an
  open editor. `was` in the editors is the table as it was opened.

### Players' own items (8.17.0)

* The same page with another `Desk`. `Desk::Player`: "make an item" in a joined game
  (`JoinPage::workshop`) and "your own items" in the browser (`/app/#items`). The
  editor sends to the GM instead of saving. `Desk::Gm` lists what players ask for on
  top; "look at it" opens it in the editor, with approve and decline.
* What the page can't do itself comes back as a `Wish`; `done` tells it how that
  went. An approved item is saved before the answer is sent; when the answer doesn't
  arrive, approving again saves the same item.
* The number waiting is on the "gm tools" and "custom items" buttons (`App::read_asked`:
  the host's own database, and `WebState::requests`).
* On a narrow screen it's the list or the picked item, not both.

### The campaign builder on the web (8.23.0): `app/src/builder`

* The builder's pages moved from `crates/campaign` into `fallout_app`; `Builder` has
  which campaign and page are open. `crates/campaign/src/app.rs` is the window around it
  (settings, database, `campaign_builder.json`), `WebApp::builder_ui` the one in a browser,
  at `/app/#builder/<campaign>`.
* `Env::web`: only campaigns for a party are listed or made, and the words for where
  fights and places go are others.
* `Open::catch_up` takes over what somebody else changed in the database: before every
  save, and in `Builder::reload` (another page, the window's focus, news from the server).
  Undo steps get it too, so undoing never takes back what the other side did.
* `web::today`: SQLite in a browser doesn't know the time zone.
* Tests: `somebody_else_writes_too` in `crates/campaign`.
