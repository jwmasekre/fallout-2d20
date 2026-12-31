# fallout_2d20

this application is intended to assist users in the creation of characters for the 2d20 ttrpg system. it has a secondary function in assisting the users in managing/maintaining their character during gameplay. it has a tertiary function of assisting the gamemaster in tracking various aspects of gameplay.

to start, the app should run on windows and linux. once functionality is complete, we'll look at macos, ios, and android. i would like a tui version as an easter egg as well. the gui version of the app should support keyboard navigation (arrow keys, tab/shift+tab, space, enter, etc).

we are not locked into the current db schema. if there are improvments to be made, we should make those improvements. schema provided in this doc are for reference, specifically since the db is already populated with data.

## roadmap

* 0.1 - base functionality development
    * 0.1.0 - initial setup
        * 0.1.1 - themes, main menu, db setup (sqlite)
        * 0.1.2 - new_character page (origin/trait select)
        * 0.1.3 - special stat assignment 
        * 0.1.4 - skills assignment 
        * 0.1.5 - perk selection
        * 0.1.6 - stat calculation and review
        * 0.1.7 - equipment selection
        * 0.1.8 - review and acceptance page
        * 0.1.9 - cleanup and testing
    * 0.2.0 - full character build pages/logic
        * 0.2.1 - save
        * 0.2.2 - load
        * 0.2.3 - import
        * 0.2.4 - export
        * 0.2.5 - character sheet
    * 0.3.0 - view character sheet, character saving, loading, importing, exporting
        * 0.3.1 - equip/unequip apparel/modules
        * 0.3.2 - increase/decrease hp, lp, rp
        * 0.3.3 - increase/decrease xp
    * 0.4.0 - interactive character sheet
        * 0.4.1 - level-up button
        * 0.4.2 - skill add
        * 0.4.3 - perk add
        * 0.4.4 - review and accept
        * 0.4.5 - de-level workflow
    * 0.5.0 - levelup workflow
        * 0.5.1 - add/remove items
        * 0.5.2 - add/remove weapons
        * 0.5.3 - apply perk modifiers
    * 0.6.0 - inventory management
        * 0.6.1 - scale to font size
        * 0.6.2 - rehome functions and structs
        * 0.6.3 - "reactive" (960px - 1920px)
        * 0.6.4 - high dpi considerations
    * 0.7.0 - ui cleanup - ready for testing
        * 0.7.0-beta.0
        * 0.7.1-rc.0
        * consider dependency upgrade (such as sdl2 to sdl3)
* 1.0 - base functionality
    * 1.0.0 - mvp
    * 1.1.0 - gm tools - party viewing
    * 1.2.0 - gm tools - party stat managment
    * 1.3.0 - character history (backups)
    * 1.4.0 - consumable use logic
    * 1.5.0 - addiction/disease/exhaustion logic
    * 1.6.0 - mod handling - weapon builder
    * 1.7.0 - mod handling - apparel builder
    * 1.8.0 - ui cleanup - ready for testing
        * consider dependency upgrade (see above)
