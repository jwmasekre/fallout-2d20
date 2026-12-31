# The web version (8.0.0)

Players open a site, sign in, and use their characters in the browser of a phone
or a computer. The site runs on your own server or NAS. Your desktop app keeps
its own database and keeps the two the same, so a game goes on when the server
or the internet doesn't.

## What you need

- A computer that is always on and runs Docker (amd64 or arm64), with some
  hundred MB of room on **its own disk**. SQLite databases break on a network share.
- An address with https. Passwords don't go over plain http, so the server
  refuses to start without it (only `http://localhost` works, for trying it).
- Optional: a Google OAuth client, for signing in with Google.

## Setting it up

1. Make a folder on the server with `tools/web/compose.yml` in it, and beside it
   a file named `.env`:

   ```
   FALLOUT_URL=https://fallout.example.org
   ```

2. Give it https. One way that needs no open ports in your router is a
   [Cloudflare Tunnel](https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/):
   make one in Cloudflare's dashboard, give it your address with the service
   `http://web:8420`, and add to `.env`:

   ```
   TUNNEL_TOKEN=the token it shows
   FALLOUT_IP_HEADER=CF-Connecting-IP
   ```

   Any other proxy with https (Caddy, the NAS's own, or nginx: see below) can send
   the address to `127.0.0.1:8420` instead. Only set `FALLOUT_IP_HEADER` when every visitor
   comes through a proxy that writes that header itself: it's how the server
   tells visitors apart when it slows down someone guessing passwords.

3. Start it (without `--profile tunnel` if you don't use the tunnel):

   ```
   docker compose --profile tunnel up -d
   docker compose logs web
   ```

   The log has a link for the first GM account. It works once, for 2 days;
   restarting the server makes a new one as long as there is no GM.

4. On the site, open "accounts" and make a key. In the desktop app: gm tools,
   "host a game", "web server". Enter the address and the key, connect, and tick
   the parties to put online. The first connection sends the game data, so nothing
   has to be copied to the server.

5. Back on the accounts page, make a link for each player and send it to them.
   They choose a password, or Google. A link works once, for 14 days.

If Docker can't get the image, it's because GitHub keeps a new one private: on
GitHub, open the package's settings and make it public, or sign in on the server
with `docker login ghcr.io`.

### Behind nginx

The address's DNS entry points at your home network, and the router sends ports 80
and 443 to the computer with nginx. The site, with your own address and certificate
(for example from `certbot --nginx -d fallout.example.org`):

```nginx
server {
    listen 443 ssl;
    server_name fallout.example.org;
    ssl_certificate     /etc/letsencrypt/live/fallout.example.org/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/fallout.example.org/privkey.pem;

    # the desktop app's first connection sends the game data; nginx stops at 1 MB
    client_max_body_size 64m;

    location / {
        proxy_pass http://127.0.0.1:8420;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
    }
}

server {
    listen 80;
    server_name fallout.example.org;
    return 301 https://$host$request_uri;
}
```

And in `.env`:

```
FALLOUT_URL=https://fallout.example.org
FALLOUT_IP_HEADER=X-Real-IP
```

- **nginx on another computer**: add `FALLOUT_BIND=192.168.1.20` to `.env` (the
  address at home of the computer with Docker), and use that in `proxy_pass`. Let
  only the nginx computer reach that port in the firewall: anyone who gets to it
  directly can claim any address in `X-Real-IP`.
- **nginx in Docker**: `127.0.0.1` is the container itself there. Put both on one
  Docker network and use `http://web:8420`.
- **It works from outside but not at home**: some routers can't send you to your own
  public address. Give the name the computer's home address in your home DNS.

### Signing in with Google

1. In the [Google Cloud console](https://console.cloud.google.com/), make a
   project, and under "Google Auth Platform" fill in the consent screen
   (external; the only data used is who they are).
2. Under "Clients", make one of the type "web application", with the authorized
   redirect URI `https://fallout.example.org/auth/google/callback` (your address).
3. Put both values in `.env` and run `docker compose up -d` again:

   ```
   GOOGLE_CLIENT_ID=...
   GOOGLE_CLIENT_SECRET=...
   ```

While the consent screen is "in testing", only the test users you list can sign
in; "publish app" lifts that.

## Living with it

- **Forgotten password**: make them a new link on the accounts page. There is no
  mail.
- **Both changed something**: changes to different things are both kept. When it
  was the same thing, yours counts, and the player is told.
- **A mistake**: "history" beside a character has its earlier versions. A deleted
  character can be brought back from the accounts page.
- **Deleting**: a character that's deleted on the web stays in your desktop app,
  in no party. One you delete in the desktop app stays on the web until you say
  what to do with it, under "web server".
- **Taking a party offline** takes its characters off the server. They stay in
  your app.
- **Backups**: every night to `backups` in the data volume, 14 of them.
  To copy them out: `docker compose cp web:/data/backups ./backups`.
  Copy them to another disk now and then.
- **Updating**: `docker compose pull && docker compose up -d`. The desktop app and
  the server have to be of the same version of the database, and say so if not.
  Update both.

### Bringing back a backup

```
docker compose stop web
docker compose run --rm web restore 2026-12-31
docker compose start web
```

With a day there's no backup of, it lists the ones there are. What was there
before is kept in the data volume, as `game.db.replaced` and
`accounts.db.replaced`.

## Two sheets

"Open" on a character is the sheet for play (8.1.0), made for a phone: health,
luck, rads, ammunition, caps, what's worn, consumables, injuries, notes. It opens
at once and shows what others change within a few seconds. Without a connection
it keeps what was tapped, for as long as the page stays open, and sends it when
the server answers. Tap a number to change it by more than one.

On "things", "add things" has everything there is, with a search (8.2.0). Tap the
name of a weapon or a piece of apparel for its mods, its legendary effect, the
pieces on a power armor frame, to make another one just like it, or to remove it. A
weapon says there what changes its numbers, and by how much (8.26.0).

With the xp for it, "level up" is beside the character's level (8.3.0): a skill,
the perks, and what it comes to, before anything is saved. Perks can be searched,
and flagged for later. "De-level" is on "about", when the xp is below the level's.

Using a book or magazine remembers that it was read (8.4.0), and its perk can be
taken at a level up: "only publications" above the perks finds it (8.4.1), when
there is one. The list is on "about", under the perks: add what they read
before this version there.

"New character" makes one a step at a time (8.5.0): origin, SPECIAL, skills, perks,
background, and a look at all of it before it's finished. Each step is saved when
you go to another one, so "go on" in the list continues it, also when it was
begun in the app.

"More" beside a character has "new version" (8.6.0): a second one that starts as
the first is, to try another origin or level. The first one stays, and nothing is
saved before you finish it. A GM also has "player / party" there, and chooses the
player for a character they make. Your desktop app takes that over the next time
it's connected, if you didn't move the character there yourself in the meantime.
Both need 8.6: an older desktop app puts its own player and party back.

"Stores" is on the sheet's "things" and beside a character under "more" (8.7.0):
the stores that are "open to players" in the desktop app, of the parties that are
online. Pick what to buy and sell, and ask. Where "they can buy without asking"
is on, buying goes through at once; selling always waits for the GM. The request
shows up over any page of the desktop app, with the haggling, and on "trades" at
the top of the site for a GM away from the computer: whoever answers first
decides. What was traded is in the desktop app's store within a few seconds, or
the next time it's connected, together with what you changed there meanwhile.
The closed ones and your notes are on the server too (8.15.0), for the GM's pages
only: players never get them.

"Party" on the sheet (8.8.0) is there when somebody or something goes along: the
character's companion and allies, and the vehicles with "players see it" on in
the desktop app. Players change the HP, luck and injuries of the ones that follow
them. A companion goes up to its owner's level there too, with its attributes,
skills and perks to choose. That's in the desktop app within a few seconds, or
the next time it's connected, together with what you did there meanwhile; if you
changed the stat block itself in that time, yours stays. Players don't get your
notes on them, nor what they think of whom. Adding one, and putting armor on a dog,
is for the GM, under "manage campaign".
Vehicles are to look at: condition, fuel, trunk and stat block. The GM changes them
in the desktop app or under "manage campaign", and players see that at once
(8.18.0; before, only while the desktop app was connected).

The settlements and factions with "players see it" on are there as well (8.9.0),
also to look at: how a settlement does, what they could do there, what's built
and in the stockpile; and the party's rank with each faction. A character with a
rank of their own sees that too, and nobody else does. Not your notes, the log,
what's been done for or against a faction, or an attack on its way. New ones have
"players see it" on, so look through yours before a party goes online.

"Full sheet" is the app itself, for everything else: crafting, the
effects of your own kinds of ammunition.

"Party" at the top is for the GM (8.10.0): everyone in a party that's online, with
HP, luck, rads, injuries and companions to change, both pools of action points,
and xp, caps and things to hand out to whoever is ticked. Below 0 takes away. It's
in the characters' history like any other change. Your desktop app has it all
within a few seconds, or the next time it's connected, with what you did there
meanwhile. Action points used in both places add up; the first time a party goes
online, the desktop app's count. Players see the party's on their sheet, not yours.

"Fights" at the top is for the GM too (8.11.0). Start planning one, "add" the
party, with their companions, and anyone from your codex, one or several, alone or
in groups that act as one. Then it's the desktop app's fight page, made for a phone:
the turn order, everyone's HP, luck and injuries, and range by zones or pair by
pair. On somebody's turn it has what they can attack with and how hard that is
against whom. It rolls, or you roll and type in the damage; "apply" takes off their
resistance, and says what an injury does and who's dying. Characters' HP and ammo
change on their sheets.

It's the same fight on both sides. While they're apart, HP and luck add up, and for
anything changed in both places the desktop app's counts. A fight you delete on the
web stays if you went on with it in the desktop app meanwhile; one you delete in the
desktop app is gone from both. Driving, and hits on vehicles, are under "manage
campaign" and in the desktop
app, and so are XP and loot afterwards. Players see nothing of it. For this
the codex and the party NPCs who follow nobody go to the server as well, where only
GMs get them.

"Places" is for the GM as well (8.12.0): the party's settlements, and where it
stands with factions and other places. For a settlement, set the settlers to work,
say what the characters do, build, trade, move things between the stockpile and a
character, and "end the day": it works out what the desktop app does, and tells you
what happened. When they're attacked, it sets up the fight. For a faction, note
what was done for and against it, roll the reputation test, and ask for help.
Nothing changes by a roll until you say "make it".

They're the same on both sides, as fights are. While they're apart, people, income
and materials add up, and for anything else changed in both places the desktop app's
counts; if a day ended in both, the desktop app's days count. One deleted on
one side stays if it went on in the other. Those that players don't see are on the
server too, where only GMs get them. Opening a settlement's store as a storefront
is in the desktop app.

"Rolls" is for the GM (8.13.0): the loot tables and the random encounter tables,
yours among them. What was found stays on a list until you clear it: change how
many, move a roll up or down for a Luck point, and give things to a character, whose
history has it. An encounter says who turns up and how many, which you can change,
and becomes a fight, a new one or more for one that's there. The list and the
encounter are the party's, so another device shows them too, but the desktop app
doesn't; the deck of cards is the same on both.

Places to scavenge are under "places": make one by its kind and size, or take one
from the books. It has what's in the way, the search (tap a die to roll it again),
what they find, and what's inside it. They're the same on both sides, as settlements
are: searches and finds add up. If you delete a place on one side while something
inside it was changed on the other, that stays, by itself.

Your own tables, the encounter tables and the books' places go to the server for
this, where only GMs get them.

"Manage campaign" in the app itself is for the GM too (8.14.0): a button above the
characters, or the link on the party page. It's the desktop app's own page, for a
computer or a tablet: the party and its awards, encounters with XP and loot after
the fight, random encounters, scavenging, gambling, settlements and factions, and
since 8.15.0 party NPCs and storefronts, open or closed, and since 8.18.0 travel,
extended tests and the party's vehicles, so it has every tab. What
you do there is in your desktop app and on the web's pages within a few seconds. If
two of them changed the same thing at once, numbers such as HP and materials add up,
and for the rest the one that was sent last counts.

Characters you change there are kept in the browser until the server has them.
Everything else on that page isn't: if the server can't be reached, it says so, and
the browser asks before it closes the page. Your desktop app sends the codex, all
tables and the books' places for this, which only GMs get. Until it has, the page
opens without them. What players ask to buy or sell isn't on this page: that's on
"trades" at the top of the site, or in the desktop app.

Tap your name at the top for your account: password, Google, and the theme (8.5.1),
which goes with you to other devices. "custom" has your own colors (8.25.2): it starts as
a copy of the theme before it. The app in the browser takes the account's theme when it
opens, and a theme chosen there is the account's too. The desktop app keeps its own, so
its custom palette has to be picked again here once.

## The NPC codex (8.20.0)

"npc codex" on a GM's front page (and above the characters in the app) opens the
desktop app's page: the books' NPCs and your own, with everything it can do, such as
building an automatron, files of NPCs, and making a character from one. What you save
or delete is on the server at once, also for the fight pages. Your desktop app does
the same when it's connected again. Changed in both places, it goes as for items. One
that was deleted on the web but changed in the desktop app stays.

An NPC that couldn't be sent isn't kept in the browser: the page says so and stays
open. Players never get the codex.

* `GET` and `PUT /api/gm/npcs` (your own; a list of `NpcEdit`), `DELETE
  /api/gm/npcs/{creature|character}/{id}`.
* Each change is a step in `npc_changes` in `accounts.db` until the desktop app has
  said `PUT /api/sync/npc-changes`. The server does them again after each codex the
  desktop app sends.
* An open app asks for your own NPCs again when `/api/gm/app` says that the codex has
  another version.

## Your own tables (8.21.0)

"loot tables" on a GM's front page (and above the characters in the app) opens the
desktop app's page: roll on the tables, give what's found to characters, and make
tables of your own. Your own encounter tables are under "random encounters" of a party
in the app. They're saved on the server at once, so the "rolls" page has them too, and
your desktop app takes them over when it's connected.

Changed in both places, the name, the note, and the dice with their results each go
their own way, and for the rest the desktop app's counts. A table that another table or
a place leads to can't be deleted. Players never get your tables.

* `GET` and `PUT /api/gm/own-tables` (a `TableEdit`), `DELETE
  /api/gm/own-tables/{loot|encounters}/{id}`.
* Each change is a step in `table_changes` in `accounts.db` until the desktop app has
  said `PUT /api/sync/table-changes`.

## Vehicle models, mods and a party's rules (8.22.0)

"vehicles" on a GM's front page (and above the characters in the app) opens the desktop
app's page: the books' vehicles and mods, and your own to make, copy, change and delete.
Vehicles that a party already has are copies, and stay as they are.

Which junk a party has (generic or specific) is chosen at the top of its page in the
app, and its thirst rules under "travel". Players' sheets follow.

It's all on the server at once, and your desktop app takes it over when it's connected.
A vehicle changed in both places is put together field by field (hit locations and
weapons are one), and for the rest the desktop app's counts. Of a rule, what was chosen
on the web counts until the desktop app has heard of it.

* `GET` and `PUT /api/gm/own-models` (a `ModelEdit`), `DELETE
  /api/gm/own-models/{vehicle|mod}/{id}`, `PUT /api/gm/party-rules/{party}` (a `RuleEdit`).
* Each change is a step in `gm_changes` in `accounts.db` until the desktop app has said
  `PUT /api/sync/gm-changes`.

## The campaign builder (8.23.0)

"campaign builder" on the first page, or in the app, opens the builder's own pages:
outline, levels, map, cast and places, play and export.

- A campaign is on the web when it's **for a party that's online**. In the builder, choose
  the party at the top of the outline. One without a party stays on your computer, and
  taking the party away, or offline, takes the campaign off the web but not out of
  your database.
- Your desktop app does the syncing, so changes made in the builder get to the web
  while the main program is open and connected. A new campaign from the browser is in
  the builder's list a few seconds later.
- You can write on both sides, also while the desktop app is off. Answers to different
  questions are put together; when both sides changed the same one, the desktop app's
  counts. A quest that was deleted on one side and changed on the other stays.
- The builder shows what came from the web when you go back to its window, change
  pages, or when it saves something of yours.
- "send the fight" and "add the place" put them with the party's encounters and places
  to scavenge, which are on both sides too.
- Only a GM gets campaigns. Players aren't told that there are any.
- What you type is sent within a second or so. The browser doesn't keep it when the
  server can't be reached: the page says so, and asks before it closes.

## Players and parties (8.24.0)

"players" at the top of a GM's pages has every player, every party that's online, and
their characters. Add, rename and delete them there, choose a party's sourcebooks, and
move a character to another player or party. "players and parties" in the app goes there.

- **A party made on the web is online** in your desktop app from the start. Take it
  offline there like any other; then it's off the web, and stays in the app.
- A player or a party can be **deleted on the web only without characters**, and a player
  only without an account. A party's fights, stores, settlements, vehicles and so on go
  with it, in the desktop app too. Its campaigns stay in the campaign builder, for no party.
- If one that was deleted on the web still has characters in your desktop app, for
  example in a party that isn't online, it stays there and comes back to the web.
- It works while the desktop app is off. A name you changed on both sides is the desktop
  app's, and a sourcebook counts for itself. When the desktop app has another player or
  party of that name already, a new one gets a number ("Night shift (2)").
- To let a new player in, add them first and then send a link from "accounts".

* `GET /api/gm/people`, `POST /api/gm/{players|parties}`, `PUT` and `DELETE
  /api/gm/{players|parties}/{id}`. The steps are in `gm_changes`, like the rules above.

## Your sourcebook PDFs (8.25.0)

Page references in the app ("Core Rulebook p. 96", and the names of items, perks and
NPCs) open your PDF at that page. In the app's settings, "sourcebook PDFs", each person
chooses whether that's **in a new tab** or **beside the app**, in a panel whose edge can be
dragged. On a phone it's always a new tab.

The quick sheet, making a character and levelling up have the page references too, on every
device in a new tab (8.25.1). Someone without the PDFs sees the book and page, without a
link. If a browser blocks the new tab, the app shows a link to tap instead.

1. Put the PDFs in a folder on the server: with Docker a folder `books` beside
   `compose.yml`, or the one that `FALLOUT_BOOKS` names in `.env`. Without Docker it's
   `books` in the data folder. Folders in it are looked through too, one level deep. Docker
   makes the folder if it isn't there. The server only reads it, but as an ordinary user:
   the files have to be readable for everyone (`chmod -R a+rX books`).
2. The server tells the books apart by their file names, like "find them in a folder" in
   the desktop app. "books" at the top of the site has the ones it found. If "test p. 20"
   opens another page, change that book's page offset there. New files show up within half a
   minute.
3. GMs can open them. For a player, tick "may open the sourcebook PDFs" on the accounts page,
   under "player, parties and books". Nobody else gets them, also not with the address.

They're your copies. Check that your license lets you show them to the people you tick.
The books aren't in the nightly backups.

- The site's own viewer (`/book#<book>/<printed page>`, with Mozilla's PDF.js) works on
  phones too, where a browser can't open a PDF at a page. It loads only the parts of
  the file that the page needs, so a 160 MB book opens quickly. "whole PDF" opens the
  file in the browser's own viewer, to print it for example.
- Books on the server have nothing to do with the paths in your desktop app's settings.

* `GET /api/pages`: where things are in the books, and which books this account may open.
* `GET /api/books`, `GET /api/books/{id}` (the file, also parts of it), `PUT
  /api/gm/books/{id}` (`{"offset": 2}`).

## What isn't on the web yet

House rules can be read, but are written in the desktop app. Hosting on your own network still has what it had.

## What is where

| Path | What it holds |
|---|---|
| `crates/server` | The server: accounts, characters, syncing with the desktop app. |
| `web` | The site's pages (SvelteKit): signing in, characters, accounts. |
| `crates/app/src/web.rs`, `crates/app/web` | The app in the browser, at `/app`. |
| `crates/sqlx_web` | What `crates/db` uses there in place of sqlx. |
| `crates/net/src/web_sync.rs`, `player_sync.rs`, `gm_sync.rs`, `merge.rs` | The clients' syncing, and putting two people's changes together. |
| `tools/web` | The Docker image and the compose file. |

- `game.db` is a database like the desktop app's. `accounts.db` has the accounts,
  the sessions and the characters' earlier versions, and is never sent anywhere.
- Players get the books' and your own items, perks and house rules, and their own
  characters. `crates/db/src/game_data.rs` lists what's sent and what isn't; a
  test fails when a new table is on neither list.
- `sheet.rs` is the sheet for play: the page sends what was done, and the rules in
  `crates/db/src/play.rs`, which the app uses too, decide what comes of it.
- Levelling up asks the server after each choice what's next
  (`crates/db/src/level.rs`); the rules are `crates/core/src/level_change.rs`, and
  the app's windows use them too.
- Making a character works the same way (`making.rs`, with the rules in
  `crates/db/src/making.rs`): the page sends what was chosen so far.
- `characters::may_touch` is the one place that decides who may touch a character.
- The app in the browser has its database in memory. Changes go to the server
  within a second; what couldn't be sent is kept in the browser until the next
  visit, and signing out removes it.

## Settings

| Variable | |
|---|---|
| `FALLOUT_URL` | The site's address. The only one that's needed. |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | For signing in with Google. |
| `FALLOUT_IP_HEADER` | See above. |
| `FALLOUT_BOOKS` | The folder with your sourcebook PDFs. |
| `FALLOUT_BIND` | Where Docker listens, when the proxy is on another computer. `127.0.0.1` otherwise. |
| `FALLOUT_SOURCE_URL` | The "source code" link. If you change the program, the license asks you to link to your version. |
| `FALLOUT_DATA`, `FALLOUT_WEB`, `FALLOUT_LISTEN` | Set in the image: the databases' folder, the pages, and where to listen. |

## Working on it

To look at the pages on Windows, `.\tools\try-web.ps1` runs the site on this
computer with a copy of your database and opens it (all but the "full sheet").

The browser app needs `rustup target add wasm32-unknown-unknown`,
[trunk](https://trunkrs.dev) and clang; the pages need Node.

```sh
(cd web && npm ci && npm run build)
(cd crates/app/web && trunk build --dist ../../../web/build/app)
FALLOUT_URL=http://localhost:8420 FALLOUT_WEB=web/build cargo run -p fallout_server
```

Tests, on a copy of the database (the second runs the database tests on what
browsers use instead of sqlx):

```sh
FALLOUT_DB=/path/to/copy.db cargo test -p fallout_server -p fallout_db -- --include-ignored
(cd crates/sqlx_web/db_check && FALLOUT_DB=/path/to/copy.db cargo test -- --include-ignored)
```

## Players' own items (8.17.0)

"your own items" on the front page opens the editor in the app (`/app/#items`). What
a player sends waits on the server until the GM answers, in the desktop app under gm
tools, custom items, or in the browser (below). Approved in the desktop app, the item
goes up with the game data right after, and open browsers take it over within seconds: `/api/app`
has the GM's own items, which `PlayerSync::take` writes before the characters.

* `POST /api/item-requests`, `DELETE /api/item-requests/{id}`: the person's own, and
  only for a campaign they're in.
* `POST /api/sync/item-requests/{id}`: the GM's answer, with the sync key. The waiting
  ones are in the sync list.
* `/api/items` and `/api/items/{kind}/{id}` take `?character=` or `?party=`, because
  an item can be in one campaign only.

## The GM's custom items (8.19.0)

For a GM, "custom items" on the front page (and above the characters in the app) opens
the desktop app's page for them, with what players ask for on top. It works while your
desktop app is off: the server saves an item at once, and players can have it within
seconds. Your desktop app does the same when it's connected again. Changed in both
places, what only one of them changed is kept, and for the rest the desktop app's
counts. An item someone still has in your desktop app isn't deleted there: it comes
back on the web, and the web server section says why.

Unlike characters, an item that couldn't be sent isn't kept in the browser. The page
says so and stays open, so you can try again.

* `PUT /api/gm/items` (`ItemEdit`: the item, and as it was when it was opened),
  `DELETE /api/gm/items/{table}/{id}`, `POST /api/gm/item-requests/{id}`
  (`ItemAnswer`; approving saves the item too).
* The desktop app has the game data, and replaces the server's with it. So each change is
  also a step in `item_changes` in `accounts.db`. The app gets them with `/api/sync`,
  does the same before it sends its game data, and says so with `PUT
  /api/sync/item-changes`. Until then, the server does them again after each game data.
