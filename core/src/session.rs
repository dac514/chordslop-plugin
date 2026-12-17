//! The state of one ChordSlop instance, and the rules that change it. Port of the pad, key, mode
//! and preset logic in `src/ui.lua`, kept pure so it can be tested.
//!
//! The plugin saves a `Session` with the project. User presets are not part of it: they are
//! shared by every project.

use crate::input::Layout;
use crate::pads::{self, COUNT, Pad};
use crate::presets::{self, Preset};
use crate::theory;
use serde::{Deserialize, Serialize};

/// Lowest controller note of the pads by default: C1, pad 1 of bank A on an AKAI MPK mini.
pub const DEFAULT_LOW_NOTE: i32 = 36;
/// The highest low note: the 16 pads must end at MIDI note 127.
pub const MAX_LOW_NOTE: i32 = 127 - COUNT as i32 + 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    /// Always `COUNT` pads after [`Session::normalize`].
    pub pads: Vec<Pad>,
    /// Pitch class of the key, 0 to 11.
    pub key: i32,
    /// 1 (Ionian) to 7 (Locrian).
    pub mode: usize,
    /// The preset the pads came from, if any.
    pub preset_name: Option<String>,
    /// The pads differ from that preset.
    pub dirty: bool,
    /// A key change moves the pads with it.
    pub transpose_pads: bool,
    /// How the 16 controller notes land on the grid.
    pub layout: Layout,
    /// The controller note of the first pad in the layout.
    pub low_note: i32,
    /// Turn the circle smoothly when the key or mode changes.
    pub animate: bool,
}

impl Default for Session {
    /// The default preset in C Ionian, as on a first start of the Renoise tool.
    fn default() -> Self {
        let mut s = Session {
            pads: Vec::new(),
            key: 0,
            mode: theory::MODE_IONIAN,
            preset_name: None,
            dirty: false,
            transpose_pads: true,
            layout: Layout::default(),
            low_note: DEFAULT_LOW_NOTE,
            animate: true,
        };
        s.load_preset(presets::default());
        s
    }
}

/// The result of [`Session::fit_pads`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fitted {
    /// Semitones the pads moved, -5 to 6.
    pub delta: i32,
    pub in_key: usize,
    pub total: usize,
}

impl Session {
    /// Repair a session loaded from a project: out-of-range values fall back to defaults, and an
    /// empty grid gets the default preset. Call it on every loaded session.
    pub fn normalize(&mut self) {
        self.pads = (0..COUNT)
            .map(|i| {
                let p = self.pads.get(i).copied().unwrap_or_default();
                Pad::normalize(
                    p.root as i64,
                    p.type_index as i64,
                    p.inversion as i64,
                    p.octave as i64,
                    p.bass as i64,
                )
            })
            .collect();
        self.key = theory::pc(self.key);
        if !(1..=7).contains(&self.mode) {
            self.mode = theory::MODE_IONIAN;
        }
        if !(0..=MAX_LOW_NOTE).contains(&self.low_note) {
            self.low_note = DEFAULT_LOW_NOTE;
        }
        if pads::all_empty(&self.pads) {
            self.load_preset(presets::default());
        }
    }

    /// Change the key. With `transpose_pads`, the pads move by [`pads::key_delta`], the same move
    /// for every route to this key.
    pub fn set_key(&mut self, new_key: i32, origin: Option<&Preset>) {
        let new_key = theory::pc(new_key);
        if new_key == self.key {
            return;
        }
        if self.transpose_pads {
            self.pads = pads::transpose(&self.pads, pads::key_delta(self.key, new_key));
        }
        self.key = new_key;
        // Pads left where they were are no longer the preset in this key.
        self.update_dirty(origin);
    }

    /// Change the mode. An unedited preset is rendered again in the new mode.
    pub fn change_mode(&mut self, new_mode: usize, origin: Option<&Preset>) {
        if new_mode == self.mode || !(1..=7).contains(&new_mode) {
            return;
        }
        if let Some(preset) = origin.filter(|_| !self.dirty) {
            self.pads = presets::remode(
                preset,
                &self.pads,
                self.key,
                self.mode,
                new_mode,
                pads::DEFAULT_OCTAVE,
            );
        }
        self.mode = new_mode;
        self.update_dirty(origin);
    }

    /// Load a preset: its own mode, if it has one, then its pads in the current key.
    pub fn load_preset(&mut self, preset: &Preset) {
        if let Some(m) = preset.mode {
            self.mode = m;
        }
        self.pads = presets::render(preset, self.key, self.mode, pads::DEFAULT_OCTAVE);
        self.preset_name = Some(preset.name.to_string());
        self.dirty = false;
    }

    /// Replace one pad (an edit in the window).
    pub fn set_pad(&mut self, index: usize, pad: Pad, origin: Option<&Preset>) {
        if let Some(slot) = self.pads.get_mut(index) {
            *slot = pad;
            self.update_dirty(origin);
        }
    }

