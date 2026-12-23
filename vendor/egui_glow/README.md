# egui_glow 0.31.1, changed for phones

egui's OpenGL painter, copied from crates.io (Emil Ernerfeldt and contributors,
MIT or Apache-2.0: https://github.com/emilk/egui). `[patch.crates-io]` in the
workspace's Cargo.toml uses it in place of the published one.

The only change is in `src/shader/`: `precision highp float` where it said
`mediump`. On a phone's graphics chip mediump is 16 bits, too coarse for places
in a font texture up to 16384 pixels wide, and letters showed slivers of their
neighbors. Computers ignore the setting, and the Android emulator has full
precision either way.

When egui is updated: see whether the new version still says mediump. If so,
copy it here with the same change; if not, delete this folder and the patch.
