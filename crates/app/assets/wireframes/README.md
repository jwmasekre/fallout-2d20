# Item drawings

The mods window shows an item as a line drawing, with a dropdown for each mod
slot and a line from it to the slot's part. Each drawing is an SVG file here.
An item without one keeps the list.

## The file's name

`weapons/<name>.svg` or `apparel/<name>.svg`: the item's name in lowercase,
with `-` for everything that isn't a letter or a digit, and no apostrophes.

| item | file |
| --- | --- |
| 10mm Pistol | `weapons/10mm-pistol.svg` |
| Pipe Bolt-Action | `weapons/pipe-bolt-action.svg` |
| Leather Torso | `apparel/leather-torso.svg` |

## The parts

Name the group (or layer, or single shape) of each part after its slot:

- weapons: `slot-receiver`, `slot-barrel`, `slot-stock`, `slot-grip`,
  `slot-magazine`, `slot-sights`, `slot-muzzle`, `slot-capacitors`,
  `slot-dish`, `slot-fuel`, `slot-tank`, `slot-nozzle`, `slot-blade`,
  `slot-blunt`, `slot-frame`
- apparel: `slot-weave`, `slot-jumpsuit`, `slot-material`, `slot-upgrade`,
  `slot-plating`, `slot-system`

Only the item's own slots are needed: the mods window lists them. Whatever has
another name, or none, is drawn too, but belongs to no slot.

The line to a part starts in its middle. To start it somewhere else, put a
small circle there and name it `dot-barrel` (and so on). It isn't drawn
itself, and it needs a fill or a stroke, or the reader skips it.

Where the name goes:

- **Inkscape:** the layer's name, or the label or ID under Object Properties
- **Illustrator:** the name in the Layers panel
- **Figma:** the layer's name, with "Include id attribute" on when exporting
- **by hand:** `<g id="slot-barrel">`

## The lines

- Colors don't matter: everything is drawn in the theme's text color, and the
  part under the pointer in its accent color.
- Stroke width and opacity do. The examples use 2 for outlines, and 1 at 60%
  for details.
- Fills aren't drawn: a filled shape becomes its outline. So nothing hides
  what's behind it; leave out the lines that shouldn't be seen.
- Dashes, text, pictures, clipping and masks are ignored. Turn text into paths.
- The size of the page doesn't matter; empty edges are cut off. Wide drawings
  fit the window best.

## Trying one out

A drawing in your own folder is used instead of the one here, without
building, and the open mods window shows it about a second after you save:

- Windows: `%APPDATA%\fallout_2d20\wireframes\weapons\10mm-pistol.svg`
- Linux: `~/.config/fallout_2d20/wireframes/weapons/10mm-pistol.svg`
- macOS: `~/Library/Application Support/fallout_2d20/wireframes/weapons/10mm-pistol.svg`

The window says when the file can't be read, and which slots nothing in it is
named after. Put the finished file here to build it into the app; that's how
players, phones and the browser get it.

`cargo test -p fallout_app wireframe` checks that every file here can be read.
With `FALLOUT_DB` set to a copy of the database and `-- --include-ignored`, it
also checks the names of the files and their slots.
