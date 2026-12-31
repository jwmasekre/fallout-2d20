# Git history

Every git (and related file) command Claude runs on this repository, in order,
with its output. Commands run in the project folder unless noted.

## 2026-12-19: first commit

`rm src/main.rs` (unused "Hello, world" from `cargo new`; the workspace builds crates/app)

Wrote `.gitignore` (target, databases and backups, exports, fonts).

$ git status --short
?? .gitignore
?? Cargo.lock
?? Cargo.toml
?? application.md
?? crates/
?? docs/
?? perk_effects.md
?? tools/

$ git config user.name jwmasekre

$ git config user.email josh.masek@joshuamasek.com

$ git branch -m master main

$ git add -A

$ git status --short
A  .gitignore
A  Cargo.lock
A  Cargo.toml
A  application.md
A  crates/app/Cargo.toml
A  crates/app/src/about.rs
A  crates/app/src/app.rs
A  crates/app/src/background_page.rs
A  crates/app/src/campaign_page.rs
A  crates/app/src/content_page.rs
A  crates/app/src/creation.rs
A  crates/app/src/crt.rs
A  crates/app/src/files.rs
A  crates/app/src/items_window.rs
A  crates/app/src/layout.rs
A  crates/app/src/levelup_flow.rs
A  crates/app/src/main.rs
A  crates/app/src/manage_page.rs
A  crates/app/src/menu.rs
A  crates/app/src/owners_page.rs
A  crates/app/src/perk_page.rs
A  crates/app/src/review_page.rs
A  crates/app/src/scale.rs
A  crates/app/src/settings.rs
A  crates/app/src/settings_ui.rs
A  crates/app/src/sheet_page.rs
A  crates/app/src/skills_page.rs
A  crates/app/src/special_page.rs
A  crates/app/src/stats_page.rs
A  crates/app/src/theme.rs
A  crates/app/src/topbar.rs
A  crates/app/src/widgets.rs
A  crates/core/Cargo.toml
A  crates/core/src/attribute.rs
A  crates/core/src/choices.rs
A  crates/core/src/consumables.rs
A  crates/core/src/creation.rs
A  crates/core/src/derived.rs
A  crates/core/src/dice.rs
A  crates/core/src/equipment.rs
A  crates/core/src/facts.rs
A  crates/core/src/ids.rs
A  crates/core/src/inventory.rs
A  crates/core/src/levelup.rs
A  crates/core/src/lib.rs
A  crates/core/src/loot.rs
A  crates/core/src/origin_traits.rs
A  crates/core/src/perk_effects.rs
A  crates/core/src/perk_filter.rs
A  crates/core/src/perks.rs
A  crates/core/src/record.rs
A  crates/core/src/skill_plan.rs
A  crates/core/src/skills.rs
A  crates/core/src/special.rs
A  crates/core/src/text.rs
A  crates/core/src/weapon_mods.rs
A  crates/db/Cargo.toml
A  crates/db/migrations/0001_normalize_character_data.sql
A  crates/db/migrations/0002_defaults_and_party_sourcebooks.sql
A  crates/db/migrations/0003_skilled_choices.sql
A  crates/db/migrations/0004_accepted.sql
A  crates/db/migrations/0005_active_effects.sql
A  crates/db/migrations/0006_new_vegas_45_70.sql
A  crates/db/migrations/0007_new_vegas_small_guns.sql
A  crates/db/src/catalog.rs
A  crates/db/src/content.rs
A  crates/db/src/effects.rs
A  crates/db/src/error.rs
A  crates/db/src/lib.rs
A  crates/db/src/migrate.rs
A  crates/db/src/owners.rs
A  crates/db/src/records.rs
A  crates/db/src/repo.rs
A  crates/db/src/transfer.rs
A  crates/db/tests/real_db.rs
A  docs/core-notes.md
A  docs/db-notes.md
AM docs/git-history.md
A  docs/gui-notes.md
A  perk_effects.md
A  tools/gen_migration.py

$ git commit -m "First commit: fallout_2d20 1.4.0 ..."
ccce8c4 First commit: fallout_2d20 1.4.0

(the history file itself is amended into the commit, so it records the commit that contains it)

Final first commit after the amend: `a677287`.

### Pushing

Your folder's computer has your files but not the GitHub login; Claude's
workspace has the login but not your files. So the commit travels as a git
bundle (one file holding the commits):

