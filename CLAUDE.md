# CLAUDE.md

This repository is ChordSlop as a CLAP note effect, written in Rust with nice-plug and egui. It
is a port of the Renoise tool in https://github.com/dac514/chordslop, which is checked out next
to this repo at `../chordslop`.

`README.md` has the build commands, the layout of the repo, the golden tests and the release
steps. Each module in `core/` and `plugin/` starts with a comment that says what it does. This
file holds only what they do not say.

## Workflow

- Before a commit, run the three checks that CI runs: `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
- After a change to the window, run `cargo test -p chordslop --test render -- --ignored`. Then
  read the PNG files in `target/ui/`.
- Claude cannot drive a host. Ask the user to test what only a host shows: note output,
  recording, automation, project load and the real window. Do not report such a change as
  working before the user confirms it.
- Pushing a tag `vX.Y.Z` publishes a release. Ask the user before you push one.

## Rules

- The Lua tool is the reference for `core/`. When a golden test fails, fix the Rust code. Do not
  rebuild the JSON to make the test pass.
- Never edit `core/tests/golden/*.json` or `core/src/presets/factory.rs` by hand. The README
  gives the commands that rebuild them.
- `process()` never allocates, locks or reads files. `Shared::publish` allocates, so it stays off
  the audio thread. Every `GuiMsg` variant stays `Copy`.
- Saved projects depend on each parameter and enum variant `#[id]`, on `CLAP_ID`, and on the
  serde names of the `Session` fields. The user preset file depends on the serde names in
  `core/src/presets/user.rs`. Never change these names without a migration. A new `Session` field
  needs a default, so older projects still load.
- The window draws only when something changes. `process()` wakes it through the repaint notifier.
  Do not add a repaint that runs all the time.
- `widgets::framed` draws each box through `paint::cached`, which keeps its triangles until its key
  changes. The key must hold everything that the drawing reads. Text stays outside. When you cache
  another part, add a state to `plugin/tests/cache.rs` that changes it.
- Measure before and after a change to the drawing code, with the program in the README under "CPU
  load". A cache for the circle and the keyboard was tried, and it saved nothing: egui copies the
  kept triangles about as fast as it makes such simple shapes.
- The core stores Renoise note values, where 48 is C-4. The window names notes as MorningDAW
  does, where MIDI note 60 is C4. Use `note_label` and `octave_label` for any note or octave
  shown to the user.

## Facts that the code does not show

- A debug build aborts the process when `process()` allocates, and that stops the host too. A
  release build does not check. `cargo xtask bundle chordslop` without `--release` makes a debug
  bundle, which finds an allocation that the tests miss.
- On Linux, baseview takes the scale of the window from `Xft.dpi`, but the host asks for the size
  before the window opens. `window_size::ChordSlopWindow` reads `Xft.dpi` too and reports the size
  at that scale. Without it, a host on a desktop at 200% cuts off most of the window. To test a
  scale without a change to the desktop, start the host with `XENVIRONMENT` set to a file that
  holds the line `Xft.dpi: 192`.
- On Windows, MorningDAW shows the window 3 rows shorter than asked, so a one-pixel line can
  vanish. The Windows display stack drops the rows after the plugin draws. A second resize of
  the window did not help. The problem is reported upstream as RustAudio/baseview#385.