    /// Move all pads together to where the most of them are in key. A key change never does
    /// this by itself: it cannot tell a pad that left the key by accident from a chord chosen
    /// from outside the key. Returns `None` when no move is better.
    pub fn fit_pads(&mut self, origin: Option<&Preset>) -> Option<Fitted> {
        let (delta, _) = pads::best_fit(&self.pads, self.key, self.mode);
        if delta == 0 {
            return None;
        }
        self.pads = pads::transpose(&self.pads, delta);
        self.update_dirty(origin);
        let (in_key, total) = pads::fit(&self.pads, self.key, self.mode);
        Some(Fitted { delta, in_key, total })
    }

    /// Mark the pads as edited when they differ from their preset in this key and mode.
    /// `origin` is the preset named by `preset_name`, looked up by the caller.
    pub fn update_dirty(&mut self, origin: Option<&Preset>) {
        if self.preset_name.is_none() {
            return;
        }
        self.dirty = !origin.is_some_and(|p| presets::matches(p, &self.pads, self.key, self.mode));
    }

    /// The pad (0-based) that a controller note plays, if any.
    pub fn pad_for_note(&self, note: i32) -> Option<usize> {
        crate::input::midi_pad(note, self.low_note, self.layout).map(|p| p - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::find;
    use crate::theory::MODE_AEOLIAN;

    fn origin(s: &Session) -> Option<&'static Preset> {
        s.preset_name.as_deref().and_then(find)
    }

    #[test]
    fn default_is_the_default_preset_in_c() {
        let s = Session::default();
        assert_eq!(s.pads, presets::render(presets::default(), 0, 1, 4));
        assert_eq!(s.preset_name.as_deref(), Some(presets::DEFAULT_NAME));
        assert!(!s.dirty);
        assert_eq!((s.low_note, s.layout), (36, Layout::Banks));
    }

    #[test]
    fn key_change_moves_pads_and_keeps_the_preset() {
        let mut s = Session::default();
        let o = origin(&s);
        s.set_key(9, o);
        assert_eq!(s.pads, presets::render(presets::default(), 9, 1, 4));
        assert!(!s.dirty);
        s.transpose_pads = false;
        s.set_key(2, o);
        assert_eq!(s.pads, presets::render(presets::default(), 9, 1, 4), "pads stay");
        assert!(s.dirty, "pads left in A are not the preset in D");
    }

    #[test]
    fn mode_change_rebuilds_an_unedited_preset() {
        let mut s = Session::default();
        s.change_mode(MODE_AEOLIAN, origin(&s));
        assert_eq!(s.pads, presets::render(presets::default(), 0, MODE_AEOLIAN, 4));
        assert!(!s.dirty);
        let mut edited = Session::default();
        let mut pad = edited.pads[0];
        pad.octave += 1;
        let o = origin(&edited);
        edited.set_pad(0, pad, o);
        assert!(edited.dirty);
        let before = edited.pads.clone();
        edited.change_mode(MODE_AEOLIAN, o);
        assert_eq!(edited.pads, before, "an edited grid keeps its chords");
    }

    #[test]
    fn preset_with_a_mode_switches_mode() {
        let mut s = Session::default();
        let minor = presets::FACTORY.iter().find(|p| p.name.contains("Minor")).unwrap();
        s.load_preset(minor);
        assert_eq!(s.mode, MODE_AEOLIAN);
        assert_eq!(s.preset_name.as_deref(), Some(minor.name.as_ref()));
    }

    #[test]
    fn fit_pads_moves_into_the_key() {
        let mut s = Session { transpose_pads: false, ..Session::default() };
        let o = origin(&s);
        s.set_key(9, o);
        let fitted = s.fit_pads(o).unwrap();
        assert_eq!(fitted, Fitted { delta: -3, in_key: 7 + 7, total: 14 });
        assert!(s.fit_pads(o).is_none());
    }

    #[test]
    fn normalize_repairs_loaded_state() {
        let mut s = Session {
            pads: vec![Pad { root: 40, type_index: 99, inversion: 0, octave: 4, bass: -1 }],
            key: 14,
            mode: 0,
            low_note: 300,
            ..Session::default()
        };
        s.normalize();
        assert_eq!(s.pads.len(), COUNT);
        assert_eq!((s.key, s.mode, s.low_note), (2, 1, 36));
        assert!(!pads::all_empty(&s.pads), "an empty grid gets the default preset");
        let json = r#"{"key": 5}"#;
        let mut loaded: Session = serde_json::from_str(json).unwrap();
        loaded.normalize();
        assert_eq!(loaded.key, 5);
        assert_eq!(loaded.pads.len(), COUNT);
    }

    #[test]
    fn pads_for_notes() {
        let s = Session::default();
        assert_eq!(s.pad_for_note(36), Some(4), "MPK bank A pad 1 is the second row");
        assert_eq!(s.pad_for_note(40), Some(0));
        assert_eq!(s.pad_for_note(52), None);
    }
}