* 2.0 - player experience update
    * 2.0.0 - characters can be fully managed by users
    * 2.1.0 - npc data and management
    * 2.2.0 - npc builder: new / copy and edit / edit custom npcs, ignore-limits checkbox, level up, export / import (single and bulk)
    * 2.2.1 - npc promotion (legendary / major), templates (alpha, glowing, rabid, scorched, ghoul), human conversions
    * 2.3.0 - ally management (assign npcs to characters), companions, automatrons, npc reputation (0-5 rank and notes per player character per npc; only characters in the party the npc is associated with). party npcs are the party's own copies; companions level with their owner and take companion perks; live HP, luck, injuries, notes. automatron builder: stats and requirements, no materials or crafting rolls
    * 2.4.0 - gm console - encounter tracking: saved encounters per party; party characters, party npcs (companions / allies act on their owner's turn), codex npcs (several at once, numbered) or new ones; turn order by initiative with gm tie-breaking and the initiator's turn; range by zones or pairs; hp, luck, ammo, injuries (written back to characters / party npcs); damage helper (resistance, piercing, hit locations, critical hits, dying)
    * 2.5.0 - gm console - extended test tracking (gm's toolkit: effort, breakthroughs, resistance, difficulty, time limit, possible skills, 2 + rank CD per success, AP options, breakthrough benefits, attempt log) and variable initiative in encounters
    * 2.6.0 - gm console - client/server LAN interactions: the gm hosts parties (join codes) from "host a game"; players find them with "join a game" (LAN discovery), pick or make a player on the gm's db, and keep local copies of that player's characters in step (gm's copy wins in a session; offline changes go to the gm to accept); players can bring in characters they built, see the party overview, and look after their companions
    * 2.7.0 - ui cleanup - ready for testing
        * terminal version (tui): character creation, character sheets and level up / de-level, in ratatui. runs with `--tui`, or from the gui main menu with the hidden ` (backquote / tilde) key, which opens it in its own console window. uses the gui's theme colors or the terminal's own (a setting). the pages are children of the gui's page modules, so both share one set of rules and saves. gm tools stay in the gui
        * 2.7.1: the terminal sheet does everything the gui sheet does: add / remove weapons and items (with carried mods), weapon and apparel mods, legendary effects, power armor frames and pieces, fatigue, addictions, diseases, and the companion / allies window (add from the codex, hp, luck, injuries, notes, reputation, companion levelling and perks). american english spelling throughout
        * consider dependency upgrade (see above)
* 3.0 - gm experience update
    * 3.0.0 - campaigns can be fully managed by gms (skipped for now)
    * 3.1.0 - add cheetsheet and hint functionality: rules reference (F1 or the rules button) docked, floating or in its own window, and F1 in the terminal; searchable, page references, house rules
        * 3.1.1 - hints on the character sheet: hover shows the rule (and a skill's target number and critical range), click opens it in the reference (on by default, a setting turns them off); "own window" is now "pop-out"
        * 3.1.2 - "what can I do?" on the character sheet and on a character's turn in an encounter: the actions, attacks, AP and luck spends with the character's own numbers, and what they can't do right now and why. joined players see the party's AP
    * 3.2.0 - integrate references, the way chummer does: the user links their own pdfs (path and page offset per book, in settings) and page references open the pdf at that page. page numbers for weapons, apparel, consumables, ammo, gear, robot modules, diseases, perks, traits, origins, backgrounds, qualities, damage effects, legendary effects, npcs and the rules reference
    * 3.3.0 - add loot tables: every table from the books (core loot, publications and their issues, rare books, legendary properties, junk items, winter of atom's scavenging tables) with each result's chance, searchable for where an item turns up. all tables have one shape in the db (loot_tables, loot_rows), background rolls use them too
    * 3.4.0 - add dice roller/loot table roller: roll on any loot table (dice, path through tables, moving a roll with luck), change quantities and give what's found to a character. dice window on any page (f2) for skill tests, combat dice, hit locations and any other dice, using the open character's numbers
    * 3.5.0 - add crafting guide: every recipe from the books by workbench, what each needs and whether a character can make it (perks, found recipes, materials). crafting rolls the test, uses the ingredients and adds the result to the character; also ammosmith, super duper and repair materials
    * 3.6.0 - gm tools - storefront creation: each party's stores (type, size, keeper, caps, prices), with stock rolled from the loot tables or all books and changed by hand; availability rolls for something rare; copy the price list as text. the app takes an icon from crates/app/assets/icon.png
    * 3.7.0 - storefront user view: players in a hosted game visit the stores open to them and ask to buy and sell; the GM haggles it out and approves. per store (off by default), players can buy without asking. the GM can also trade for a character without the network
    * 3.8.0 - skipped: released as 4.0.0 instead, ui cleanup moves to 4.5.0
* 4.0 - gameplay integration update
    * 4.0.0 - better utility for gameplay: everything from 3.x (rules, sourcebook links, loot, dice, crafting, storefronts), and the app has its own icon
    * 4.1.0 - add encounter tables: every random encounter table from the core book, the gm's toolkit, winter of atom and royal flush (with its 52-card encounter deck, kept per party). a roll follows on to the tables it leads to, says who turns up and how many, and how hard a fight that is for the party (xp budget); change it and send it to the encounter tracker. encounters have notes. adds the mole rat, missing from the codex
    * 4.2.0 - add scavenging locations and management: each party's places to search, rolled up from the gm's toolkit rules (kind, scale, how searched it is, level, loot, inhabitants, obstacles, hazards) or copied from the 13 in wanderer's guide and winter of atom, with places inside places. search with the party's dice, take what's found and hand it out, send whoever lives there to the encounter tracker; what's been searched, found and dealt with is remembered
    * 4.3.0 - add settlement management: a party's settlements day by day (settler's guide): what's built and what it gives, who does what, construction from the stockpile, trade and caravans, stores' income, reputation, cashing out, attacks. the end of the day works all of it out. start from scratch or from one of the book's four places. the gm runs it; players in a hosted game see how it's doing and what their characters could do there, and say so at the table
    * 4.4.0 - add faction management: reputation (0 to 5) with factions and settlements, for the party or for a character of their own. 57 from the books with their starting ranks, or your own. note what was done for and against them, roll the reputation test, ask for help or supplies. players in a hosted game see where they stand
    * 4.5.0 - ui cleanup, from the notes of 2026-12-22. weapons table: ammo count with -/+, swap between kinds of ammo and see what it changes. inventory in two columns by default. add/remove items: bigger, ammo grouped by caliber, consumables by type; your own ammo's effects can be written there. "title bar". inverted headings under "what can i do?". injuries from the sheet. gm tools menu. attributes in the turn order
    * 4.5.1 - tie an npc from the party or the codex to a storefront: their name, barter and stat block; group the codex by tag or family
    * 4.5.2 - custom encounter tables and custom loot tables, from scratch or copied from any table: 1 to 10 d20s added up, results spread out evenly on request, chances shown, gaps pointed out. they're listed with the books' and work where those do
    * 4.5.3 - make an npc from a character (codex or manage characters; opens in the npc builder) and a character from an npc (codex or the party's npcs; goes through character creation with name, level, origin, special, tags and skills filled in as far as the rules allow)
    * 4.5.4 - what the custom kinds of ammunition do (AP, HP, JSP, P+, SWC, surplus, junk, shells, grenades, .38 in a .357...)
    * 4.5.5 - pulse rounds against robots and power armor: an asterisk on damage and type, with the numbers on hover
        * consider dependency upgrade (see above)
* 5.0 - expanded rules update 1
    * 5.0.0 - skipped: what 4.x added (settlements, factions, scavenging, encounter tables) is the expanded rules
    * 5.1.0 - add vehicles: the 13 from the wanderer's guide and royal flush, and your own (gm tools, vehicles). royal flush's rules, in the rules sidebar too. in an encounter: put a vehicle in the fight and people in it, drive it on the pilot's turn, fire its guns, ram, lose control; hits go by its own locations and scale, and what happens to whoever is aboard is rolled and listed to apply
    * 5.2.0 - add vehicle management: a party's vehicles (manage campaign, vehicles), the party's by default or a character's. fuel and travel, repairs, mods and a trunk of real items; a fight with one changes the same condition. royal flush's five mods, or your own (gm tools, vehicles). players in a hosted game see them
    * 5.3.0 - add specific junk: manage campaign has a switch, junk generic or specific. specific gives the inventory a junk section with the named materials (Wanderer's Guide), and generic junk has to be given a name (by the player or the gm) before it can be used. going back to generic keeps the names; anything added after is generic. junk items like a desk fan break down into materials
    * 5.4.0 - enable specific junk requirements for crafting: with specific junk, recipes and repairs ask for materials by name, in the book's amounts. which materials are placeholders for now (docs/junk-recipes.csv lists them all); rows in recipe_materials replace them
    * 5.5.0 - ui cleanup, released as 6.0.0
        * consider dependency upgrade (see above)
* 6.0 - expanded rules update 2
    * 6.0.0 - ui cleanup: every button that goes back a page or closes a window has inverted colors
    * 6.1.0 - companions: the settler's guide's twelve, dogmeat's dog and its armor (docs/book-audit.md has the whole list)
    * 6.2.0 - gm helpers: quest and challenge xp beside the xp box, "after the fight" in an encounter (xp for the npcs, searching, butchering and salvaging the bodies), npcs that act as a group, traps and hazards with damage to roll
    * 6.3.0 - on the road: manage campaign has a travel tab with journeys (three books' rules), camps, time and exposure (hunger, thirst, tiredness, heat and cold for the whole party), weather and terrain. the optional thirst rules are a switch there
    * 6.4.0 - gambling (a tab in manage campaign), mining (an ore loot table, and smelting in crafting), clinic services ("treat someone" at a medical storefront), and outlook, defenses and water for places the party visits (factions)
    * 6.4.1 - each rad takes 1 off maximum HP everywhere (sheet, campaign, encounters, joined players, clinics); RadAway and the like cure rads when used; irradiated food and drink is rolled for
* 7.0 - android
    * 7.0.0 - the player's side on android phones: creation, sheet, level up, crafting, dice, rules and joining a game. the database is chosen once on the phone. github builds the apk
    * 7.1.0 - the five npc packs (hollywood heroes, rust devils, enclave remnants, reilly's rangers, mariposa military base): npcs, gear, places, encounter tables and hazards
    * 7.2.0 - the quest books (astoundingly awesome tales 1-5, into the abyss, one last visit): npcs, gear, places, encounter tables, hazards and the rules for being under water
    * 7.3.0 - the poster map packs (vault, wasteland locales): npcs, places, tables and hazards, a link from a place to its map in the pdf, and loot whose quantity is rolled when it's found
    * 7.3.1 - from trying it on a phone: clean text, nothing off the right edge at small fonts, pages that roll on after a flick; on the sheet, weapons and inventory close, and the name and special stay at the top
    * 7.3.2 - encounters can be renamed, anyone in the turn order removed, room for the scroll bar, and a letter spacing setting
    * 7.3.3 - choose a font on the phone
    * 7.4.0 - the campaign builder, a program of its own (fallout_campaign) on the same database: templates and questions from how the quest books are built, the level the characters will be at every fight and quest with how hard it is and where more xp is needed, a quest map, ideas to roll, cast and places, session tracking, export to markdown, and sending fights and places to a party
* 8.0 - web
    * 8.0.0 - the player's side in a browser, from a server at home (docs/web.md): accounts by invite (password or google), the desktop app and the server keep the parties that are online the same, earlier versions of characters, docker image from github; on the lan, players make a new character from "join a game", and ones made elsewhere show up there straight away; the sheet's inventory opens the stores of the game, and new characters keep to the hosted party's sourcebooks; the gm's top bar shows the join codes
    * 8.0.1 - running a game: manage campaign opens on the last party, sheets lead back to the page they were opened from, whoever joins shows up in an open encounter, attacks are rolled in the encounter and use up ammo
    * 8.0.2 - updates: the app says when there's a newer version, joining and hosting say which version each side has and who has to update, and releases have a second zip without the database
    * 8.0.3 - new versions: a finished character can go back through creation as a second one (another origin, say); characters show their origin where you pick one for a game; a warning about sourcebooks the party doesn't use; sheets go back to manage characters
    * 8.0.4 - one-click upgrade: on Windows the app gets a newer version, puts it in its own place and restarts; the join page does that with the host's version, also when there's a newer one. On a phone it downloads the right file
    * later: "upgrade to this version" when a host has a newer one, which gets that version and not the newest
    * 8.1.0 - the sheet for play as a page of its own (svelte): hp, luck, rads, ammo, caps, equipping, notes
    * 8.2.0 - inventory and mods on that page: adding and removing things, weapon and apparel mods, legendary effects, power armor pieces, specific junk
    * 8.3.0 - level up on that page, and de-level; flags on perks are kept through a level
    * 8.4.0 - publications: using a rare book or a magazine remembers that it was read, and its perk can be taken at a level up (a magazine's at the next one, or it's forgotten); a perk for each of the core rulebook's 95 issues; the list of what's been read on the desktop, terminal, phone and web
    * 8.4.1 - an "only publications" filter in the perk lists, while there's a perk they can take from something they read
    * 8.5.0 - character creation on the web, a step at a time, saved on the way: one begun there can be finished in the app, and the other way round
    * 8.5.1 - the pages' theme, on the account page: the five the app has, kept with the account
    * 8.6.0 - "new version" of a finished character on the web, and a gm chooses the player: for a character they make, and later for any (with its party). The desktop app takes that over instead of undoing it
    * 8.7.0 - stores on the web: players visit the ones open to their party, buy and sell, and the gm answers on the web or in the desktop app (without the lan). What's traded there comes back to the gm's stores
    * 8.8.0 - companions and vehicles on the web: "party" on the sheet. players keep their companion's and allies' hp, luck and injuries there, and level a companion up; what they did comes back to the gm's party. the party's vehicles are there to look at
    * 8.8.1 - hit locations by kind of body: companions and allies, the web, the lan and fights use the same tables, and the ones the books don't have (radscorpions, mirelurks, ants, sentry bots, ...). An npc of your own can be given one in the builder
    * 8.9.0 - settlements and factions on the web: how the party's settlements do and what they could do there, and where they stand with whom, on the sheet's "party". To look at, as on the lan: the gm runs them
    * 8.10.0 - the gm's tools on the web, first: the party at the table. every character with hp, luck, rads, injuries and companions, action points, and xp, caps and things to hand out to one or more. made for a phone or tablet; it works while the desktop app is closed, and comes back to it. players see the party's action points on their sheet
    * 8.11.0 - fights on the web, for the gm: plan one, add the party and npcs from the codex, turn order, groups, zones or range by pairs, rolls to hit and for damage, hit locations, resistance, injuries and dying. the same fight as in the desktop app, from either side. driving and hitting vehicles, and xp and loot afterwards, stay in the desktop app
    * 8.12.0 - running settlements and factions on the web, for the gm: who does what, the end of the day, building, trade, the stockpile, reputation and caps; and where the party stands with whom, what they did, reputation tests, asking for help. the same ones as in the desktop app, from either side. opening a store of theirs as a storefront stays in the desktop app
    * 8.13.0 - loot, encounter and scavenging rolls on the web, for the gm: every table, luck points, handing out what's found, the encounter deck, setting up the fight; and places to scavenge with what's in the way, the search and the finds, the same ones as in the desktop app. editing tables, and xp and loot after a fight, stay in the desktop app
    * 8.14.0 - "manage campaign" in the browser, for the gm: the desktop app's own page, on what the server has. the party, awards, fights with xp and loot afterwards, encounter tables, scavenging, gambling, settlements and factions, kept the same as the desktop app and the web's pages
    * 8.15.0 - party npcs and storefronts in the browser, for the gm: companions, allies and recurring npcs with their reputations and notes, and every store, open or closed. made, changed and deleted from either side
    * 8.16.0 - custom items under gm tools: weapons, apparel, consumables, ammunition, gear, robot modules and mods of the gm's own, from scratch or from any other item, with their mod slots and the mods that fit
    * 8.17.0 - players make their own items, in a joined game or in the browser, and send them to the gm, who approves, changes or declines each one for that campaign. an item can be in one campaign only, and a host sends its custom items to the players' apps
    * 8.18.0 - travel, extended tests and the party's vehicles in the browser, the same on both sides; what players see of a vehicle stays up to date while the desktop app is off
    * 8.19.0 - custom items in the gm's browser: make, change and delete them, and approve or decline what players ask for, also while the desktop app is off
    * 8.20.0 - the npc codex in the gm's browser: look through it, make, copy, change, delete, import and export npcs, and make a character from one, also while the desktop app is off
    * 8.21.0 - loot and encounter tables of the gm's own in the browser: make, copy, change and delete them, also while the desktop app is off; the loot tables page is in the browser app too, to roll on and to give what's found to characters
    * 8.22.0 - vehicle models and mods of the gm's own in the browser, and which thirst and junk rules a party plays with, also while the desktop app is off
    * 8.23.0 - the campaign builder in the gm's browser: campaigns that are for a party that's online are the same in the builder and on the web, and can be written in both
    * 8.24.0 - players and parties on the web, for the gm: add, rename and delete them, choose a party's sourcebooks and whose each character is, also while the desktop app is off. a party made there is online in the desktop app
    * 8.25.0 - the gm's sourcebook pdfs on the web: page references open them at the page, in a new tab or beside the app. they're in a folder on the server, for gms and the accounts a gm ticks
    * 8.25.1 - page references on the phone pages (quick sheet, new character, level up); on a phone books always open in a new tab
    * 8.25.2 - your own colors on the web pages, and the app in the browser has the account's theme; fights know where a creature's armor is weaker (a mirelurk's face)
    * 8.25.3 - the GM can read what a player changed offline, item by item, before accepting or rejecting it
    * 8.26.0 - feedback from the table:
        * weapons say where every changed number comes from (mods, perks, ammo, legendary effects), on the sheet and in fights
        * perks checked against the books: Gladiator, Radicool, Overly Generous, Stabilized, Sturdy Frame, What Rads? and Rejuvenated count, and so do Adamantium Skeleton in fights, Beware the Man Handler, and the ones about food, drink and RadAway
        * corrected: Ironclad works with any armor, Funky Duds needs a set of one type, Rifleman leaves out big guns, and Barbarian, Evasive, Junk Shield and Ninja stop in power armor (Evasive also while encumbered)
        * "perks that count sometimes" on the sheet lists bonuses against some enemies or at some moments
        * caps have -/+, and sit over the apparel in two columns, beside the junk; "add / remove items" can go on top; the sheet has an end
        * weapons and apparel can be duplicated, mods and all
        * NPCs can be renamed in a party ("Mario Luigi (Doctor)") and in an encounter
        * after a fight a body can be searched again, or its finds put back on the list
        * dropdowns show 8 choices and a half; bolder tabs in manage campaign; a wider about window, a taller settings window and sliders with a line; the reputation list no longer flickers
    * 8.27.0 - the mods window shows an item as a line drawing (SVG, in the theme's colors), with a dropdown for each slot and a line to its part; 10mm Pistol, Hunting Rifle and Laser Gun to start with, and the list for items without a drawing
    * later: the rest of the desktop app's gm pages in the browser, then the desktop app's own pages in the browser for the rest

## app flow

### resolution

the application should be designed to run on desktop in a 4:3 aspect ratio, with a minimum recommended resolution of 800x600, an ideal resolution of 1366x1024, and a max recommended resolution of 2732×2048. future iterations should support other aspect ratios and resolutions, so we'll want to maintain some degree of flexibility.

### overall

at all times, the user should see a bar across the top. this bar should contain options for changing the color theme, enabling/disabling a crt effect, a settings button, and an about button.

#### themes

there should be six themes available, which should also persist between runs of the application. those themes are:

* capital - a green terminal appearance
* mojave - an amber terminal appearance
* commonwealth - a classic fallout blue/yellow theme
* nuclear winter - a basic light theme
* nuclear shadow - a basic dark theme
* custom - self explanitory

selecting between these themes should be either a radio button or a dropdown, depending on available width. if radio buttons, then the label for `custom` should be a button that, when clicked, brings up a menu for selecting custom colors. default values when custom is selected is whatever theme was last active unless a custom palette has already been defined. the user should be able to save/load custom palettes.

#### crt

this should be a shader that applies a crt effect. the effect has to be drawn in a way that the cursor is also affected by the effect, since the curvature of the screen would create a misalignment between where the ui elements appear and where they actually are. every element of the shader should be modifiable via the settings menu

#### settings

this should control all the paths, font options, and crt shader elements. paths include db location and font location. font options include font and size. crt shader elements include screen distortion, scanline strength, vignette size, vignette strength, roll speed, tint strength, and chromatic abberation strength.

#### about

i can fill out the content, just needs to be a little popup box.

### main menu

the user should see a menu on start. the menu should have `new character`, `manage characters`, `manage parties`, `manage players`, and `exit`. once we add gm functionality, it should also have `manage campaign`. might include an option to load the most recent character.

### manage parties

this option shows the user the list of all the parties that are currently in the db, show which characters are associated with the party, and allow the creation and deletion of parties. deleting a party associates the characters currently associated with that party to a default "no party" party. the user should also be able to add/remove what sourcebooks are available to a party.

parties schema:
```sql
CREATE TABLE IF NOT EXISTS parties (
  "id" TEXT PRIMARY KEY, -- uuid
  "name" TEXT,
  "ap_players" INTEGER, -- smallint
  "ap_gm" INTEGER -- smallint
);
```

note that we'll need to adjust the schema to add allowed sourcebooks

### manage players

this option shows the user all players that are currently in the db, show which characters are associated with the player, and allow the creation and deletion of players. deleting a player associates the characters currently associated with that player to a default "no player" player.

players schema:
```sql
CREATE TABLE IF NOT EXISTS players (
  "id" TEXT PRIMARY KEY, -- uuid
  "username" TEXT,
  "auth" TEXT
);
```

note that auth is currently unused, and is a leftover from the initial iteration of this application (a webapp)

### manage characters

this option shows the user the list of all the characters that are currently in the db. selecting a character should prompt the user to load that character, which takes them to either the character sheet (if the character creation is completed) or to the first incomplete page in the character creation process. there should also be an import button for importing a character from a file. users should also be allowed to duplicate a character.

character schema:
```sql
CREATE TABLE IF NOT EXISTS characters (
  "id" TEXT PRIMARY KEY, --uuid
  "player_id" TEXT, -- uuid
  "character_name" TEXT,
  "xp" INTEGER,
  "origin" INTEGER, -- smallint
  "background" INTEGER, -- smallint
  "luck_points" INTEGER, -- smallint
  "current_health" INTEGER, -- smallint
  "rad_points" INTEGER, -- smallint
  "head_inj" INTEGER, -- smallint
  "la_inj" INTEGER, -- smallint
  "ra_inj" INTEGER, -- smallint
  "torso_inj" INTEGER, -- smallint
  "ll_inj" INTEGER, -- smallint
  "rl_inj" INTEGER, -- smallint
  "optic_inj" INTEGER, -- smallint
  "body_inj" INTEGER, -- smallint
  "a1_inj" INTEGER, -- smallint
  "a2_inj" INTEGER, -- smallint
  "a3_inj" INTEGER, -- smallint
  "thrust_inj" INTEGER, -- smallint
  "lt_inj" INTEGER, -- smallint
  "rt_inj" INTEGER, -- smallint
  "wheel_inj" INTEGER, -- smallint
  "caps" INTEGER, -- smallint
  "hunger" INTEGER, -- smallint
  "thirst" INTEGER, -- smallint
  "sleep" INTEGER, -- smallint
  "exposure" INTEGER, -- smallint
  "party_id" TEXT, -- uuid
  "misc" TEXT, -- json
  "junk_c" INTEGER,
  "junk_u" INTEGER,
  "junk_r" INTEGER,
  "notes" TEXT,
  "version_maj" INTEGER,
  "version_min" INTEGER,
  "version_pat" INTEGER,
  "prerelease" TEXT,
  "prerelease_ver" INTEGER
FOREIGN KEY (player_id) REFERENCES players (id),
FOREIGN KEY (origin) REFERENCES origins (id),
FOREIGN KEY (party_id) REFERENCES parties (id),
FOREIGN KEY (background) REFERENCES backgrounds (id)
);
```

### exit

self explanatory. exits the application gracefully

### create character

this option prompts the user to select a player for the character. they can select the default "no player" option, any created players, or create a new player. it then prompts the user to select a party for the new character. they can select the default "no party" option, any created parties, or create a new party. the user should also be able to set which sourcebooks are available to the party upon creation. completing this step takes the user to origin select.

overall design of the character creation process should have tabs at the top of the screen for each page of creation. these tabs should be disabled if the prior pages are not complete. the pages in character creation are:

* origin select
* special assignment
* skill assignment
* perk select
* stat calculation
* background select
* character review

character review should launch into the character sheet upon completion. the bottom of each page should have a back and next button that indicates which page it will traverse to, which only enables when that page is able to be navigated to.

the tabs at the top and the back/next buttons at the bottom should always be visible.

#### origin select

after the party selection, the user must select their origin. the origin select screen contains a text field for inputing a character name, allows the user to set the character's starting level (minimum of 1), and has a dropdown containing all the available origins. origins in the dropdown should be organized by rulebook, and all origins should be shown, though any that are disabled due to the rulebook being disabled for the party are not selectable and indicate that they are disabled. this shows the user why they can't use a specific option.

origin and sourcebook schema:
```sql
CREATE TABLE IF NOT EXISTS sourcebooks (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT
);
CREATE TABLE IF NOT EXISTS origins (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "description" TEXT,
  "can_ghoul" INTEGER, -- bool
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
```

once an origin has been selected, the user is shown the description of that origin and the trait associated with that origin. some origins are eligible to be a ghoul; they will have a checkbox asking if the user would like the character to be a ghoul, and if selected, will override the trait with the ghoul trait, and show the ghoul trait instead of the trait for that origin. some origins have multiple trait options; the player must select two of the options before they can continue.

traits and connector schema:
```sql
CREATE TABLE IF NOT EXISTS traits (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "description" TEXT
);
CREATE TABLE IF NOT EXISTS origin_traits (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "origin_id" INTEGER, -- smallint
  "trait_id" INTEGER, -- smallint
  "is_ghoul_trait" INTEGER, -- bool
FOREIGN KEY (origin_id) REFERENCES origins (id),
FOREIGN KEY (trait_id) REFERENCES traits (id)
);
CREATE TABLE IF NOT EXISTS character_traits (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "trait_id" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;,
FOREIGN KEY (trait_id) REFERENCES traits (id)
);
```

***conditions for moving forward***: an origin selected, and if the origin requires selecting two traits, two and only two traits are selected.

#### special assignment

the user must select which array of values they want to assign:

* Balanced (6,6,6,6,6,5,5)
* Focused (8,7,6,6,5,4,4)
* Specialized (9,8,5,5,5,4,4)
* Custom

it would be nice if mousing over the attribute showed the description of the attribute

special and connector schema:
```sql
CREATE TABLE IF NOT EXISTS special (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "description" TEXT
);
CREATE TABLE IF NOT EXISTS character_special (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "strength" INTEGER, -- smallint
  "perception" INTEGER, -- smallint
  "endurance" INTEGER, -- smallint
  "charisma" INTEGER, -- smallint
  "intelligence" INTEGER, -- smallint
  "agility" INTEGER, -- smallint
  "luck" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;
);
```

***conditions for moving forward***: all pre-defined values or custom points are assigned

##### pre-defined arrays

if one of the three pre-defined arrays are selected, the unassigned values are shown like so:

`Available: [6] [6] [6] [6] [6] [5] [5]`

the user must assign one of the unassigned values to each of `Strength`, `Perception`, `Endurance`, `Charisma`, `Intelligence`, `Agility`, `Luck`. The dropdown should show each unique value remaining. for example, if 4 6s and 2 5s are remaining, the player should only see a 6 and a 5 as options. when an option is selected, the resulting value should be shown like so:

`Strength [6 ⬇️] -> 6 (+0)`

the value next to the dropdown box is the resulting value, and the last value is how much it's modified by. things that modify the value will be discussed later.

##### custom values

if the user selects custom, they manually assign points to each score. a total of 40 must be assigned. the remaining points should be displayed. every value starts at 5, and has a minimum of 4 and maximum of 10. certain traits lower and raise maximums and will be discussed later. each line should look like so:

`Strength [-] 5 [+] -> 5 (+0)`

##### special modifications

* gifted: this is a trait (id 7) that allows the user to select two attributes and add 1 to the attribute. the attribute can still not exceed the attribute's maximum.
* super mutant: two origins are super mutants (id 3 is a base supermutant, id 16 is a nightkin). their base and maximum strength and endurance are increased by 2. base super mutant maximum intelligence and charisma are 6. nightkin maximum intelligence and charisma are 8.
* intense training: this is a perk (id 45) that allows the user to select an attribute and increase it by one

#### skill assignment

the user must select tag skills and assign skill points. if the character's trait adds additional tag skills, they must select them first. a skill can only be selected as a tag skill once. characters get three tag skills in addition to any from their trait. tagged skills get a +2 modifier to their final value. users must also assign points to skills. skills can have a maximum equal to the character's level, clamped between 3 and 6. this maximum is applied after tag bonuses are applied. characters get 9 plus their intelligence score points to assign to skills. if a skill is tagged and applying the bonus would make the skill exceed its maximum, the assigned points to that skill should be decremented by 2 to accomodate it.

the skills are `athletics`, `barter`, `big guns`, `energy weapons`, `explosives`, `lockpick`, `medicine`, `melee weapons`, `pilot`, `repair`, `science`, `small guns`, `sneak`, `speech`, `survival`, `throwing`, `unarmed`

it would be nice if mousing over the skill showed the associated special, examples, and description

skill-related schema:
```sql
CREATE TABLE IF NOT EXISTS skills (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "special" INTEGER, -- smallint
  "examples" TEXT,
  "description" TEXT,
FOREIGN KEY (special) REFERENCES special (id)
);
CREATE TABLE IF NOT EXISTS character_skills (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "athletics" INTEGER, -- smallint
  "barter" INTEGER, -- smallint
  "bigGuns" INTEGER, -- smallint
  "energyWeapons" INTEGER, -- smallint
  "explosives" INTEGER, -- smallint
  "lockpick" INTEGER, -- smallint
  "medicine" INTEGER, -- smallint
  "meleeWeapons" INTEGER, -- smallint
  "pilot" INTEGER, -- smallint
  "repair" INTEGER, -- smallint
  "science" INTEGER, -- smallint
  "smallGuns" INTEGER, -- smallint
  "sneak" INTEGER, -- smallint
  "speech" INTEGER, -- smallint
  "survival" INTEGER, -- smallint
  "throwing" INTEGER, -- smallint
  "unarmed" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;
);
CREATE TABLE IF NOT EXISTS character_skills_skilled (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "athletics" TEXT, -- json
  "barter" TEXT, -- json
  "bigGuns" TEXT, -- json
  "energyWeapons" TEXT, -- json
  "explosives" TEXT, -- json
  "lockpick" TEXT, -- json
  "medicine" TEXT, -- json
  "meleeWeapons" TEXT, -- json
  "pilot" TEXT, -- json
  "repair" TEXT, -- json
  "science" TEXT, -- json
  "smallGuns" TEXT, -- json
  "sneak" TEXT, -- json
  "speech" TEXT, -- json
  "survival" TEXT, -- json
  "throwing" TEXT, -- json
  "unarmed" TEXT, -- json
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;
);
CREATE TABLE IF NOT EXISTS character_tags (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "athletics" INTEGER, -- bool
  "barter" INTEGER, -- bool
  "bigGuns" INTEGER, -- bool
  "energyWeapons" INTEGER, -- bool
  "explosives" INTEGER, -- bool
  "lockpick" INTEGER, -- bool
  "medicine" INTEGER, -- bool
  "meleeWeapons" INTEGER, -- bool
  "pilot" INTEGER, -- bool
  "repair" INTEGER, -- bool
  "science" INTEGER, -- bool
  "smallGuns" INTEGER, -- bool
  "sneak" INTEGER, -- bool
  "speech" INTEGER, -- bool
  "survival" INTEGER, -- bool
  "throwing" INTEGER, -- bool
  "unarmed" INTEGER, -- bool
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;
);
CREATE TABLE IF NOT EXISTS character_tags_trait (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "athletics" INTEGER, -- bool
  "barter" INTEGER, -- bool
  "bigGuns" INTEGER, -- bool
  "energyWeapons" INTEGER, -- bool
  "explosives" INTEGER, -- bool
  "lockpick" INTEGER, -- bool
  "medicine" INTEGER, -- bool
  "meleeWeapons" INTEGER, -- bool
  "pilot" INTEGER, -- bool
  "repair" INTEGER, -- bool
  "science" INTEGER, -- bool
  "smallGuns" INTEGER, -- bool
  "sneak" INTEGER, -- bool
  "speech" INTEGER, -- bool
  "survival" INTEGER, -- bool
  "throwing" INTEGER, -- bool
  "unarmed" INTEGER, -- bool
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;
);
CREATE TABLE IF NOT EXISTS character_tags_perk (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "athletics" INTEGER, -- bool
  "barter" INTEGER, -- bool
  "bigGuns" INTEGER, -- bool
  "energyWeapons" INTEGER, -- bool
  "explosives" INTEGER, -- bool
  "lockpick" INTEGER, -- bool
  "medicine" INTEGER, -- bool
  "meleeWeapons" INTEGER, -- bool
  "pilot" INTEGER, -- bool
  "repair" INTEGER, -- bool
  "science" INTEGER, -- bool
  "smallGuns" INTEGER, -- bool
  "sneak" INTEGER, -- bool
  "speech" INTEGER, -- bool
  "survival" INTEGER, -- bool
  "throwing" INTEGER, -- bool
  "unarmed" INTEGER, -- bool
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;
);
```

***conditions for moving forward***: all trait tag skills assigned, all tag skills assigned, and all sklil points assigned.

##### skill modifications

* educated: this is a trait (id 5) that gives the character an additional tag skill
* good natured: this is a trait (id 13) that grants two tag skills in speech, medicine, repair, science, or barter but limits the maximum of every other skill to 4
* chain that binds: this is a trait (id 1) that gives the character an additional tag skill in energy weapons, science, or repair
* post-necrotic human: this is the ghoul trait (id 2), which gives the character an additional tag skill in survival
* forced evolution: this is a trait (id 3) that limits the maximum of every skill to 4
* vault kid: this is a trait (id 11) that grants an additional tag skill
* united we stand: this is a trait (id 12) that grants an additional tag skill in energy weapons or small guns
* more than human: this is a trait (id 21) that grants an additional tag skill
* the chain that breaks: this is a trait (id 24) that grants an additional tag skill in energy weapons, science, or repair
* stealth boy addict: this is a trait (id 25) that limits the maximum of every skill to 4
* nomad: this is a trait (id 27) that forbids tagging science
* tag: this is a perk (id 92) that allows the user to select an additional tag skill
* skilled: this is a perk (id 83) that allows the user to select one skill to add 2 ranks to or two skills to add 1 rank to

#### perk select

the user must select a perk for every every level, plus any additional granted by a trait.

this window should show the number of perks taken and how many are remaining. there should also be boxes for filtering perks. by default, a box is enabled for showing traits that have been already taken. additionally, another box should exist to only show the perks that have been taken. checking this box automatically checks the first one. another filter box should only show perks that the character is eligible to take. the final filter box should show all perks that the user has flagged for this character.

there should also be a filter for every special attribute, all true by default. when turned off, any perks that have a requirement in that attribute are filtered out. there should also be one labeled `X` for perks that do not have any special attribute requirement.

some perks have multiple ranks. perks with multiple ranks will have an initial level requirement, as well as a value that the next rank's level requirement increments by.

perks should be organized by rulebook. like before, perks that are disabled because the rulebook is disabled should indicate as such. perks should show the title of the perk, the level requirements for each rank, the number of ranks the character has taken, a description of the perk, and any additional requirements or limits. each perk should have a button for taking the perk. when 0 ranks have been taken, it should read `take`, and when a rank has been taken, it should read `rank+`. each perk should also have a button for dropping the perk. if only one rank is taken in the perk, it should read `drop`, if more than one rank is taken, it should say `rank-`. there should also be a button for flagging the perk. if it hasn't been flagged yet, it should read `flag`, and `unflag` if it has.

certain perks require a selection. a window should pop up when the trait is taken prompting to make a decision. if that perk is dropped, then a window should pop up showing the change. details will be discussed later.

perk-related schema:
```sql

CREATE TABLE IF NOT EXISTS perks (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "description" TEXT,
  "ranks" INTEGER, -- smallint
  "rank_range" INTEGER, -- smallint
  "level_req" INTEGER, -- smallint
  "reqs" TEXT, -- json array of strings
  "limits" TEXT, -- json array of strings
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
CREATE TABLE IF NOT EXISTS flagged_perks (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, --uuid
  "perk_id" INTEGER,
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;,
FOREIGN KEY (perk_id) REFERENCES perks (id)
);
CREATE TABLE IF NOT EXISTS character_perks (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "perk_id" INTEGER, -- smallint
  "rank" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;,
FOREIGN KEY (perk_id) REFERENCES perks (id)
);
CREATE TABLE IF NOT EXISTS perk_options (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, --uuid
  "bwlk_selection" TEXT,
  "mmcf_selection" TEXT,
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;,
);
```

***conditions for moving forward***: the number of selected perks match the character's level plus any extra granted by traits.

##### perk modifications

* additional perk
    * trait id 10 allows the user to select an additional perk
* perks requiring additional resolution
    * intense training: id 45, upon adding a rank, select an attribute not at its maximum to increase by one. if that attribute is intelligence, the user will have to allocate new skill ranks. upon removing a rank, select an attribute that has been increased by this perk to reduce by one. if that attribute is intelligence, the user will have to adjust their skill ranks accordingly.
    * skilled: id 83, upon adding a rank, select whether to add two to one skill or one to two skills. then, select skills in such a way that the result would not put a skill above its maximum. upon dropping a rank, select one of the previous selections to undo
    * tag: id 92, upon adding a rank, select an untagged skill that isn't forbidden to tag. if tagging the skill puts the skill over its maximum, adjust the base ranks accordingly, and prompt the user to allocated the leftover ranks. upon dropping the perk, remove the tag.
    * black widow/lady killer: id 12, the user must choose between black widow (masculine targets) or lady killer (feminine targets).
    * mechanical menace/class freak: id 110, the user must choose between mechanical menace (robots) or class freak (mutated humans)
* perk limits
    * cautious nature and daring nature: these perks (id 18 and 25) are mutually exclusive
    * robots: many perks are not available to robots; the limits field will contain "robot"
    * ghoul: many perks are not available to ghouls; the limits field will contain "ghoul"
    * many perks are not available to characters immune to rads (robots, ghouls, and super mutants); the limits field will contain "rads"
    * many perks are not available to characters with a companion; the limits fields will contain "companion"
* perk requirements
    * special: many perks require one ore more minimum special attributes; the reqs field will contain the attribute and the minimum value
    * books: some perks are only available if the corresponding book has been read; the reqs field will contain "book"
* level requirements
    * the level_req field is the level required for the first rank of the perk
    * if the perk has more than one level, the rank_range field describes how many more levels are required for each subsequent rank. for example, if there are three ranks, a level_req of 1, and a rank_range of 3, then the first rank is available at level 1, the second rank is available at level 4, and the third rank is available at level 7
* rendering
    * some perks have different benefits for each rank; the description for these perks are written in the format `<rank>: <description>`. whenever a perk description is rendered on subsequent pages, only the unlocked descriptions should be rendered
    * some perks have benefits that scale with each rank; the description for these perks will contain `(Rank)`. whenver a perk description is rendered, on subsequent pages, replace `(Rank)` with the number of ranks taken
* other
    * perk id 3 is useless for characters with 10 or more strength, so we should just disable it for the character; mousing over the take button should explain why

#### stat calculation

calculated stats just shows the user the character's stats as they stand wiht the current selections. it's broken into multiple sections

***conditions for moving forward***: none

##### derived stats

there is a recurring staggered bonus logic that works as follows:
* base < 7: 0
* base 7-8: 1
* base 9-10: 2
* base > 10: 3
when this is used, it'll be referred to as `staggered bonus for <base>`

* max carry weight
    * traits 4, 19, 20, or 23 - `150`
    * trait 18 - `225`
    * trait 9 - `150+(5*strength)+(25*<number of ranks in perk id 91>)`
    * anything else - `150+(10*strength)+(25*<number of ranks in perk id 91>)`
* base damage resistance
    * baseline - phys: 0, enrg: 0, rads: 0, poison: 0
    * robots or mutants - rads: 99, poison: 99 (which translates to immune)
    * perk 87 - poison: 2
    * trait 13 - rads: +1
    * perk 73 - rads: +<ranks in perk>
    * perk 8 - phys: +(staggered bonus for strength)
    * perk 94 - phys: +<ranks in perk>
    * perk 167 - phys: +(staggered bonus for agility), enrg: +(staggered bonus for agility)
    * perk 74 - enrg: +<ranks in perk>
* max luck points
    * trait 7 - luck - 1
    * otherwise this is equal to luck attribute
* defense: 2 if agility is greater than or equal to 9, otherwise 1
* initiative: perception + agility
* max health
    * base - endurance + luck
    * perk 51 - +<ranks in perk>*endurance
* melee damage
    * base - staggered bonus for strength
    * trait 8 or 23 - +1
    * perk 46 - +1 for unarmed only
    * perk 61 - +2 for sneak attacks only

##### special

show the values for each attribute

##### skills

show the values for each skill that has points. also indicate if a skill is tagged

##### perks

show the names and descriptions of each perk taken

#### background select

the user must select a background for their character. these backgrounds are tied to the origin of the character. once selected, all the items given to the character should be listed. the user will also likely have to choose between options based on logic from data in the db. details of this logic will be described later.

there should be a section for each of the following that have an item:

* weapons
* apparel
* consumables
* robot modules
* gear
* misc
    * caps
    * table rolls

background-related schema:
```sql
CREATE TABLE IF NOT EXISTS backgrounds (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "description" TEXT,
  "origin_id" INTEGER, -- smallint
  "caps" INTEGER, -- smallint
  "misc" TEXT, -- json array of strings
  "trinket" INTEGER, -- smallint
  "food" INTEGER, -- smallint
  "forage" INTEGER, -- smallint
  "bev" INTEGER, -- smallint
  "chem" INTEGER, -- smallint
  "ammo" INTEGER, -- smallint
  "aid" INTEGER, -- smallint
  "odd" INTEGER, -- smallint
  "outcast" INTEGER, -- smallint
  "junk" INTEGER, -- smallint
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (origin_id) REFERENCES origins (id),
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
CREATE TABLE IF NOT EXISTS background_apparel (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "background_id" INTEGER, -- smallint
  "apparel_id" INTEGER, -- smallint
  "alt_id" INTEGER, -- smallint
FOREIGN KEY (background_id) REFERENCES backgrounds (id),
FOREIGN KEY (apparel_id) REFERENCES apparel (id),
FOREIGN KEY (alt_id) REFERENCES background_apparel (id)
);
CREATE TABLE IF NOT EXISTS background_consumables (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "background_id" INTEGER, -- smallint
  "consumable_id" INTEGER, -- smallint
  "alt_id" INTEGER, -- smallint
FOREIGN KEY (background_id) REFERENCES backgrounds (id),
FOREIGN KEY (consumable_id) REFERENCES consumables (id),
FOREIGN KEY (alt_id) REFERENCES background_consumables (id)
);
CREATE TABLE IF NOT EXISTS background_robot_modules (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "background_id" INTEGER, -- smallint
  "robot_module_id" INTEGER, -- smallint
  "alt_id" INTEGER, -- smallint
FOREIGN KEY (background_id) REFERENCES backgrounds (id),
FOREIGN KEY (robot_module_id) REFERENCES robot_modules (id),
FOREIGN KEY (alt_id) REFERENCES background_robot_modules (id)
);
CREATE TABLE IF NOT EXISTS background_ammo (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "ammo_id" INTEGER, -- smallint
  "quantity" TEXT,
  "bg_weapon_id" INTEGER, -- smallint
FOREIGN KEY (ammo_id) REFERENCES ammo (id),
FOREIGN KEY (bg_weapon_id) REFERENCES background_weapons (id)
);
CREATE TABLE IF NOT EXISTS background_gear (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "background_id" INTEGER, -- smallint
  "gear_id" INTEGER, -- smallint
FOREIGN KEY (background_id) REFERENCES backgrounds (id),
FOREIGN KEY (gear_id) REFERENCES gear (id)
);
CREATE TABLE IF NOT EXISTS background_weapons (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "background_id" INTEGER, -- smallint
  "weapon_id" INTEGER, -- smallint
  "mod_id" INTEGER, -- smallint
  "alt_id" INTEGER, -- smallint
FOREIGN KEY (background_id) REFERENCES backgrounds (id),
FOREIGN KEY (weapon_id) REFERENCES weapons (id),
FOREIGN KEY (mod_id) REFERENCES weapon_mods (id),
FOREIGN KEY (alt_id) REFERENCES background_weapons (id)
);
```

***conditions for moving forward***: a background is selected and all choices have a selection

##### background logic

the logic is a bit complex

###### easy stuff

caps, misc, and table rolls are all stored in the backgrounds table, so those are easy

next to each table roll, we should have a `roll` button that allows the user to roll on the table for each roll, and a reroll that allows them to reroll

this is trinket table:
```rs
pub fn roll_trinket() -> String {
    let roll = roll_d20(1) + 1;
    match roll {
        1 => "A gold pocket watch".to_string(),
        2 => "A garbled holodisk".to_string(),
        3 => "A brightly colored bandanna".to_string(),
        4 => "A silver locket".to_string(),
        5 => "Medal".to_string(),
        6 => "Potted plant".to_string(),
        7 => "Tickets to a pre-war event".to_string(),
        8 => "Wedding ring".to_string(),
        9 => "Pre-war party invitation".to_string(),
        10 => "An engraved flip lighter".to_string(),
        11 => "Loaded casino dice".to_string(),
        12 => "Id card".to_string(),
        13 => "Cosmetics case".to_string(),
        14 => "Musical Instrument".to_string(),
        15 => "Broken eyeglasses".to_string(),
        16 => "Necklace made of junk".to_string(),
        17 => "Pages of an unfinished story".to_string(),
        18 => "Overdue library book".to_string(),
        19 => "A postcard with an address".to_string(),
        20 => "A pre-war neck-tie".to_string(),
        _ => "".to_string(),
    }
}
```

other roll table schema:
```sql
CREATE TABLE IF NOT EXISTS core_food_loot (
  "roll_value" INTEGER PRIMARY KEY, -- smallint
  "consumable_id" INTEGER, -- smallint
FOREIGN KEY (consumable_id) REFERENCES consumables (id)
);
CREATE TABLE IF NOT EXISTS core_foraging_loot (
  "roll_value" INTEGER PRIMARY KEY, -- smallint
  "consumable_id" INTEGER, -- smallint
FOREIGN KEY (consumable_id) REFERENCES consumables (id)
);
CREATE TABLE IF NOT EXISTS core_beverage_loot (
  "roll_value" INTEGER PRIMARY KEY, -- smallint
  "consumable_id" INTEGER, -- smallint
FOREIGN KEY (consumable_id) REFERENCES consumables (id)
);
CREATE TABLE IF NOT EXISTS core_chem_loot ( --also does aid rolls
  "roll_value" INTEGER PRIMARY KEY, -- smallint
  "consumable_id" INTEGER, -- smallint
FOREIGN KEY (consumable_id) REFERENCES consumables (id)
);
CREATE TABLE IF NOT EXISTS core_ammo_loot (
  "roll_value" INTEGER PRIMARY KEY, -- smallint
  "ammo_id" INTEGER, -- smallint
  "other" TEXT,
FOREIGN KEY (ammo_id) REFERENCES ammo (id)
);
```

these are the functions that currently exist for the oddities and outcast roll tables:
```rs
    pub async fn roll_random_core(&self) -> (Vec<Consumable>,Vec<Gear>,Vec<String>,Vec<(bool,i32)>,Vec<RobotModule>) {
        let roll_value = roll_d20(3) + 3;
        let mut result = (vec![],vec![],vec![],vec![],vec![]);
        match roll_value {
            38 | 46 | 58 | 59 => {
                let rows = sqlx::query!(
                    "SELECT c.id, c.name, c.heals, c.eff, c.rads, c.wgt, c.duration, c.addiction
                    FROM core_random_loot_consumables crlc
                    JOIN consumables c ON crlc.consumable_id = c.id
                    WHERE crlc.roll_value = ?
                    ", roll_value
                ).fetch_all(&self.pool).await;
                match rows {
                    Ok(row) => result.0 = row.iter().map(|r| {
                        Consumable {
                            id: r.id as i32,
                            name: r.name.clone().unwrap_or_default(),
                            consumable_type: ConsumableType::Other,
                            health: r.heals.unwrap_or(0) as i32,
                            effects: serde_json::from_str(&r.eff.clone().unwrap_or_default()).ok().unwrap(),
                            rads: r.rads.unwrap_or(0) as i32,
                            wgt: r.wgt.unwrap_or(0) as i32,
                            duration: r.duration.clone().unwrap_or("0".to_string()),
                            addiction: r.addiction.unwrap_or(0) as i32,
                            quantity: 1,
                        }
                    }).collect(),
                    Err(e) => eprintln!("error retrieving random consumable loot roll: {e}"),
                }
            },
            13..=14 | 20..=23 | 27 | 30 | 33..=35 | 37 | 39..=41 | 45 | 47..=48 | 55..=57 => {
                let rows = sqlx::query!(
                    "SELECT g.id, g.name, g.eff, g.wgt, crlg.quantity
                    FROM core_random_loot_gear crlg
                    JOIN gear g ON crlg.gear_id = g.id
                    WHERE crlg.roll_value = ?
                    ", roll_value
                ).fetch_all(&self.pool).await;
                match rows {
                    Ok(row) => result.1 = row.iter().map(|r| {
                        Gear {
                            id: r.id as i32,
                            name: r.name.clone().unwrap_or_default(),
                            effect: serde_json::from_str(&r.eff.clone().unwrap_or_default()).ok().unwrap(),
                            wgt: r.wgt.unwrap_or(0) as i32,
                            quantity: if r.quantity.is_some() { roll_cd(&r.quantity.clone().unwrap()) } else { 1 },
                        }
                    }).collect(),
                    Err(e) => eprintln!("error retrieving random gear loot roll: {e}"),
                }
            },
            15 | 18 | 36 | 44 | 52..=54 => {
                let rows = sqlx::query!(
                    "SELECT item
                    FROM core_random_loot_misc crlm
                    WHERE crlm.roll_value = ?
                    ", roll_value
                ).fetch_all(&self.pool).await;
                match rows {
                    Ok(row) => result.2 = row.iter().map(|r| r.item.clone().unwrap_or("".to_string())).collect(),
                    Err(e) => eprintln!("error retrieving random misc loot roll: {e}"),
                }
            },
            5..=9 | 16..=17 | 24..=25 | 28..=29 | 31..=32 => {
                let rows = sqlx::query!(
                    "SELECT prewar, d20s
                    FROM core_random_loot_money crlm
                    WHERE crlm.roll_value = ?
                    ", roll_value
                ).fetch_all(&self.pool).await;
                match rows {
                    Ok(row) => result.3 = row.iter().map(|r| {
                        (r.prewar.unwrap_or(0) != 0, roll_d20(r.d20s.unwrap_or(0) as u32))
                    }).collect(),
                    Err(e) => eprintln!("error retrieving random misc money roll: {e}"),
                }

            },
            3..=4 | 10..=12 | 19 | 26 | 42..=43 | 49..=51 | 60 => {
                let rows = sqlx::query!(
                    "SELECT m.id, m.name, m.eff, m.wgt
                    FROM core_random_loot_robot_modules crlr
                    JOIN robot_modules m ON crlr.robot_module_id = m.id
                    WHERE crlr.roll_value = ?
                    ", roll_value
                ).fetch_all(&self.pool).await;
                match rows {
                    Ok(row) => result.4 = row.iter().map(|r| {
                        RobotModule {
                            id: r.id as i32,
                            name: r.name.clone().unwrap_or_default(),
                            effect: serde_json::from_str(&r.eff.clone().unwrap_or_default()).ok().unwrap(),
                            wgt: r.wgt.unwrap_or(0) as i32,
                            installed: false,
                            db_id: 0,
                        }
                    }).collect(),
                    Err(e) => eprintln!("error retrieving random robot module loot roll: {e}"),
                }
            },
            _ => {}
        }
        result
    }
    pub async fn roll_random_outcast(&self, character: &Character) -> (Vec<Gear>,Vec<Consumable>,Vec<Weapon>,Vec<Apparel>,String,Vec<RobotModule>) {
        let mut result = (vec![],vec![],vec![],vec![],"".to_string(),vec![]);
        let roll = roll_d20(1) + 1;
        match roll {
            1..=2 | 6 | 13 | 20 => {
                let gid = match roll {
                    1 => 4,
                    2 => 8,
                    6 => 17,
                    13 => 2,
                    20 => 16,
                    _ => 0,
                };
                let rows = sqlx::query!(
                    "SELECT id, name, eff, wgt
                    FROM gear g
                    WHERE g.id = ?
                    ", gid
                ).fetch_all(&self.pool).await;
                match rows {
                    Ok(row) => result.0 = row.iter().map(|r| {
                        Gear {
                            id: r.id as i32,
                            name: r.name.clone().unwrap_or_default(),
                            effect: serde_json::from_str(&r.eff.clone().unwrap_or_default()).ok().unwrap(),
                            wgt: r.wgt.unwrap_or(0) as i32,
                            quantity: 1,
                        }
                    }).collect(),
                    Err(e) => eprintln!("error retrieving outcast gear roll: {e}"),
                }
            },
            3..=4 | 9 | 16 => {
                let cid = match roll {
                    3 => 233,
                    4 => 159,
                    9 => 185,
                    16 => 182,
                    _ => 0,
                };
                let rows = sqlx::query!(
                    "SELECT id, name, heals, eff, rads, wgt, duration, addiction, type as ctype
                    FROM consumables c
                    WHERE c.id = ?
                    ", cid
                ).fetch_all(&self.pool).await;
                match rows {
                    Ok(row) => result.1 = row.iter().map(|r| {
                        Consumable {
                            id: r.id as i32,
                            name: r.name.clone().unwrap_or_default(),
                            consumable_type: resolve_consumable_type(r.ctype.unwrap_or(0)),
                            health: r.heals.unwrap_or(0) as i32,
                            effects: serde_json::from_str(&r.eff.clone().unwrap_or_default()).ok().unwrap(),
                            rads: r.rads.unwrap_or(0) as i32,
                            wgt: r.wgt.unwrap_or(0) as i32,
                            duration: r.duration.clone().unwrap_or("0".to_string()),
                            addiction: r.addiction.unwrap_or(0) as i32,
                            quantity: 1,
                        }
                    }).collect(),
                    Err(e) => eprintln!("error retrieving outcast consumable roll: {e}"),
                }
            },
            5 | 14..=15 | 17..=18 => {
                let wid = match roll {
                    5 => 66,
                    14 => 33,
                    15 => 17,
                    17 => 9,
                    18 => 56,
                    _ => 0
                };
                let weap = self.get_weapon_by_id(wid, character).await;
                match weap {
                    Ok(weapon) => result.2 = vec![weapon],
                    Err(e) => eprintln!("error retrieving outcast weapon roll: {e}"),
                }
            },
            7 | 10..=11 | 19 => {
                let aid = match roll {
                    7 => 90,
                    10 => 93,
                    11 => 91,
                    19 => 95,
                    _ => 0,
                };
                let app = self.get_apparel_by_id(aid).await;
                match app {
                    Ok(apparel) => result.3 = vec![apparel],
                    Err(e) => eprintln!("error retrieving outcast apparel roll: {e}"),
                }
            },
            8 => result.4 = "A map to an old world survivalist cache".to_string(),
            12 => {
                let rows = sqlx::query!(
                    "SELECT id, name, eff, wgt
                    FROM robot_modules m
                    WHERE m.id = 11
                    "
                ).fetch_all(&self.pool).await;
                match rows {
                    Ok(row) => result.5 = row.iter().map(|r| {
                        RobotModule {
                            id: r.id as i32,
                            name: r.name.clone().unwrap_or_default(),
                            effect: serde_json::from_str(&r.eff.clone().unwrap_or_default()).ok().unwrap(),
                            wgt: r.wgt.unwrap_or(0) as i32,
                            installed: false,
                            db_id: 0,
                        }
                    }).collect(),
                    Err(e) => eprintln!("error retrieving outcast robot module roll: {e}"),
                }
            }
            _ => {}
        }
        result
    }
```

###### weapons

weapons are either given to the character or the user must select between two or more options. the db indicates options with the alt_id field. this manifests itself in three different scenarios:

* choice between two weapons
    * the alt_id of a weapon is the id of the other choice, and vice-versa
    * eg. id 2 has an alt_id of 3, and id 3 has an alt_id of 2
* one of many weapons
    * the alt_ids form a chain/loop refering to the next id
    * eg. id 7 has an alt_id of 8, id 8 has an alt_id of 9, and id 9 has an alt_id of 7
* one of multiple options, where one option has multiple weapons
    * all weapons that form an option with multiple weapons will share an alt_id, and at least one option with a single weapon will refer to one of the weapons in the multiple weapon option
    * eg. id 160 has alt_id 162, id 161 has alt_id 162, and id 162 has alt_id 160
        * this means that the user chooses between 160 and 161, or 162
    * eg. id 163 has alt_id 164, id 164 has alt_id 165, id 165 has alt_id 163, and id 166 has alt_id 163
        * this means that the user chooses between 163, 164, or 165 and 166

additionally, some weapons come with a mod, which should be indicated. there is at least one instance of a weapon with multiple mods. in this case, it's indicated by a "duplicate" of the weapon with a different mod. the one example currently in the db is id 90 and 91, which are both weapon_id 7, and mod_ids of 1 and 52. this means that the character should have a weapon_id 7 with two mods, mod_id 1 and mod_id 52. mod attachment should be handled as part of the character review page

weapons schema:
```sql
CREATE TABLE IF NOT EXISTS weapons (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "type" INTEGER, -- smallint
  "dam" TEXT,
  "dtype" TEXT,
  "rate" INTEGER, -- smallint
  "range" TEXT, -- single char
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
  "rarity" INTEGER, -- smallint
  "ammo" INTEGER, -- smallint
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id),
FOREIGN KEY (ammo) REFERENCES ammo (id),
FOREIGN KEY (type) REFERENCES skills (id)
);
CREATE TABLE IF NOT EXISTS character_weapons (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "weapon_id" INTEGER, -- smallint
  "character_id" TEXT, -- uuid
FOREIGN KEY (weapon_id) REFERENCES weapons (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;
);
CREATE TABLE IF NOT EXISTS weapon_mods (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "prefix" TEXT,
  "effects" TEXT, -- json array of strings
  "slot" INTEGER, -- smallint
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
FOREIGN KEY (slot) REFERENCES weapon_slots (id)
);
CREATE TABLE IF NOT EXISTS character_weapon_mods (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_weapon_id" INTEGER, -- smallint
  "mod_id" INTEGER, -- smallint
FOREIGN KEY (character_weapon_id) REFERENCES character_weapons (id),
FOREIGN KEY (mod_id) REFERENCES weapon_mods (id)
);
CREATE TABLE IF NOT EXISTS weapon_quals (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "weapon_id" INTEGER, -- smallint
  "qual_id" INTEGER, -- smallint
  "qual_val" INTEGER, -- smallint
FOREIGN KEY (weapon_id) REFERENCES weapons (id),
FOREIGN KEY (qual_id) REFERENCES qualities (id)
);
CREATE TABLE IF NOT EXISTS weapon_effects (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "weapon_id" INTEGER, -- smallint
  "effect_id" INTEGER, -- smallint
  "effect_val" INTEGER, -- smallint
FOREIGN KEY (weapon_id) REFERENCES weapons (id),
FOREIGN KEY (effect_id) REFERENCES dam_effects (id)
);
CREATE TABLE IF NOT EXISTS weapon_slots (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT
);
CREATE TABLE IF NOT EXISTS weapon_slot_available (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "weapon_id" INTEGER, -- smallint
  "slot_id" INTEGER, -- smallint
FOREIGN KEY (weapon_id) REFERENCES weapons (id),
FOREIGN KEY (slot_id) REFERENCES weapon_slots (id)
);
CREATE TABLE IF NOT EXISTS weapon_mod_available (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "weapon_id" INTEGER, -- smallint
  "mod_id" INTEGER, -- smallint
FOREIGN KEY (weapon_id) REFERENCES weapons (id),
FOREIGN KEY (mod_id) REFERENCES weapon_mods (id)
);
```

###### apparel

apparel is the most complex, sharing some logic with weapons but having its own special logic

* like with weapons, there is the choice between two, where they have each other's alt_id, and a choice between more than two, where they form a loop
* there's also a choice between two items or one
    * the two items will have the first instance of the one item as its alt_id, and the one item will show up twice, one for each of the two items
    * eg. id 102 has alt_id 104, id 103 has alt_id 104, id 104 has alt_id 102, and id 105 has alt_id 103; id 104 and 105 have the same apparel id
* there is a deeper choice where the user must choose between one item or one of each of two choices
    * the language-based version of this is "a leather armor chest piece, or a leather armor arm and a leather armor leg (your choice as to left or right arm or leg)
    * we represent this by having the two choices have each other as alts, and then four copies of the lone item (the leather armor chest piece in this case) each with an alt_id of the four other items

|id|apparel_id|alt_id|
|---|---|---|
|6|59|7|
|7|60|6|
|8|57|9|
|9|58|8|
|10|56|6|
|11|56|7|
|12|56|8|
|13|56|9|

equipping apparel should be handled as part of character review

apparel schema:
```sql
CREATE TABLE IF NOT EXISTS apparel_types (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT
);
CREATE TABLE IF NOT EXISTS apparel (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "type" INTEGER, -- smallint
  "dog" INTEGER, -- bool
  "phys_dr" INTEGER, -- smallint
  "enrg_dr" INTEGER, -- smallint
  "rads_dr" INTEGER, -- smallint
  "eff" TEXT, -- json array of strings
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
  "rarity" INTEGER, -- smallint
  "base_health" INTEGER, -- smallint
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id),
FOREIGN KEY (type) REFERENCES apparel_types (id)
);
CREATE TABLE IF NOT EXISTS character_apparel (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "apparel_id" INTEGER, -- smallint
  "character_id" TEXT, -- uuid
  "equipped" INTEGER, -- bool
  "legendary" INTEGER, -- bool
FOREIGN KEY (apparel_id) REFERENCES apparel (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;
);
CREATE TABLE IF NOT EXISTS apparel_mods (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "slot" INTEGER, -- smallint
  "phys_dr" INTEGER, -- smallint
  "enrg_dr" INTEGER, -- smallint
  "rads_dr" INTEGER, -- smallint
  "health" INTEGER, -- smallint
  "effects" TEXT, -- json array of strings
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
  "skill" INTEGER, -- smallint
FOREIGN KEY (slot) REFERENCES apparel_slots (id),
FOREIGN KEY (skill) REFERENCES skills (id)
);
CREATE TABLE IF NOT EXISTS character_apparel_mods (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_apparel_id" INTEGER, -- smallint
  "mod_id" INTEGER, -- smallint
FOREIGN KEY (character_apparel_id) REFERENCES character_apparel (id),
FOREIGN KEY (mod_id) REFERENCES apparel_mods (id)
);
CREATE TABLE IF NOT EXISTS apparel_covers (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "apparel_id" INTEGER, -- smallint
  "location_id" INTEGER, -- smallint
FOREIGN KEY (apparel_id) REFERENCES apparel (id),
FOREIGN KEY (location_id) REFERENCES body_locations (id)
);
CREATE TABLE IF NOT EXISTS apparel_slots (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT
);
CREATE TABLE IF NOT EXISTS apparel_slot_available (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "apparel_id" INTEGER, -- smallint
  "slot_id" INTEGER, -- smallint
FOREIGN KEY (apparel_id) REFERENCES apparel (id),
FOREIGN KEY (slot_id) REFERENCES apparel_slots (id)
);
CREATE TABLE IF NOT EXISTS apparel_mod_available (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "apparel_id" INTEGER, -- smallint
  "mod_id" INTEGER, -- smallint
FOREIGN KEY (apparel_id) REFERENCES apparel (id),
FOREIGN KEY (mod_id) REFERENCES apparel_mods (id)
);
```

###### consumables

most consumables are simple choices between two, represented by having each other's id as their alt_id, like in weapons and apparel

there is one edge case, where the choice is 4 of one item or 2 of another. this is represented like so:

|id|consumable_id|alt_id|
|---|---|---|
|25|148|29|
|26|148|29|
|27|148|30|
|28|148|30|
|29|149|25|
|30|149|27|

you can see that 148 is the 4 and 149 is the 2

consumable schema:
```sql
CREATE TABLE IF NOT EXISTS consumables (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "type" INTEGER, -- smallint
  "heals" INTEGER, -- smallint
  "eff" TEXT, -- json array of strings
  "rads" INTEGER, -- smallint
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
  "rarity" INTEGER, -- smallint
  "duration" TEXT, -- single char
  "addiction" INTEGER,
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id),
FOREIGN KEY (type) REFERENCES consumable_types (id)
);
CREATE TABLE IF NOT EXISTS character_consumables (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "consumable_id" INTEGER, -- smallint
  "quantity" INTEGER, -- smallint
  "character_id" TEXT, -- uuid
FOREIGN KEY (consumable_id) REFERENCES consumables (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;
);
```

###### robot modules

all robot module choices are select one of x, so they either have each other's id as alt_ids or form a loop, like how we handled weapons and apparel

robot module schema:
```sql
CREATE TABLE IF NOT EXISTS robot_modules (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "eff" TEXT, -- json array of strings
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
  "rarity" INTEGER, -- smallint
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
CREATE TABLE IF NOT EXISTS character_robot_modules (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "module_id" INTEGER, -- smallint
  "character_id" TEXT, -- uuid
  "equipped" INTEGER, -- bool
FOREIGN KEY (module_id) REFERENCES robot_modules (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;
);
```

###### gear

gear has no options, so it doesn't have an alt_id field

gear schema:
```sql
CREATE TABLE IF NOT EXISTS gear (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "eff" TEXT, -- json array of strings
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
  "rarity" INTEGER, -- smallint
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
CREATE TABLE IF NOT EXISTS character_gear (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "gear_id" INTEGER, -- smallint
  "quantity" INTEGER, -- smallint
  "character_id" TEXT, -- uuid
FOREIGN KEY (gear_id) REFERENCES gear (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE;
);
```

#### character review

this shows all the character data before the user accepts it. it has the following sections:

##### identity

* name
* level
* xp
    * xp = level * (level-1) * 50
* origin
* background
* poison dr
* defense
* initiative
* hp
* melee modifier

##### special

* each special value
* number of luck points

##### skills

* all skills with points, with indication of tagged skills

##### dr

* list all the limbs for the character per their origin:

current impl func for setting limbs
```rs
    pub fn update_active(&mut self, robot_type: RobotType) {
        match robot_type {
            RobotType::Handy => {
                self.head = Limb::new_inactive();
                self.torso = Limb::new_inactive();
                self.body = Limb::new_active();
                self.arm_left = Limb::new_inactive();
                self.arm_right = Limb::new_inactive();
                self.leg_left = Limb::new_inactive();
                self.leg_right = Limb::new_inactive();
                self.optics = Limb::new_active();
                self.arm_1 = Limb::new_active();
                self.arm_2 = Limb::new_active();
                self.arm_3 = Limb::new_active();
                self.thruster = Limb::new_active();
                self.wheel = Limb::new_inactive();
                self.track_left = Limb::new_inactive();
                self.track_right = Limb::new_inactive();
            },
            RobotType::Robobrain => {
                self.head = Limb::new_active();
                self.torso = Limb::new_inactive();
                self.body = Limb::new_active();
                self.arm_left = Limb::new_active();
                self.arm_right = Limb::new_active();
                self.leg_left = Limb::new_inactive();
                self.leg_right = Limb::new_inactive();
                self.optics = Limb::new_inactive();
                self.arm_1 = Limb::new_inactive();
                self.arm_2 = Limb::new_inactive();
                self.arm_3 = Limb::new_inactive();
                self.thruster = Limb::new_inactive();
                self.wheel = Limb::new_inactive();
                self.track_left = Limb::new_active();
                self.track_right = Limb::new_active();
            },
            RobotType::Securitron => {
                self.head = Limb::new_active();
                self.torso = Limb::new_inactive();
                self.body = Limb::new_active();
                self.arm_left = Limb::new_active();
                self.arm_right = Limb::new_active();
                self.leg_left = Limb::new_inactive();
                self.leg_right = Limb::new_inactive();
                self.optics = Limb::new_inactive();
                self.arm_1 = Limb::new_inactive();
                self.arm_2 = Limb::new_inactive();
                self.arm_3 = Limb::new_inactive();
                self.thruster = Limb::new_inactive();
                self.wheel = Limb::new_active();
                self.track_left = Limb::new_inactive();
                self.track_right = Limb::new_inactive();
            },
            RobotType::None | RobotType::Synth => {
                self.head = Limb::new_active();
                self.torso = Limb::new_active();
                self.body = Limb::new_inactive();
                self.arm_left = Limb::new_active();
                self.arm_right = Limb::new_active();
                self.leg_left = Limb::new_active();
                self.leg_right = Limb::new_active();
                self.optics = Limb::new_inactive();
                self.arm_1 = Limb::new_inactive();
                self.arm_2 = Limb::new_inactive();
                self.arm_3 = Limb::new_inactive();
                self.thruster = Limb::new_inactive();
                self.wheel = Limb::new_inactive();
                self.track_left = Limb::new_inactive();
                self.track_right = Limb::new_inactive();
            }
            _ => {
                self.head = Limb::new_active();
                self.torso = Limb::new_inactive();
                self.body = Limb::new_active();
                self.arm_left = Limb::new_active();
                self.arm_right = Limb::new_active();
                self.leg_left = Limb::new_active();
                self.leg_right = Limb::new_active();
                self.optics = Limb::new_inactive();
                self.arm_1 = Limb::new_inactive();
                self.arm_2 = Limb::new_inactive();
                self.arm_3 = Limb::new_inactive();
                self.thruster = Limb::new_inactive();
                self.wheel = Limb::new_inactive();
                self.track_left = Limb::new_inactive();
                self.track_right = Limb::new_inactive();
            }
        }
    }
```

* equip the best equipment
    * robots can only wear robot armor
        * robots can wear hats but do not get the benefits of the hat
    * any limb can only be covered by an outfit or by clothing and armor
    * by default the character should equip what gives them the best phys dr, followed by enrg dr, followed by rads dr
* show what equipment covers what parts and what physical, energy, and rads dr each provide

##### weapons

* show all weapons
    * weapon name
    * skill
    * target number
    * if the skill is tagged
    * damage
    * effects
    * damage type
    * fire rate
    * range
    * qualities
    * ammo
    * weight
* this includes attaching mods that come with the weapon per the background and applying the changes from the mod
    * TODO: explain mods

##### traits and perks

* type of character (with origin in parentheses)
* traits taken
* perks taken

##### inventory

* item, weight, quantity for each of:
    * ammo
    * apparel
    * consumables
    * robot modules
* current weight
* max weight

### character sheet

the character sheet is broken into several sections. the first section shows the character and player name, the amount of xp, level, party, amount of xp to next level and has buttons for exporting, writing notes, and adding/removing xp.

#### identity information

left-aligned
```
character name - player name
party name
```

centered
```
xp | level
(xp to next) [add/remove xp button]
```

when xp to next is less than or equal to 0, it should turn into a level-up button

right-aligned
```
[export button]
[notes button]
```

below that, there should be two blocks that expand when clicked: one that displays the origin, and another that displays the background. when clicked, they show the description.

#### special attributes

below that is the special:

`  S:  10    P:  10    E:  10    C:  10    I:  10    A:  10    L:  10`

#### skills and combat data

below that is the title row for the skills and also the luck points

left-aligned
```
T  Skill          Ranks
```

aligned under the luck attribute above
```
[-] currentlp/maxlp [+] lp
```

below the skill title row is the skill table. the first column should have an asterisk if the skill is tagged, the second should have the skill name, and the third should be the number of ranks. the skill name should be right-padded with dots

next to the skill table is the combat block. this contains various combat related stats and information regarding each body part.

combat stats:
|defense|              |initiative|         |HP [-] currenthp/maxhp [+]|
|       |melee modifier|          |poison dr|                          |

each body part block should be formatted like so:

```
body part name
P: 0  E: 0  R: 0
equipped apparel
```

the placement of each body part block should roughly align with the location of the part. it should look like four rows of parts; heads/head-like parts go in the center of the first row, arms/arm-like parts are spread evenly on the second row, body/torso is centered on the third row, and legs/leg-like parts are spread evenly on the fourth row

#### weapons table

below the skills and combat stats section is the weapons table. it's identical to the one in the character review page, except that there's an add/remove weapons button at the bottom

#### inventory and traits/perks

belwo the weapons table is the inventory and traits/perks. the inventory section should start with caps

`caps              99 [add/remove caps]`

it should then be followed by ammo

` ammo               weight quantity`

then apparel, where equipped is a button that shows whether the current item is equipped

` apparel            weight equipped`

then consumable

` consumable         weight quantity`

then modules

` module             weight equipped`

then gear

` gear               weight quantity`

and then misc, which is just a list of custom values.

at the bottom of these tables is the current weight, maximum weight, and an add/remove items button

next to the inventory is traits and perks. if the character has two traits, then they should be side by side, otherwise it should be centered in the middle of the first row. perks should form two columns under the traits. they should behave like the origin and background, where clicking them expands the block and shows the description for the trait or perk

#### buttons

the export button bring up the save dialog to prompt the user to save the character as a json file.

the notes button should open a window with a text field for inputing notes

the add/remove xp button should open a window for adding or removing xp

the level button (when visible and active) should walk the user through leveling up their character: choosing a skill to rank up and choosing a perk to add.

the -/+ buttons for lp and hp should decrement and increment the current lp/hp respectively

the add/remove weapons button should open a window that allows the user to add and remove weapons, sorting weapons by their skill

the add/remove caps button should look like the xp one but for caps

the equipped buttons should equip/unequip its corresponding item

the add/remove items should open a window that allows the user to add and remove items, with a tab for each type of item (ammo, apparel, consumables, modules, gear, and misc). the misc tab should just have a text field for typing a custom item

there should also be an x at the top right of the character sheet for returning to the main menu
