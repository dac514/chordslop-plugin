# ChordSlop plugin

ChordSlop as a CLAP **note effect**, written in Rust with
[nice-plug](https://codeberg.org/RustAudio/nice-plug). The original is a Renoise tool:
https://github.com/dac514/chordslop.

A note effect has note input, note output and no audio. It sits in the device chain *before*
the instrument. It turns one pad note into a full voiced chord and sends the chord to the
instrument.

## Status

- **Phase 0, spike: done.** The CLAP loads in MorningDAW as a note effect, and chords record on a
  second track. Each incoming note still plays a major triad, and the window has one test button.
- **Phase 1, core port: done.** `core/` holds the music logic of the Lua tool in Rust.
- **Next: Phase 2.** The plugin plays the real pads through `core/`.

## Layout

| path | what it is |
|---|---|
| `core/` | `chordslop-core`: the music logic, with no plugin code. One module per pure Lua module of the tool: `theory`, `pads`, `voicing`, `presets`, `circle`, `keyboard`, `colors`, `input` |
| `core/src/presets/factory.rs` | the factory presets, generated from the Lua tool by `tools/gen_presets.lua` |
| `core/tests/golden_*.rs` | compare `core/` with the Lua tool, using `core/tests/golden/*.json` |
| `plugin/` | the CLAP plugin (nice-plug and egui) |
| `tools/golden/` | Lua scripts that build the golden JSON from the Lua tool |
| `xtask/` | `cargo xtask bundle`, the nice-plug bundler |

The core keeps the Lua numbering. Chord types are 1-based and 0 is an empty pad. Modes are 1 to
7. Notes are Renoise note values 0 to 119, where 48 is C-4. The plugin maps them to MIDI.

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
2. Play your keyboard, or hold a button in the ChordSlop window. You hear chords.

### Record the chords

A track records what reaches its input, never what its own devices make of it. Track 1 records
only the keys you play. To record the chords, record them on a second track:

1. Add a second instrument track (Track 2), and load an instrument on it.
2. Select Track 2 and press `I` to open the Inspector.
3. Click *MIDI Input*. Under *Track 1*, choose **ChordSlop**, the point after ChordSlop. The field
   reads *Track: Track 1 > ChordSlop*.
4. Arm Track 2 with the record button on its header, then press Record.
5. Play the keyboard, or press the buttons in the ChordSlop window. Track 2's clip holds every
   note of each chord.

Track 2 has no ChordSlop, so its clip plays back the chords as recorded. While Track 2 is
routed, it listens only to Track 1, not to your keyboard.

The window counts notes. *Notes in* goes up by 1 for each key you play. *Notes out* goes up by 3
for each chord. *Refused* counts events that the host would not take, so it should stay at 0.