$ git bundle create first.bundle main   # in your folder
(first.bundle copied to Claude's workspace, then deleted from your folder)

In Claude's workspace, in a clone of jwmasekre/fallout-2d20:

$ git fetch first.bundle main
$ git reset --hard FETCH_HEAD
$ git push -u origin main
 * [new branch]      main -> main

Back in your folder, so it knows about GitHub:

$ git remote add origin https://github.com/jwmasekre/fallout-2d20.git

$ git update-ref refs/remotes/origin/main main

$ git branch --set-upstream-to=origin/main main
Branch 'main' set up to track remote branch 'main' from 'origin'.

$ git status -sb
## main...origin/main
 M docs/git-history.md

## 2026-12-19: logging the push

$ git add docs/git-history.md
$ git commit -m "Log the first push in the git history"
$ git bundle create update.bundle origin/main..main   # only the new commits
(pushed from Claude's workspace as above, then origin/main moved to match)

## 2026-12-19: New Vegas weapon data

$ git add crates/db/migrations/0006_new_vegas_45_70.sql crates/db/migrations/0007_new_vegas_small_guns.sql crates/db/migrations/0008_new_vegas_energy_weapons.sql docs/db-notes.md

$ git status --short
A  crates/db/migrations/0008_new_vegas_energy_weapons.sql
M  docs/db-notes.md
 M docs/git-history.md

$ git commit -m "New Vegas: small guns and energy weapons data"

## 2026-12-19: mod perk requirement fix

$ git add crates/db/migrations/0009_fix_mod_perk_ids.sql docs/perk-fix-0009.md docs/db-notes.md

$ git commit -m "Fix mod perk requirements pointing one perk too low"

## 2026-12-19: New Vegas big guns and melee

$ git add crates/db/migrations/0010_new_vegas_big_guns_melee.sql docs/db-notes.md

$ git commit -m "New Vegas: big guns, melee and unarmed weapons data"

## 2026-12-19: New Vegas apparel

$ git add crates/db/migrations/0011_new_vegas_apparel.sql docs/db-notes.md

$ git commit -m "New Vegas: apparel data and K9000 ammo"

## 2026-12-19: New Vegas backgrounds and trait-tied packs (made in Claude's workspace)

This change includes code, so it was made in Claude's clone and brought to
your folder the other way round: commit and push here, then a bundle into
your folder.

$ git add -A
$ git commit -m "New Vegas backgrounds; Three Families packs follow the Family trait"
$ git push
$ git bundle create update.bundle origin/main~1..main   # in Claude's workspace
(in your folder: the hand-copied 0012 migration was removed first, since the
commit brings the same file)
$ git fetch update.bundle main
$ git merge --ff-only FETCH_HEAD

## 2026-12-19: New Vegas pack items (made in Claude's workspace)

$ git add -A
$ git commit -m "New Vegas packs: grenade launcher, Dusters and White Glove mask"
$ git push
$ git bundle create update.bundle HEAD~1..main
(in your folder)
$ git fetch update.bundle main
$ git merge --ff-only FETCH_HEAD

## 2026-12-19: Cargo.lock after your 1.4.1 build

$ git add Cargo.lock docs/git-history.md

$ git commit -m "Update Cargo.lock for 1.4.1"

## 2026-12-19: README (made in Claude's workspace)

$ git add README.md docs/git-history.md
$ git commit -m "Add README"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: license (made in Claude's workspace)

LICENSE is the AGPL-3.0 text from the SPDX license list
(github.com/spdx/license-list-data); gnu.org could not be reached from here.

$ git add LICENSE README.md crates/*/Cargo.toml docs/git-history.md
$ git commit -m "License under AGPL-3.0-or-later"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: New Vegas unique loot (made in Claude's workspace)

$ git add -A
$ git commit -m "New Vegas: unique loot, NPC items and bighorner / night stalker food"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: Royal Flush (made in Claude's workspace)

$ git add -A
$ git commit -m "Royal Flush: backgrounds and new equipment"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: Cargo.lock after your 1.4.2 build

$ git commit -m "Update Cargo.lock for 1.4.2"

## 2026-12-19: Laser Rifle's second mod (made in Claude's workspace)

$ git add -A
$ git commit -m "Former Enclave Soldier: Laser Rifle with both mods"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: weapon mods, 1.6.0 (made in Claude's workspace)

$ git add -A
$ git commit -m "1.6.0: weapon mods window and carried mods"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: mods fit their own weapon; removed weapons keep their mods; data audit (made in Claude's workspace)

$ git add -A
$ git commit -m "Mods fit only their own weapon; removing a weapon keeps its mods; data gaps list"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: data fixes (0018), mod rules, mods window height, 1.6.1 (made in Claude's workspace)

$ git add -A
$ git commit -m "1.6.1: data fixes, muzzle/bayonet/skill mod rules, shorter mods window"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: apparel mods and book fixes (0019), 1.7.0 (made in Claude's workspace)

$ git add -A
$ git commit -m "1.7.0: apparel mods; book fixes for power armor, slots, ammo and loot"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: Targeting text, wrapped weapon names, 1.7.1 (made in Claude's workspace)

$ git add -A
$ git commit -m "1.7.1: Targeting reads as the Targeting Computer; weapon names wrap"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: fatigue, addictions, diseases, 1.7.2 (made in Claude's workspace)

$ git add -A
$ git commit -m "1.7.2: fatigue, addictions and diseases"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: power armor frames, legendary effects, 1.8.0 (made in Claude's workspace)

$ git add -A
$ git commit -m "1.8.0: power armor frames and legendary effects"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: get in fix, conditions applied, alcohol and addiction perks, 1.8.1 (made in Claude's workspace)

$ git add -A
$ git commit -m "1.8.1: get in works; conditions change HP, carry weight and Fatigue; alcohol and addiction perks"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: power armor health, legendary numbers, 1.8.2 (made in Claude's workspace)

$ git add -A
$ git commit -m "1.8.2: power armor piece health, legendary effects applied, custom addictions ask the GM"
$ git push
(brought to your folder with a bundle, as before)

## 2026-12-19: bringing 1.8.2 into your folder

Your 1.8.1 build had changed Cargo.lock (version numbers only), which blocked the merge, so I put it back first:

$ git diff Cargo.lock              (checked: only 1.8.0 -> 1.8.1)
$ git checkout -- Cargo.lock       (put back the committed copy)
$ git merge --ff-only FETCH_HEAD

## 2026-12-19: sheet polish and level-up perks, 1.8.3 (made in Claude's workspace)

$ git add -A
$ git commit -m "1.8.3: tighter tables, power armor health on the DR blocks, level-up perk filters and flags"
$ git push
(brought to your folder with a bundle; your build's Cargo.lock again only had the version changed, so it was put back first with git checkout -- Cargo.lock)

## 2026-12-19: health boxes, alignment, max HP per level, 1.8.4 (made in Claude's workspace)

$ git add -A
$ git commit -m "1.8.4: add / remove health boxes, aligned tables, max HP +1 per level"
$ git push
(brought to your folder with a bundle; Cargo.lock put back first if your build changed its version lines)

## 2026-12-19: your about text, and 2.0.0

In your folder:
$ git add crates/app/src/about.rs
$ git commit -m "About text"
$ git bundle create update.bundle origin/main..main   (to bring it here)

Here:
$ git fetch update.bundle main
$ git merge --ff-only FETCH_HEAD
(version set to 2.0.0 in the three Cargo.toml files; Cargo.lock follows)
$ git add -A
$ git commit -m "2.0.0"
$ git tag -a v2.0.0 -m "2.0.0"
$ git push --follow-tags          (failed: this workspace's connection to GitHub refuses tags)
$ git push origin main            (the commit went up without the tag)
$ git tag -d v2.0.0               (dropped here; tag it from your own machine if you want one)
(brought back to your folder with a bundle)

## 2026-12-19: your release settings, and 2.0.1 (made in Claude's workspace)

Your Cargo.toml [profile.release] and .cargo/config.toml (static C runtime), committed as you wrote them:
$ git add Cargo.toml .cargo/config.toml
$ git commit -m "Release build settings"
Then the fixes:
$ git add -A
$ git commit -m "2.0.1: no console window; database and font found next to the exe"
$ git push origin main
(brought to your folder with a bundle; your uncommitted copies of those two files were set aside first, since the commit has the same content)


## 2026-12-19: core creatures (made in Claude's workspace)

$ git add -A
$ git commit -m "Core rulebook creatures in the database"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: core robots and super mutants (made in Claude's workspace)

$ git add -A
$ git commit -m "Core robots and super mutants; NPC character fields; rebuild on new migrations"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: core synths, turrets, Brotherhood and raiders (made in Claude's workspace)

$ git add -A
$ git commit -m "Core synths, turrets, Brotherhood of Steel and raiders"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: core wastelanders and intro quest NPCs (made in Claude's workspace)

$ git add -A
$ git commit -m "Core wastelanders and intro quest NPCs; core book NPCs complete"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: NPC codex replaces the database editor (made in Claude's workspace)

$ git rm crates/db/src/content.rs crates/app/src/content_page.rs
$ git add -A
$ git commit -m "NPC codex on the main menu; database content editor removed"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: Settler's Guide NPCs (made in Claude's workspace)

$ git add -A
$ git commit -m "Settler's Guide NPCs; codex list without the book column"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: Settler's Guide NPCs, part 2 (made in Claude's workspace)

$ git add -A
$ git commit -m "Settler's Guide NPCs part 2: Institute, traders, robots, turrets"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: Wanderer's Guide creatures (made in Claude's workspace)

$ git add -A
$ git commit -m "Wanderer's Guide creatures"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: Wanderer's Guide cryptids, humanoids and robots (made in Claude's workspace)

$ git add -A
$ git commit -m "Wanderer's Guide cryptids, mutated humanoids and robots"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: Wanderer's Guide super mutants, Enclave and Gunners (made in Claude's workspace)

$ git rm -r --cached tools/npc/__pycache__   (Python's cache had been committed by mistake; now ignored)
$ git add -A
$ git commit -m "Wanderer's Guide super mutants, Enclave and Gunners"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: Wanderer's Guide Legion and raiders; Clint's level (made in Claude's workspace)

$ git add -A
$ git commit -m "Wanderer's Guide Legion and raiders; Clint's level"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: Winter of Atom NPCs; second Thermic Lance (made in Claude's workspace)

$ git add -A
$ git commit -m "Winter of Atom questbook NPCs; Minion rank; Wanderer's Guide Thermic Lance"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: Winter of Atom NPCs, part 2 (made in Claude's workspace)

$ git add -A
$ git commit -m "Winter of Atom questbook NPCs part 2; its Yao Guai"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: Winter of Atom NPCs, part 3 (made in Claude's workspace)

$ git add -A
$ git commit -m "Winter of Atom questbook NPCs part 3"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: New Vegas NPCs, part 1 (made in Claude's workspace)

$ git add -A
$ git commit -m "New Vegas NPCs: animals, Legion, companions, NCR; Spore Infection"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-19: New Vegas NPCs, part 2; Boone's ammo (made in Claude's workspace)

$ git add -A
$ git commit -m "New Vegas NPCs part 2: the Strip, Securitrons, tribes, super mutants; Boone's .308 rounds"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: Royal Flush NPCs (made in Claude's workspace)

$ git add -A
$ git commit -m "Royal Flush questbook NPCs"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: Royal Flush NPCs, part 2 (made in Claude's workspace)

$ git add -A
$ git commit -m "Royal Flush questbook NPCs part 2"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: version 2.1.0 (made in Claude's workspace)

$ git add -A
$ git commit -m "2.1.0: NPC codex and NPC data from seven books"
$ git push origin main
(brought to your folder with a bundle; tag v2.1.0 from your machine)

## 2026-12-20: Starter Set NPCs, 2.1.1 (made in Claude's workspace)

$ git add -A
$ git commit -m "2.1.1: Starter Set sourcebook and NPCs"
$ git push origin main
(brought to your folder with a bundle; tag v2.1.1 from your machine)

## 2026-12-20: NPC rules notes (made in Claude's workspace)

$ git add -A
$ git commit -m "Notes on NPC creation, companion, reputation and template rules"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: 2.2.0 NPC builder (made in Claude's workspace)

$ git add -A
$ git commit -m "2.2.0: NPC builder, custom NPC export / import"
$ git push origin main
(brought to your folder with a bundle; tag v2.2.0 from your machine)

## 2026-12-20: builder layout fix (made in Claude's workspace)

$ git add -A
$ git commit -m "NPC builder: wrap attack summaries, keep the editor column at a fixed width"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: release tagging script (made in Claude's workspace)

$ git add -A
$ git commit -m "tools/tag-release.ps1: check and tag a release"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: packaging in the release script (made in Claude's workspace)

$ git add -A
$ git commit -m "tag-release.ps1: build, try out and zip the Windows release"
$ git push origin main
(in your folder: your edit to the script was stashed, then the bundle merged)
$ git stash push -m "my packaging lines for tag-release.ps1" -- tools/tag-release.ps1

## 2026-12-20: 2.2.1 promotions, templates and conversions (made in Claude's workspace)

$ git add -A
$ git commit -m "2.2.1: NPC promotions, templates and conversions"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: 2.3.0 party NPCs, companions, reputation, automatrons (made in Claude's workspace)

$ git add -A
$ git commit -m "2.3.0: party NPCs (companions, allies, reputation) and the automatron builder"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: 2.4.0 encounter tracking (made in Claude's workspace)

$ git add -A
$ git commit -m "2.4.0: encounter tracking"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: fix the range panel crash (made in Claude's workspace)

$ git add -A
$ git commit -m "Encounters: range grids scroll sideways; side-by-side columns never get a negative width"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: short names in the pairs range table (made in Claude's workspace)

$ git add -A
$ git commit -m "Encounters: abbreviated names in the pairs range table, full name on hover"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: party border in the turn order (made in Claude's workspace)

$ git add -A
$ git commit -m "Encounters: heavy border on party characters and party NPCs in the turn order"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: party border in the range tables (made in Claude's workspace)

$ git add -A
$ git commit -m "Encounters: party border in the pairs range table and the turn panel's range list"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: 2.5.0 extended tests, variable initiative (made in Claude's workspace)

$ git add -A
$ git commit -m "2.5.0: extended test tracking, variable initiative"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: 2.6.0 LAN hosting (made in Claude's workspace)

$ git add -A
$ git commit -m "2.6.0: host a game / join a game over the local network"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: connect by address (made in Claude's workspace)

$ git add -A
$ git commit -m "Join a game: connect by address when discovery is blocked; the host screen shows its address"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: 2.7.0 terminal version (made in Claude's workspace)

$ git add -A
$ git commit -m "2.7.0: terminal version (--tui): creation, character sheet, level up"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-20: 2.7.1 American spelling, full terminal sheet (made in Claude's workspace)

$ git add -A
$ git commit -m "2.7.1: American English spelling; the terminal sheet gets items, mods, legendary, power armor, conditions, allies"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-21: 3.1.0 rules reference (made in Claude's workspace)

$ git add -A
$ git commit -m "3.1.0: rules reference (F1) with search, page numbers and house rules; the character sheet fits narrow windows"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-21: 3.1.1 rule hints (made in Claude's workspace)

$ git add -A
$ git commit -m "3.1.1: rule hints on the character sheet and weapons; the rules' own window is now called pop-out"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-21: 3.1.2 what can I do? (made in Claude's workspace)

$ git add -A
$ git commit -m "3.1.2: what can I do? on the character sheet and in encounters; joined players see the party's AP"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-21: 3.2.0 sourcebook PDFs (made in Claude's workspace)

$ git add -A
$ git commit -m "3.2.0: link your sourcebook PDFs and open page references in them; page numbers for 1,723 entries"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-21: 3.3.0 loot tables (made in Claude's workspace)

$ git add -A
$ git commit -m "3.3.0: loot tables page; all loot tables in one shape, checked against the books"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-21: 3.4.0 dice and loot rolling (made in Claude's workspace)

$ git add -A
$ git commit -m "3.4.0: roll on loot tables and give what's found to a character; dice window"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-21: 3.5.0 crafting (made in Claude's workspace)

$ git add -A
$ git commit -m "3.5.0: crafting guide with every recipe in the books; craft for a character"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-21: 3.6.0 storefronts and app icon (made in Claude's workspace)

$ git add -A
$ git commit -m "3.6.0: storefronts with rolled stock; app icon from assets/icon.png; price fixes"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-21: 3.7.0 players shopping at storefronts (made in Claude's workspace)

$ git add -A
$ git commit -m "3.7.0: players shop at storefronts over the network, with the GM's approval and haggling"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-21: 4.0.0 (made in Claude's workspace)

$ git add -A
$ git commit -m "4.0.0: app icon"
$ git push origin main
(brought to your folder with a bundle; `git add crates/app/assets/icon.png` there first, so git sees your copy is the same file)

## 2026-12-21: 4.1.0 random encounter tables (made in Claude's workspace)

$ git add -A
$ git commit -m "4.1.0: random encounter tables and the encounter deck, sent to the tracker; mole rat"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-21: 4.2.0 scavenging places (made in Claude's workspace)

$ git add -A
$ git commit -m "4.2.0: places to scavenge, rolled up or from the books, kept per party"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 4.3.0 settlements (made in Claude's workspace)

$ git add -A
$ git commit -m "4.3.0: settlements run by the GM, with a view for joined players"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 4.4.0 factions (made in Claude's workspace)

$ git add -A
$ git commit -m "4.4.0: reputation with factions and places, for the party or a character"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 4.5.0 ui cleanup (made in Claude's workspace)

$ git add -A
$ git commit -m "4.5.0: ui cleanup, ammo on the weapons table, gm tools menu"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 4.5.1 store keepers and codex groups (made in Claude's workspace)

$ git add -A
$ git commit -m "4.5.1: npcs run storefronts, the codex groups by tag"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 4.5.2 custom tables (made in Claude's workspace)

$ git add -A
$ git commit -m "4.5.2: custom encounter and loot tables"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 4.5.3 characters and npcs (made in Claude's workspace)

$ git add -A
$ git commit -m "4.5.3: npcs from characters, characters from npcs"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 4.5.4 custom ammunition (made in Claude's workspace)

$ git add -A
$ git commit -m "4.5.4: custom ammo effects"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 4.5.5 pulse rounds (made in Claude's workspace)

$ git add -A
$ git commit -m "4.5.5: pulse rounds against robots and power armor"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 5.1.0 vehicles (made in Claude's workspace)

$ git add -A
$ git commit -m "5.1.0: vehicles"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 5.2.0 vehicle management (made in Claude's workspace)

$ git add -A
$ git commit -m "5.2.0: vehicle management"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 5.3.0 specific junk (made in Claude's workspace)

$ git add -A
$ git commit -m "5.3.0: specific junk"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 5.4.0 specific junk in crafting (made in Claude's workspace)

$ git add -A
$ git commit -m "5.4.0: recipes ask for specific junk"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 6.0.0 inverted back and close buttons (made in Claude's workspace)

$ git add -A
$ git commit -m "6.0.0: inverted back and close buttons"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: the book audit (made in Claude's workspace)

$ git add -A
$ git commit -m "docs: what the books have that the app doesn't"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 6.1.0 companions (made in Claude's workspace)

$ git add -A
$ git commit -m "6.1.0: companions"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 6.2.0 GM helpers (made in Claude's workspace)

$ git add -A
$ git commit -m "6.2.0: gm helpers"
$ git push origin main
(your computer couldn't be reached, so this one is for you to run in your folder)

$ git pull --ff-only origin main

$ git add -A
$ git commit -m "docs: git history for 6.2.0"
$ git push origin main

## 2026-12-22: 6.3.0 on the road (made in Claude's workspace)

$ git add -A
$ git commit -m "6.3.0: on the road"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: the same line endings for migrations everywhere (made in Claude's workspace)

$ git add -A
$ git commit -m "keep migrations at unix line endings"
$ git push origin main
(brought to your folder with a bundle; then, there, to write the two newest migrations again:)
$ git checkout -- crates/db/migrations

## 2026-12-22: 6.4.0 gambling, mining, clinics and places (made in Claude's workspace)

$ git add -A
$ git commit -m "6.4.0: gambling, mining, clinics, ratings for places"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-22: 6.4.1 rads lower maximum hp (made in Claude's workspace)

$ git add -A
$ git commit -m "6.4.1: rads lower maximum hp"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-23: 7.0.0 the player's side on Android (made in Claude's workspace)

The Android build only runs on GitHub, so it was worked out on a branch of its
own, and put on main as one commit once it worked.

$ git checkout -b android
$ git commit -m "android: ..."      (several, each pushed to try it)
$ git push origin android
$ git checkout main
$ git merge --squash android        (all of the branch's changes, as one)
$ git commit -m "7.0.0: the player's side on android"
$ git push origin main
$ git branch -D android
$ git push origin --delete android  (GitHub refused it: Claude's access can't delete
                                     branches. It can go; its changes are all in
                                     the commit above)
(brought to your folder with a bundle)

## 2026-12-23: 7.1.0 the NPC packs (made in Claude's workspace)

$ git add -A
$ git commit -m "7.1.0: the five npc packs"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-23: the signing key's password (made in Claude's workspace)

$ git add -A
$ git commit -m "android: sign with keys whose password ends in a carriage return"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-23: 7.2.0 the quest books (made in Claude's workspace)

$ git add -A
$ git commit -m "7.2.0: the quest books"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-23: 7.3.0 the map packs (made in Claude's workspace)

$ git add -A
$ git commit -m "7.3.0: the poster map packs"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-23: 7.3.1 fixes for the phone (made in Claude's workspace)

$ git add -A
$ git commit -m "7.3.1: clean text, momentum and a better sheet on phones"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-23: 7.3.2 (made in Claude's workspace)

$ git add -A
$ git commit -m "7.3.2: rename encounters, remove from the turn order, letter spacing"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-23: 7.3.3 (made in Claude's workspace)

$ git add -A
$ git commit -m "7.3.3: choose a font on the phone"
$ git push origin main
(brought to your folder with a bundle)

## 2026-12-23: 7.4.0, the campaign builder

$ git switch -c campaign-builder
$ git add -A -- . ":!icon.png" ":!icon.psd"
$ git commit -m "7.4.0: the campaign builder"

## 2026-12-23: settings in the campaign builder

$ git add -A -- . ":!icon.png" ":!icon.psd"
$ git commit -m "7.4.0: the settings in the campaign builder"

## 2026-12-23: the web version, in a folder of its own

$ git worktree add -b web ../fallout_2d20_web 6f9eec8
$ git add -A
$ git commit -m "8.0.0 (not released yet): the player's side in a browser"
$ git push -u origin web
$ git add -A
$ git commit -m "8.0.0 (not released yet): new characters, stores and join codes on the lan"
$ git push
$ git add -A
$ git commit -m "8.0.0: version numbers, and the Android app is built on web too"
$ git push
$ git add -A
$ git commit -m "8.0.0: log the merge"
$ git push
$ cd ../fallout_2d20
$ git merge --ff-only web
$ git push origin main

## 2026-12-23: 8.0.1, running a game

$ git switch -c gm-tools
$ git add -A
$ git commit -m "8.0.1: running a game: last party, back from sheets, newcomers in a fight, weapon rolls"
$ cd ../fallout_2d20
$ git merge --ff-only gm-tools
$ git push origin main

## 2026-12-24: 8.0.2, updates

$ git switch -c updates
$ git add -A
$ git commit -m "8.0.2: says when there is a newer version, and which version each side of a lan game has"
$ cd ../fallout_2d20
$ git merge --ff-only updates
$ git push origin main

## 2026-12-24: 8.0.3, new versions of a character

$ git switch -c small-fixes
$ git add -A
$ git commit -m "8.0.3: new versions of a character, origins beside names, a sourcebook warning, nginx"
$ cd ../fallout_2d20
$ git merge --ff-only small-fixes
$ git push origin main

## 2026-12-24: 8.0.4, one-click upgrade

$ git switch -c one-click
$ git add -A
$ git commit -m "8.0.4: one-click upgrade, also to the host's version"
$ cd ../fallout_2d20
$ git merge --ff-only one-click
$ git push origin main

## 2026-12-25: 8.1.0, the sheet for play

$ git switch -c play-sheet
$ git add -A
$ git commit -m "8.1.0: a sheet for play on the web"
$ cd ../fallout_2d20
$ git merge --ff-only play-sheet
$ git push origin main

## 2026-12-26: 8.2.0, inventory and mods on the web

$ git switch -c inventory
$ git add -A
$ git commit -m "8.2.0: inventory and mods on the web"
$ cd ../fallout_2d20
$ git merge --ff-only inventory
$ git push origin main

## 2026-12-26: 8.3.0, level up on the web

$ git switch -c level-up
$ git add -A
$ git commit -m "8.3.0: level up on the web"
$ cd ../fallout_2d20
$ git merge --ff-only level-up
$ git push origin main

## 2026-12-26: 8.4.0, publications read and their perks

$ git switch -c publications
$ git add -A
$ git commit -m "8.4.0: publications read and their perks"
$ cd ../fallout_2d20
$ git merge --ff-only publications
$ git push origin main

## 2026-12-26: 8.4.1, a filter for publications

$ git add -A
$ git commit -m "8.4.1: a perk filter for publications"
$ cd ../fallout_2d20
$ git merge --ff-only publications
$ git push origin main

## 2026-12-26: 8.5.0, character creation on the web

$ git switch -c creation
$ git add -A
$ git commit -m "8.5.0: character creation on the web"
$ cd ../fallout_2d20
$ git merge --ff-only creation
$ git push origin main

## 2026-12-26: 8.5.1, themes for the web pages

$ git add -A
$ git commit -m "8.5.1: themes for the web pages"
$ cd ../fallout_2d20
$ git merge --ff-only creation
$ git push origin main

## 2026-12-26: 8.6.0, new versions and players on the web

$ git switch -c new-version
$ git add -A
$ git commit -m "8.6.0: new versions and players on the web"
$ cd ../fallout_2d20
$ git merge --ff-only new-version
$ git push origin main

## 2026-12-27: 8.7.0, stores and trades on the web

$ git add -A
$ git commit -m "8.7.0: stores and trades on the web"
$ cd ../fallout_2d20
$ git merge --ff-only new-version
$ git push origin main

## 2026-12-27: 8.8.0, companions and vehicles on the web

$ git add -A
$ git commit -m "8.8.0: companions and vehicles on the web"
$ cd ../fallout_2d20
$ git merge --ff-only new-version
$ git push origin main

## 2026-12-27: 8.8.1, hit locations by kind of body

$ git add -A
$ git commit -m "8.8.1: hit locations by kind of body"
$ cd ../fallout_2d20
$ git merge --ff-only new-version
$ git push origin main

## 2026-12-27: 8.9.0, settlements and factions on the web

$ git add -A
$ git commit -m "8.9.0: settlements and factions on the web"
$ cd ../fallout_2d20
$ git merge --ff-only new-version
$ git push origin main

## 2026-12-27: 8.10.0, the party page for the GM

$ git add -A
$ git commit -m "8.10.0: the party on the web, for the gm"

## 2026-12-27: 8.11.0, fights on the web for the GM

$ git add -A
$ git commit -m "8.11.0: fights on the web, for the gm"

## 2026-12-27: 8.12.0, running settlements and factions on the web

$ git add -A
$ git commit -m "8.12.0: running settlements and factions on the web"

## 2026-12-27: 8.13.0, loot, encounter and scavenging rolls on the web

$ git add -A
$ git commit -m "8.13.0: loot, encounter and scavenging rolls on the web"

## 2026-12-27: 8.14.0, the campaign page in the browser

$ git add -A
$ git commit -m "8.14.0: the campaign page in the browser"

## 2026-12-27: 8.15.0, party NPCs and storefronts in the browser

$ git add -A
$ git commit -m "8.15.0: party npcs and storefronts in the browser"

## 2026-12-27: 8.16.0, custom items

$ git add -A
$ git commit -m "8.16.0: custom items for the gm"

## 2026-12-27: 8.17.0, players' own items

$ git add -A
$ git commit -m "8.17.0: players make items for the gm to approve"

## 2026-12-27: 8.18.0, travel, extended tests and vehicles in the browser

$ git add -A
$ git commit -m "8.18.0: travel, extended tests and vehicles in the browser"

## 2026-12-27: 8.19.0, custom items in the gm's browser

$ git add -A
$ git commit -m "8.19.0: custom items in the gm's browser"

## 2026-12-27: 8.20.0, the npc codex in the gm's browser

$ git add -A
$ git commit -m "8.20.0: the npc codex in the gm's browser"

## 2026-12-28: 8.21.0, tables in the gm's browser

$ git add -A
$ git commit -m "8.21.0: loot and encounter tables in the gm's browser"

## 2026-12-28: 8.22.0, vehicles and party rules in the gm's browser

$ git add -A
$ git commit -m "8.22.0: vehicle models and party rules in the gm's browser"

## 2026-12-28: 8.23.0, the campaign builder in the gm's browser

$ git add -A
$ git commit -m "8.23.0: the campaign builder in the gm's browser"

## 2026-12-28: 8.24.0, players and parties on the web

$ git add -A
$ git commit -m "8.24.0: players and parties on the web"

## 2026-12-28: 8.25.0, sourcebook PDFs on the web

$ git add -A
$ git commit -m "8.25.0: sourcebook PDFs on the web, in a new tab or beside the app"

## 2026-12-28: 8.25.1, page references on the phone pages

$ git add -A
$ git commit -m "8.25.1: page references on the phone pages, in new tabs"

## 2026-12-28: 8.25.2, own colors on the web, and a mirelurk's face

$ git add -A
$ git commit -m "8.25.2: own colors on the web, and a mirelurk's face"
$ git checkout main
$ git merge new-version
$ git push

## 2026-12-30: 8.25.3, what a player changed offline

$ git add -A
$ git commit -m "8.25.3: see what a player changed offline before accepting it"

## 2026-12-31: 8.26.0, feedback from the table

$ git add -A
$ git commit -m "8.26.0: where a weapon's numbers come from, duplicates, renamed NPCs, and more from the table"

## 2026-12-31: 8.27.0, item drawings in the mods window

$ git add -A
$ git commit -m "8.27.0: items as line drawings in the mods window"
