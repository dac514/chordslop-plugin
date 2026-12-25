# ChordSlop plugin

Play a full chord with one press. ChordSlop gives you 16 chord pads and a circle of fifths that
shows which chords fit your key. Each chord plays with a bass note and an open voicing, like a
keyboard player would play it.

This is ChordSlop as a **CLAP note effect**, for Linux, Windows and macOS. It started as a tool for
Renoise: https://github.com/dac514/chordslop. The plugin is written in Rust with
[nice-plug](https://codeberg.org/RustAudio/nice-plug).

![The ChordSlop window](docs/images/window.png)

## What it does

A note effect has note input, note output and no audio. It sits in the device chain *before* an
instrument. ChordSlop turns each pad note into a full voiced chord and sends the chord to the
instrument.

- **The circle** shows how far each chord is from your key. Green chords are the seven chords of
  the key. Blue chords are one step outside it. Gray chords are far from it. Click a chord to hear
  it, or switch to *Assign to pad* to put it on the selected pad.
- **The pads** take their colour from the circle. Under each pad, you see its roman numeral and the
  controller note that plays it.
- **The pad editor** sets the root, chord type, bass, inversion and octave of the selected pad. The
  keyboard under it shows the notes, with the bass in amber.
- **Voicing** sets how all pads spread their notes: *Close*, *Open* (the default) or *Wide*.
- **Presets**: 33 factory presets, from pop and jazz to film music and the church modes. They are
  written as scale degrees, so they follow the key. *Save* stores your own.
- **Fit pads to key** moves all pads together to where the most of them are in the key.

![ChordSlop in MorningDAW, with its parameters in the device lane](docs/images/morningdaw.png)

## Install

Download the zip for your system from the
[releases](https://github.com/dac514/chordslop-plugin/releases). It holds `chordslop.clap`. Put it
in the CLAP folder of your system, then rescan the plugins in your DAW.

| system | CLAP folder |
|---|---|
| Linux | `~/.clap/` |
| Windows | `C:\Program Files\Common Files\CLAP\`, or `%LOCALAPPDATA%\Programs\Common\CLAP\` for your user only |
| macOS | `~/Library/Audio/Plug-Ins/CLAP/` |

The plugin is CLAP only. VST3 has no note-effect category, so a VST3 build could only load as an
instrument.

### macOS: one extra step

On a Mac, the plugin loads only after one command in Terminal. This step is needed once, after
each download.

**Why.** macOS marks every file that comes from the internet. It then refuses to load a marked
plugin unless Apple has checked it, and Apple checks only software from developers who pay for
an Apple developer account. This free plugin is not checked, so macOS blocks it. Your DAW then
says that the plugin failed to load, or it leaves the plugin out of its list. The command below
removes the mark from this one plugin. It changes nothing else on your Mac.

**What to do.**

1. Unzip the download. On a Mac, `chordslop.clap` looks like a single file, but it is a folder.
2. In Finder, choose *Go > Go to Folder*, type `~/Library/Audio/Plug-Ins/CLAP/` and press Return.
   If the folder does not exist, create it.
3. Drag `chordslop.clap` into that folder.
4. Open *Terminal* (in *Applications > Utilities*). Copy the line below, paste it into Terminal and
   press Return:

   ```sh
   xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/CLAP/chordslop.clap
   ```

   Terminal prints nothing when the command works.
5. Start your DAW, or rescan its plugins.

If you install a newer version later, repeat steps 3 to 5. The macOS build runs on Apple Silicon
and Intel Macs. Nobody has tested it on a Mac yet, so please report how it goes.

## Use it in MorningDAW

ChordSlop is tested in [MorningDAW](https://edu.morningdewmedia.com/product/morningdaw) on Linux and
Windows. It should work in any host that loads CLAP note effects.

1. On an instrument track (Track 1), add ChordSlop in front of the instrument: use the *+* in
   front of the instrument, then *Note effects (MIDI)*.
2. Click a pad in the ChordSlop window, or play a controller pad. You hear its chord.

Sixteen notes play the pads: from the *Low note* (C2, note 36, by default: pad 1 of an AKAI MPK
mini) up 15 semitones. Every other note passes through unchanged, as a single note. *Learn* sets
the low note from the next note you play. The layout menu sets how the 16 notes land on the grid.

The key, the mode, the pads and the MIDI mapping are saved with the project. Seven settings are
host parameters, so they show in the device lane and can be automated: *Voicing*, *Key*, *Mode*,
*Preset* (the factory presets), *Transpose pads with key*, *Velocity* and *Velocity
sensitivity*. A key change there moves the pads as
in the window, and a mode change rebuilds an unedited preset. A preset with its own mode switches
the mode. While the window is closed, the *Mode* knob shows the old mode until the window opens.

**Velocity.** Every note of a chord plays at the velocity you played the pad with. *Velocity
sensitivity* sets how much of your playing goes through: at 100% (the default) all of it, at 0%
none, and every chord plays at the *Velocity* level (100 by default). Clicks in the window always
play at the *Velocity* level. The status line shows the velocity of each note that arrives and of
the chord that goes out. A chord of five notes sounds louder than one note at the same velocity.
The *Mix* knob that MorningDAW shows on the device is the host's own dry/wet control for audio. It
does nothing for a note effect, and a plugin cannot use it.

Your own presets are stored in one file, shared by every project: `ChordSlop/user-presets.json` in
your configuration folder (`~/.config` on Linux, `%APPDATA%` on Windows,
`~/Library/Application Support` on macOS).

### Record the chords

A track records what reaches its input, never what its own devices make of it. There are two ways
to record.

**Full chords, on two tracks.** The clip holds every note of each chord.

1. Track 1 holds only ChordSlop, with no instrument after it.
2. Track 2 holds the instrument. Select Track 2 and press `I` to open the Inspector. Click
   *MIDI Input*, and under *Track 1* choose **ChordSlop**. The field reads
   *Track: Track 1 > ChordSlop*.
3. Arm **both** tracks, then press Record. Track 1 must be armed: your controller only reaches an
   armed track, and Track 2 listens only to Track 1. Monitoring Track 1 without arming it does not
   work.
4. Play. Track 2 records the chords. Track 1 records the pad notes too: delete that clip
   afterwards, or keep it as a sketch.

**Pad notes, on one track.** Put ChordSlop in front of the instrument on one track, arm it and
record. The clip holds one note per pad press, and ChordSlop turns each one into its chord on
playback. The clip then depends on ChordSlop: change the key, the preset or a pad, and the
playback changes too.

## Build

Rust 1.95 or newer is needed. `rust-toolchain.toml` pins it, so rustup installs it on the first
build. On Linux, the window needs the X11 and OpenGL development packages (see
`.github/workflows/ci.yml` for the list on Debian and Ubuntu).

```sh
cargo test
cargo xtask bundle chordslop --release
```

The bundle is `target/bundled/chordslop.clap`. On macOS, `cargo xtask bundle-universal chordslop
--release` builds one bundle for both kinds of Mac.

To install a new build on Linux while a host runs, copy it next to the old one, then move it over
the old one. The move replaces the file in one step, so the host never reads half a file:

```sh
mkdir -p ~/.clap
cp target/bundled/chordslop.clap ~/.clap/.chordslop.clap.new
mv -f ~/.clap/.chordslop.clap.new ~/.clap/chordslop.clap
```

### Layout

| path | what it is |
|---|---|
| `core/` | `chordslop-core`: the music logic, with no plugin code. One module per pure Lua module of the Renoise tool: `theory`, `pads`, `voicing`, `presets`, `circle`, `keyboard`, `colors`, `input` |
| `core/src/session.rs` | the saved state, and the rules for key, mode, preset and fit changes |
| `core/src/presets/factory.rs` | the factory presets, generated from the Lua tool by `tools/gen_presets.lua` |
| `core/tests/golden_*.rs` | compare `core/` with the Lua tool, using `core/tests/golden/*.json` |
| `plugin/` | the CLAP plugin |
| `plugin/src/engine.rs` | the audio thread: pads to chords, held notes |
| `plugin/src/sync.rs` | applies host parameter changes to the session |
| `plugin/src/view/` | the window, drawn with egui: layout, circle, keyboard, widgets and theme |
| `plugin/src/editor.rs` | connects the window to the plugin |
| `plugin/src/window_size.rs` | reports the window size to the host at the scale of a Linux desktop |
| `plugin/tests/render.rs` | draws the window offscreen into `target/ui/*.png` |
| `plugin/tests/cache.rs` | checks that the window never shows an old picture from its cache |
| `plugin/examples/window_cpu.rs` | measures the CPU load of one frame of the window |
| `plugin/assets/fonts/` | Noto Sans, under the SIL Open Font License (`OFL.txt`) |
| `tools/golden/` | Lua scripts that build the golden JSON from the Lua tool |
| `xtask/` | `cargo xtask bundle`, the nice-plug bundler |

The core keeps the numbering of the Lua tool. Chord types are 1-based, and 0 is an empty pad.
Modes are 1 to 7. Notes are MIDI note numbers. The window names them as MorningDAW does, where
note 60 is C4.

### Looking at the window without a host

`cargo test -p chordslop --test render -- --ignored` draws the window offscreen and saves PNG
files in `target/ui/`. It needs a GPU adapter or a software Vulkan driver.

### CPU load

The window draws only when something changes: a note, a parameter, the mouse or a turn of the
circle. This program measures what one frame costs, without a host:

```sh
cargo run --release -p chordslop --example window_cpu
```

A frame takes about 0.3 ms. That is about 1% of one core at 30 frames a second. The work of the
graphics driver comes on top, and only a host shows it. In MorningDAW on Linux, the open window
took this share of one core:

| state | load |
|---|---|
| nothing plays | 0.1% |
| a clip plays chords | 0.5% |
| the mouse moves over the pads | 5% |

### Golden tests

The golden tests run the same cases through the Lua tool and through `core/`, and compare the
results. Some cases are compared one by one. Others are compared as one checksum, which covers
every pad that can exist without storing all of them. CI needs no Lua, because the JSON is
committed.

When the Lua tool changes, rebuild the JSON and the preset table. This needs LuaJIT and a checkout
of https://github.com/dac514/chordslop next to this repo (or set `CHORDSLOP_LUA` to the `.xrnx`
folder):

```sh
./tools/golden/regen.sh
luajit tools/gen_presets.lua ../chordslop/com.dac514.ChordSlop.xrnx > core/src/presets/factory.rs
cargo fmt && cargo test
```

### Releases

Push a tag `vX.Y.Z` that matches the version in `plugin/Cargo.toml`. The release workflow builds
the Linux, Windows and macOS bundles. It attaches them and a file of their SHA-256 sums to a
GitHub release. The text at the top of each release comes from `.github/release-notes.md`.

## License

MIT, see `LICENSE`. The bundled Noto Sans fonts are under the SIL Open Font License 1.1, see
`plugin/assets/fonts/OFL.txt`.
