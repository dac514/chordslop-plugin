# ChordSlop plugin

ChordSlop as a CLAP **note effect**, written in Rust with
[nice-plug](https://codeberg.org/RustAudio/nice-plug). The original is a Renoise tool:
https://github.com/dac514/chordslop.

A note effect has note input, note output and no audio. It sits in the device chain *before*
the instrument. It turns one pad note into a full voiced chord and sends the chord to the
instrument.

## Status

- **Phase 0, spike: done.** The CLAP loads in MorningDAW as a note effect, and chords record on a
  second track.
- **Phase 1, core port: done.** `core/` holds the music logic of the Lua tool in Rust.
- **Phase 2, engine: done.** The 16 pads play their voiced chords, and the session is saved with
  the project.
- **Phase 3, window: in test.** The window is laid out like the Renoise dialog: the circle of
  fifths, the pads, the pad editor with its keyboard, the voicing, presets with your own saved
  ones, and the MIDI mapping.

## Layout

| path | what it is |
|---|---|
| `core/` | `chordslop-core`: the music logic, with no plugin code. One module per pure Lua module of the tool: `theory`, `pads`, `voicing`, `presets`, `circle`, `keyboard`, `colors`, `input` |
| `core/src/presets/factory.rs` | the factory presets, generated from the Lua tool by `tools/gen_presets.lua` |
| `core/tests/golden_*.rs` | compare `core/` with the Lua tool, using `core/tests/golden/*.json` |
| `core/src/session.rs` | the saved state, and the rules for key, mode, preset and fit changes |
| `plugin/src/engine.rs` | the audio thread: pads to chords, held notes |
| `plugin/src/view/` | the window, drawn with egui: layout, circle, keyboard, Renoise-style widgets and theme |
| `plugin/src/editor.rs` | connects the window to the plugin: session edits, sounds, user preset file |
| `plugin/tests/render.rs` | draws the window offscreen into `target/ui/*.png` |
| `plugin/assets/fonts/` | Noto Sans, under the SIL Open Font License (`OFL.txt`) |
| `plugin/` | the CLAP plugin (nice-plug and egui) |
| `tools/golden/` | Lua scripts that build the golden JSON from the Lua tool |
| `xtask/` | `cargo xtask bundle`, the nice-plug bundler |

The core keeps the Lua numbering. Chord types are 1-based and 0 is an empty pad. Modes are 1 to
7. Notes are Renoise note values 0 to 119, which are also MIDI note numbers. The window names
them as MorningDAW does, where MIDI note 60 is C4.

### Looking at the window without a host

`cargo test -p chordslop --test render -- --ignored` draws the window offscreen and saves PNG
files in `target/ui/`. It needs a GPU adapter or a software Vulkan driver.

### Golden tests

The golden tests run the same cases through the Lua tool and through `core/`, and compare the
results. Some cases are compared one by one. Others are compared as one checksum, which covers
every pad that can exist without storing all of them. CI needs no Lua, because the JSON is
committed.

When the Lua tool changes, rebuild the JSON and the preset table. LuaJIT and a checkout of
https://github.com/dac514/chordslop next to this repo are needed (or set `CHORDSLOP_LUA` to the
`.xrnx` folder):

```sh
./tools/golden/regen.sh
luajit tools/gen_presets.lua ../chordslop/com.dac514.ChordSlop.xrnx > core/src/presets/factory.rs
cargo fmt && cargo test
```

## Build

Rust 1.95 or newer is needed. `rust-toolchain.toml` pins it, so rustup installs it on the first
build.

```sh
cargo test
cargo xtask bundle chordslop --release
```

The bundle is `target/bundled/chordslop.clap`. On Linux, install it in `~/.clap/`:

```sh
mkdir -p ~/.clap
cp target/bundled/chordslop.clap ~/.clap/.chordslop.clap.new
mv -f ~/.clap/.chordslop.clap.new ~/.clap/chordslop.clap
```

The copy and the move replace the file in one step, so a running host never reads half a file.

The plugin is CLAP only. VST3 has no note-effect category, so a host can only load a VST3
build as an instrument.

## Use it in MorningDAW

1. On an instrument track (Track 1), add ChordSlop in front of the instrument: use the *+* in
   front of the instrument, then *Note effects (MIDI)*.
2. Click a pad in the ChordSlop window, or play a controller pad. You hear its chord.

Sixteen notes play the pads: from the *Low note* (36 by default, pad 1 of an MPK mini) up 15
semitones. Each pad shows its note. Every other note passes through unchanged, as a single note.
*Learn* sets the low note from the next note you play. *Pad layout* sets how the 16 notes land on
the grid.

The key, the mode, the pads and the MIDI mapping are saved with the project. Five settings are
host parameters, so they show in MorningDAW's device lane and can be automated: *Voicing*, *Key*,
*Mode*, *Preset* (the factory presets) and *Transpose pads with key*. A key change there moves the
pads as in the window, and a mode change rebuilds an unedited preset. A preset with its own mode
switches the mode; while the window is closed, the *Mode* knob shows the old mode until the
window opens. Your own presets (*Save*) are stored in one file,
shared by every project: `user-presets.json` in the `ChordSlop` folder of your configuration
folder (`~/.config` on Linux).

### Record the chords

A track records what reaches its input, never what its own devices make of it. There are two
ways to record.

**Full chords, on two tracks.** The clip holds every note of each chord.

1. Track 1 holds only ChordSlop, with no instrument after it.
2. Track 2 holds the instrument. Select Track 2 and press `I` to open the Inspector. Click
   *MIDI Input*, and under *Track 1* choose **ChordSlop**. The field reads
   *Track: Track 1 > ChordSlop*.
3. Arm **both** tracks, then press Record. Track 1 must be armed: your controller only reaches an
   armed track, and Track 2 listens only to Track 1. Monitoring Track 1 without arming it does
   not work.
4. Play. Track 2 records the chords. Track 1 records the pad notes too: delete that clip
   afterwards, or keep it as a sketch.

**Pad notes, on one track.** Put ChordSlop in front of the instrument on one track, arm it and
record. The clip holds one note per pad press, and ChordSlop turns each one into its chord on
playback. The clip then depends on ChordSlop: change the key, the preset or a pad, and the
playback changes too.
