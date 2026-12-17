//! ChordSlop's music logic, with no plugin or host code.
//!
//! Each module is a port of the pure Lua module of the same name in the Renoise tool
//! (https://github.com/dac514/chordslop, `com.dac514.ChordSlop.xrnx/src/`). The numbering is kept
//! the same as in Lua, so saved state and the golden tests line up:
//!
//! - chord type indices are 1-based, and 0 means an empty pad;
//! - modes are 1 (Ionian) to 7 (Locrian), and scale degrees are 1 to 7;
//! - notes are Renoise note values 0 to 119, where 48 is C-4. The plugin maps them to MIDI.

pub mod circle;
pub mod colors;
pub mod input;
pub mod keyboard;
pub mod pads;
pub mod presets;
pub mod session;
pub mod theory;
pub mod voicing;
