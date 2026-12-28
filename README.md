# fallout_2d20

A desktop character creator and manager for Modiphius' **Fallout: The
Roleplaying Game** (2d20 system), with tools for the GM. Written in Rust with
[egui](https://github.com/emilk/egui), for Windows and Linux, with the
player's side also on Android phones and, from a server of your own, in a
browser.

> Unofficial fan project. Not affiliated with or endorsed by Modiphius
> Entertainment or Bethesda. No rulebook content is included in this
> repository; the game data lives in a database you supply.

## Features

**Character creation**: a step-by-step flow: origin and traits, SPECIAL,
skills and tags, perks, background equipment (with its either/or choices and
loot-table rolls), and a review page. Sourcebooks can be switched on or off
per party.

**Character sheet**
- Health, luck, rads, XP and caps steppers; level up and de-level.
- Damage resistance per body location, showing what is worn there.
- Perk effects applied to the numbers (Adrenaline Rush, Nerd Rage!, Toughness,
  Commando, Rifleman, Junk Shield and more) and to each weapon.
- Weapon mods applied to damage, rate, range, effects and qualities.
- Inventory: add and remove items, equip apparel, use consumables. Active
  consumable effects are listed until ended.
- Export and import characters as JSON.

**Management**: characters, players and parties: assign characters to
players and parties, and choose which sourcebooks each party may use.

**Campaign (GM tools)**: a view of a party with each character's combat
stats, SPECIAL and skills, and gear. Party and GM action point pools; HP,
luck and rads for everyone; XP and caps awards to several characters at once.

**Campaign builder**: a second program, `fallout_campaign`, for writing a
campaign of your own. It has the shapes the quest books share (campaigns,
chapters, quests, acts and scenes) with a question for every blank, ideas to
roll for, and links to the pages where the books do it well. Set the level the
characters start at, and it says about what level they'll be at every quest and
fight, how hard each fight is for them, where they'd fall short, and what would
make up for it. There's a map of what leads to what, a list of people and
places, a page for playing it, and an export to Markdown. It uses the main
program's database: link a campaign to a party to send it fights and places.

**Database content editor**: browse and edit any table, and import rows from
CSV, for entering sourcebook material without a separate database tool.

**Look and feel**: six themes, an optional CRT shader, a custom title bar,
system file dialogs, keyboard navigation, and a layout that scales with the
font size and window width.

**Rules reference** (F1, or "rules" in the top bar): the table's cheat
sheet, searchable, with core rulebook page numbers and room for your own
house rules. It docks beside any page or pops out into its own window.
Hover almost any number on the character sheet for the rule behind it, and
click to open it in the reference (there's a setting to turn this off).
"What can I do?" on the sheet and on each turn of an encounter lists the
actions, attacks and ways to spend AP and luck, with the character's own
numbers.

**Loot tables**: every table from the books in one place, with the chance of
each result. Search for an item to see where it turns up and how often.
Roll on any of them, move a result with Luck, and give what turns up straight
to a character.

**Dice**: a dice window over any page (F2) for skill tests, combat dice, hit
locations and anything else. With a character sheet or an encounter turn open
it fills in that character's target numbers and weapons.

**Crafting**: every recipe in the books by workbench. Pick a character to see
what they know and what they're short of, then craft: the app rolls the test
(or takes the table's result), uses up the materials and adds the item.

**Companions** (companion / allies on a sheet, or manage campaign, party NPCs):
a character with Dogmeat, Hired Help or Robot Wrangler picks a companion, which
levels with them and takes perks of its own. A dog can wear the dog armor its
owner carries.

**Specific junk** (manage campaign, the junk switch): instead of common,
uncommon and rare, the sheet lists steel, screws, circuitry and so on, and
junk items break down into them. Junk from before the switch stays generic,
and can't be used, until its owner or the GM says what it is. Switching back
keeps the names. Crafting then asks for materials by name; which ones is a
placeholder for now, listed in `docs/junk-recipes.csv`.

**Vehicles** (gm tools): the ones from the Wanderer's Guide and Royal Flush,
and your own. In an encounter, add one, put people in it, and it moves on its
pilot's turn: driving, mounted guns, ramming, going out of control, and what
happens to everyone aboard when it's hit.

A party can keep its own (manage campaign, vehicles), owned together or by one
character: fuel and trips, repairs, mods and a trunk. What happens to it in a
fight stays with it, and players in a hosted game can look it over.

**After a fight** (an encounter, "after the fight"): XP for the NPCs that were
beaten, and what's on the bodies: caps, gear, ammunition, junk, and what
butchering or salvaging brings, to give to a character. Two to five of the same
NPC can act as a group. "for..." beside the xp box gives the XP of a quest or a
challenge at the party's level, and "traps and hazards" (gm tools, or an
encounter's damage) lists the books' traps with their damage to roll.

**Travel** (manage campaign): journeys by the rules of the GM's Toolkit, Winter
of Atom or Royal Flush, on foot or in one of the party's vehicles; camps with
their traits and visitors; what the hours do to everyone's hunger, thirst, sleep
and Fatigue, in any weather; and weather and terrain to look up. The optional
thirst rules are switched on there.

**Gambling** (manage campaign): blackjack, caravan, craps, roulette, poker or any
other game, against the house or each other, with the caps changing hands when
it's settled. A medical storefront can treat characters for caps, ore from the
loot tables is smelted under crafting, and places under factions can keep track
of their outlook, defenses and water.

**Random encounters** (manage campaign): the books' encounter tables, and
Royal Flush's encounter deck with its cards remembered per party. Roll, draw or
pick a result, settle who turns up and how many with the difficulty in view,
and send them to the encounter tracker.
Make tables of your own with "new table" or "copy and edit"; the loot tables
page has the same.

**Scavenging** (manage campaign): places for the party to search. Roll one up
by the Toolkit's rules or add one of the books' own, change anything, then
play it: who lives there goes to the encounter tracker, the search uses the
characters' numbers, and finds go straight to a character. Each party's places
remember what's been searched, found and dealt with.

**Settlements** (manage campaign): give the settlers and characters their work,
start buildings, trade, and end the day to see what comes of it. The stockpile
moves things to and from characters. Players in a hosted game see how the place
is doing and what they could do there; you decide what happens.

**Factions** (manage campaign): where the party stands with factions and
settlements, from hostile to allied. A character can have a rank of their own.
Note what they did for and against a faction, roll the reputation test, and see
how hard it is to get help or supplies. Players in a hosted game see their ranks.

**Storefronts** (manage campaign): stores for the party by type and size, with
rolled caps and stock at the rarities the books give them. Change anything by
hand, look for something rare, and copy the price list to share. "Open to
players" lets everyone in a hosted game visit: they pick what to buy and sell,
and the request pops up for you to haggle over, change, approve or decline.
Tick "they can buy without asking" to let purchases straight through. "Trade
for" does the same at the table, without a hosted game.

**Your own books**: choose your sourcebook PDFs in settings (or let the app
find them in a folder), and page references open them at that page. Hover an
item's name for its page, click to open it. The app has page numbers only,
never the books' text.

**Terminal version**: character creation, the full character sheet (items,
mods, legendary effects, power armor, conditions, companion and allies) and
level up in a terminal
(`--tui`, or a hidden key in the GUI), in the theme's colors or the
terminal's own.

**In a browser** (8.0.0): run the web server at home, invite your players, and
they open their characters on any phone or computer with a username and password
or Google. Your desktop app keeps its own database and keeps the two the same.
[docs/web.md](docs/web.md) has the steps.

## Building

You need a stable [Rust toolchain](https://rustup.rs/).

```sh
cargo build --release
```

The executables are `target/release/fallout_2d20` and the campaign builder,
`target/release/fallout_campaign` (`.exe` on Windows).

Playing over the network (2.6.0): the GM uses "host a game", ticks the
parties to host and reads out each one's join code; players use "join a
game" on the same network (if the game isn't listed, type the address the
host screen shows). The app uses TCP port 47621 and UDP port 47620
(Windows asks to let it through the firewall the first time; allow private
networks). Host and players need the same app version. Traffic isn't
encrypted: it's meant for a home or table network.

To tag a release (from PowerShell, in the repository), once the crate versions
are bumped and pushed:

```powershell
.\tools\tag-release.ps1 -Version "2.2.0"
```

It checks the tree is clean, the commit is on `origin/main`, every
`Cargo.toml` says that version and the tag is new. Then it builds, copies both
programs (and LICENSE) into `..\fallout_2d20_releases`, starts it so you can try it
(this also migrates the database there), and after you close it and confirm,
creates `v2.2.0`, pushes it and zips the programs, database, `readme.txt` and LICENSE
into `fallout_2d20-2.2.0-windows.zip`. `fallout_2d20-2.2.0-windows-update.zip` is the
same without the database, for people who already have the app. Attach both to the
release on GitHub: the app offers the update zip, by that name. Options: `-Commit <sha>` (default
HEAD), `-NoPackage` (tag only), `-Build` (build without packaging),
`-ReleasesDir <path>`, `-NoPush`, `-Yes` (no confirmation). `Get-Help .\tools\tag-release.ps1`
shows the details.

On Linux the file dialogs use the desktop portal, so a portal implementation
(for example `xdg-desktop-portal-gtk` or `-kde`) should be installed.

### Android

GitHub builds the Android app on every push to main (Actions, "android",
Artifacts). It has the player's side: creation, the sheet, level up, dice,
rules and joining a game. It needs Android 8 or later and a copy of the
database, chosen once on the phone. [docs/android.md](docs/android.md) has the
steps, and the key to make first so updates install over each other.

## Running

The app needs two things that are **not** in this repository:

- **The database**: `fallout_2d20.db`, the SQLite file with the game data.
  By default the app looks for it in the folder it is started from; the path
  can be changed in settings. On first start with a new build the app applies
  any pending migrations, after copying the file to `fallout_2d20.db.bak-<time>`.
- **A font** (optional): any `.ttf` or `.otf` can be chosen in settings; with
  none chosen, egui's built-in font is used.

The campaign builder (`fallout_campaign`) uses the same database and the same
settings: keep both programs in one folder, and change the settings in either.
When a new version has to update the database, close one before starting the
other.

Settings are saved in your configuration folder under
`fallout_2d20/settings.json` (`%APPDATA%` on Windows, `~/.config` on Linux).

### The terminal version

`fallout_2d20 --tui` runs a terminal version of character creation, the
character sheet and levelling (it shares the database, the rules and the
settings file with the GUI). From the GUI, press the backquote / tilde key
on the main menu to open it in a console window of its own. Keys: arrows to
move, enter to choose, left / right for less / more, tab and shift+tab
between creation pages, esc to go back. The menu switches its colors
between the GUI's theme and the terminal's own.

## Tests

```sh
cargo test
```

Tests that need a real database are marked `#[ignore]`. Run them against a
**copy** of the database:

```sh
FALLOUT_DB=/path/to/copy.db cargo test -p fallout_db -p fallout_campaign -p fallout_server -- --ignored
```

## Layout

| Path | What it holds |
|---|---|
| `crates/core` | The rules: SPECIAL, skills, perks and their effects, derived stats, equipment, weapon mods, consumables, level-up. No I/O. |
| `crates/db` | SQLite access (sqlx): loading the catalog, saving characters, players and parties, the content editor. |
| `crates/db/migrations` | Schema changes and data entry for new sourcebooks, applied in order. |
| `crates/app` | The egui application. |
| `crates/campaign` | The campaign builder, a second program on the same database. Its pages are in `crates/app/src/builder`. |
| `crates/net` | Playing over the network, and syncing with the web server. |
| `crates/server`, `web` | The web server and its pages. |
| `crates/sqlx_web` | What `crates/db` uses in a browser, where sqlx doesn't run. |
| `tools/web` | The web server's Docker image. |
| `tools/android` | Building and trying out the Android app. |
| `docs/` | Design notes per crate, and `git-history.md`, a log of every git command run on this repository. |
| `application.md` | The original specification and roadmap. |
| `perk_effects.md` | The perk effects the app applies. |
| `tools/` | One-off scripts used to build migrations. |

## Status

Version 1.4.1. Character creation, the sheet, management and the first GM
tools are done; the New Vegas sourcebook's weapons, apparel and equipment
packs are entered. See `application.md` for the roadmap (crafting, weapon
mods on characters, addictions and diseases, and more).

## License

Copyright (C) 2026 jwmasekre

This program is free software: you can redistribute it and/or modify it under
the terms of the GNU Affero General Public License as published by the Free
Software Foundation, either version 3 of the License, or (at your option) any
later version. See [LICENSE](LICENSE).

In short: you may use, change and share it, but if you distribute a changed
version, or let people use a changed version over a network (for example as a
web app), you must make its source available under the same license.

The license covers this code only. Fallout and its rules, names and setting
belong to their owners and are not licensed here.
