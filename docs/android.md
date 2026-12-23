# The Android app (7.0.0)

The same program with the player's side only: character creation, the sheet,
level up, crafting from the sheet, dice, rules and joining a game. The GM's
tools stay on computers for now.

## Getting it onto a phone

1. Once: run `.\tools\make-android-key.ps1`. It makes the key the app is
   signed with and gives it to GitHub. Keep a copy of the folder it makes.
   Without the key each build is signed with a throwaway one, and a new
   version only installs after removing the old one, along with the
   characters in it.
2. Every push to main builds the APK. On GitHub: Actions, the latest
   "android" run, Artifacts, `fallout_2d20-android` (a zip with the APK).
3. Open the APK on the phone, and allow installing from that app when Android
   asks.
4. Close the app on the computer, copy `fallout_2d20.db` to the phone, and
   choose it on the app's first page. It needs Android 8 or later.

The app keeps its own copy of the database. "Replace it" in the settings
swaps in another one, and the characters on the phone with it; the one before
stays in the app's folder as `fallout_2d20.db.previous` until the next time.
"Save a copy" writes the whole database to a file, for a computer or safekeeping.
Export and import on the character pages move one character. In a hosted game
the characters are kept in step anyway.

## How it's built

| File | What it does |
|---|---|
| `crates/app/src/lib.rs` | All the modules. `main.rs` (computers) and `android.rs` start from it. |
| `crates/app/src/android.rs` | `android_main`, and the bridge to Java: typed text, picked files, the room the system bars and the keyboard leave. |
| `crates/app/src/platform.rs` | `phone()`, and where files go. |
| `tools/android/java/.../MainActivity.java` | What only Java can ask for: the keyboard, the file pickers, the back gesture. |
| `tools/android/build.sh` | Cargo, then the SDK's own aapt2, d8, zipalign and apksigner. No Gradle. |
| `tools/android/try.py`, `taps.txt` | The check on GitHub: an emulator starts it several times, picks an empty database, types, turns the phone and takes screenshots. They're in the run's `screenshots` artifact and, small, in the log. |
| `tools/android/empty.sql` | The tables without any game data, for that check. |

- `fallout_2d20 --phone` shows the phone version on a computer, in a phone-sized
  window. It uses the computer's own settings and database.
- Java never waits for Rust or the other way round: Java leaves notes in
  `INBOX` and wakes the app, and `feed` gives them to egui at the start of a
  frame. File pickers answer later for that reason (`files::ask_file`, then
  `files::picked` every frame).
- Panics go to `crash.txt` in the app's folder and to logcat
  (`adb logcat -s fallout_2d20`).
- The application id is `io.github.jwmasekre.fallout2d20`. Changing it makes
  Android treat the app as another one.
- The version code comes from the crate's version: 7.0.0 is 70000.

## Pages on a phone

- `layout::narrow(ui)`: under 640 layout pixels, one thing at a time. The
  sheet's body locations become full-width rows, tables lose columns that are
  repeated elsewhere, creation's tabs become a dropdown. Held sideways, a
  phone gets the computer's layout.
- `scale::scale_spacing` makes buttons taller on a phone, a tap counts for the
  nearest button within 14 pixels, and dragging over text scrolls.
- Hover texts show while holding a finger on the thing.
- A dropdown doesn't wrap by itself in a wrapped row: `widgets::wrap_combo`.
- Windows open at `layout::window_width`, dialogs' boxes at `dialog_width`.
- The back gesture is Escape: it closes what's on top, then goes back a page
  (`App::phone_back`, `Creation::back`). Windows with unsaved work ignore it.

## From a real phone (7.3.1)

What the emulator can't show, because its graphics have full precision and nobody flicks its pages:

- **Letters with slivers of their neighbors.** egui's shader asked for 16-bit precision, which a phone's graphics chip takes literally. `vendor/egui_glow` is egui's painter with that one word changed; its README says when it can go. It can be seen on a computer by rounding `v_tc` in the fragment shader to 11 significant bits.
- **Pages that stopped dead.** `platform::keep_momentum` holds back "the pointer is gone" for a frame, since egui forgets the finger's speed at that. A tap that stops a rolling sheet doesn't press what's under it.
- **Off the right edge.** `layout::narrow` takes 960 layout pixels on a phone, where buttons are bigger (640 on a computer).

## A font of your own (7.3.3)

Settings, font, "choose a font...": the app checks the file and keeps its own copy in `fonts/`, one at a time. egui panics over a file that isn't a font, so `font::usable` looks at it first, on a computer too.
