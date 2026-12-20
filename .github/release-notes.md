ChordSlop plays a full chord with one press. It gives you 16 chord pads and a circle of fifths, as a CLAP note effect for your DAW.

## Install

Download the zip for your system. Each zip holds `chordslop.clap`. Copy it to the CLAP folder of your system, then rescan the plugins in your DAW.

| system | zip | CLAP folder |
|---|---|---|
| Linux | `linux-x86_64` | `~/.clap/` |
| Windows | `windows-x86_64` | `C:\Program Files\Common Files\CLAP\`, or `%LOCALAPPDATA%\Programs\Common\CLAP\` for your user only |
| macOS | `macos-universal` | `~/Library/Audio/Plug-Ins/CLAP/` |

The plugin is CLAP only. VST3 has no note-effect category, so a VST3 build could only load as an instrument.

## macOS: one extra step

The plugin has no signature from an Apple developer certificate, so macOS blocks it after a download. Copy the plugin to its folder, then run this line in Terminal:

```sh
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/CLAP/chordslop.clap
```

Then rescan the plugins in your DAW. The [README](https://github.com/dac514/chordslop-plugin#macos-one-extra-step) explains each step in full.

`SHA256SUMS.txt` holds the SHA-256 sum of each zip.
