//! The audio-thread side: pads to chords, held notes, and which pads sound. No plugin types, so
//! it can be tested on its own. Nothing here allocates.

use crate::held::{Chord, Held, NO_PAD, Out, Trigger};
use chordslop_core::input::{Layout, midi_pad};
use chordslop_core::pads::COUNT;
use chordslop_core::session::Session;
use chordslop_core::voicing::Style;

/// Every pad's chord in every voicing, plus the controller mapping. The window builds it off the
/// audio thread whenever the session changes, so `process()` only looks chords up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChordTable {
    chords: [[Chord; COUNT]; 3],
    layout: Layout,
    low_note: i32,
}

impl ChordTable {
    pub fn new(session: &Session) -> Self {
        let mut chords = [[Chord::default(); COUNT]; 3];
        for (s, style) in Style::ALL.iter().enumerate() {
            for (i, pad) in session.pads.iter().take(COUNT).enumerate() {
                // Core note values are MIDI note numbers: Renoise sends C-4 (48) as MIDI note 48.
                chords[s][i] = Chord::from_notes(&pad.notes(*style));
            }
        }
        ChordTable { chords, layout: session.layout, low_note: session.low_note }
    }

    pub fn chord(&self, style: Style, pad: usize) -> Chord {
        self.chords[style as usize - 1][pad]
    }

    /// The pad (0-based) a controller note plays.
    pub fn pad_for_note(&self, note: u8) -> Option<usize> {
        midi_pad(note as i32, self.low_note, self.layout).map(|p| p - 1)
    }
}

impl Default for ChordTable {
    fn default() -> Self {
        ChordTable::new(&Session::default())
    }
}

#[derive(Default)]
pub struct Engine {
    held: Box<Held>,
    /// How many triggers hold each pad.
    holds: [u8; COUNT],
}

impl Engine {
    fn hold(&mut self, pad: u8) {
        if let Some(h) = self.holds.get_mut(pad as usize) {
            *h = h.saturating_add(1);
        }
    }

    fn unhold(&mut self, pad: Option<u8>) {
        if let Some(h) = pad.and_then(|p| self.holds.get_mut(p as usize)) {
            *h = h.saturating_sub(1);
        }
    }

    /// A note-on from the host. Returns `false` when the note is not a pad, so the caller passes
    /// it through unchanged.
    pub fn note_on(
        &mut self,
        table: &ChordTable,
        style: Style,
        channel: u8,
        key: u8,
        emit: impl FnMut(Out),
    ) -> bool {
        let Some(pad) = table.pad_for_note(key) else {
            return false;
        };
        let trigger = Trigger::Note { channel, key };
        let mut emit = emit;
        let old = self.held.release(trigger, &mut emit);
        self.unhold(old);
        self.held.press(trigger, channel, table.chord(style, pad), pad as u8, emit);
        self.hold(pad as u8);
        true
    }

    /// A note-off from the host. Returns `false` when no chord was held for it, so the caller
    /// passes it through unchanged.
    pub fn note_off(&mut self, channel: u8, key: u8, emit: impl FnMut(Out)) -> bool {
        let pad = self.held.release(Trigger::Note { channel, key }, emit);
        self.unhold(pad);
        pad.is_some()
    }

    /// Stop every chord that host notes hold on a channel (a note-off for any key, or the
    /// transport stopping). Window pads keep playing while their button is down.
    pub fn release_channel(&mut self, channel: u8, emit: impl FnMut(Out)) {
        let mut released = [0u8; COUNT];
        self.held.release_channel(channel, emit, |p| {
            if let Some(r) = released.get_mut(p as usize) {
                *r += 1;
            }
        });
        for (h, r) in self.holds.iter_mut().zip(released) {
            *h = h.saturating_sub(r);
        }
    }

    /// A pad pressed in the window.
    pub fn gui_down(&mut self, table: &ChordTable, style: Style, pad: u8, emit: impl FnMut(Out)) {
        if (pad as usize) < COUNT {
            self.gui_press(pad, table.chord(style, pad as usize), pad, emit);
        }
    }

    /// A chord that is not a pad (the circle), pressed in window slot `slot`.
    pub fn gui_chord_down(&mut self, slot: u8, chord: Chord, emit: impl FnMut(Out)) {
        self.gui_press(slot, chord, NO_PAD, emit);
    }

    fn gui_press(&mut self, slot: u8, chord: Chord, pad: u8, emit: impl FnMut(Out)) {
        let trigger = Trigger::Gui { slot };
        let mut emit = emit;
        let old = self.held.release(trigger, &mut emit);
        self.unhold(old);
        self.held.press(trigger, 0, chord, pad, emit);
        self.hold(pad);
    }

    /// A window slot let go: a pad, or a chord on the circle.
    pub fn gui_up(&mut self, slot: u8, emit: impl FnMut(Out)) {
        let released = self.held.release(Trigger::Gui { slot }, emit);
        self.unhold(released);
    }

    /// One bit per sounding pad, pad 1 lowest.
    pub fn active_mask(&self) -> u32 {
        self.holds.iter().enumerate().filter(|(_, h)| **h > 0).fold(0, |m, (i, _)| m | 1 << i)
    }

    /// The host stopped every note: forget them. No allocation, so it is safe on the audio
    /// thread.
    pub fn reset(&mut self) {
        *self.held = Held::default();
        self.holds = [0; COUNT];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect(f: impl FnOnce(&mut dyn FnMut(Out))) -> Vec<Out> {
        let mut out = Vec::new();
        f(&mut |o| out.push(o));
        out
    }

    fn ons(out: &[Out]) -> Vec<u8> {
        out.iter()
            .filter_map(|o| if let Out::On { key, .. } = o { Some(*key) } else { None })
            .collect()
    }

    #[test]
    fn pad_note_plays_the_pad_chord() {
        let session = Session::default();
        let table = ChordTable::new(&session);
        let mut engine = Engine::default();
        // MPK banks: note 40 (low note + 4) is pad 1, the C major chord in C.
        let out = collect(|e| assert!(engine.note_on(&table, Style::Open, 0, 40, e)));
        let want: Vec<u8> = session.pads[0].notes(Style::Open).iter().map(|n| *n as u8).collect();
        assert_eq!(ons(&out), want);
        assert_eq!(engine.active_mask(), 1);
        let off = collect(|e| assert!(engine.note_off(0, 40, e)));
        assert_eq!(off.len(), want.len());
        assert_eq!(engine.active_mask(), 0);
    }

    #[test]
    fn other_notes_pass_through() {
        let table = ChordTable::default();
        let mut engine = Engine::default();
        let out = collect(|e| assert!(!engine.note_on(&table, Style::Open, 0, 72, e)));
        assert!(out.is_empty());
        assert!(!engine.note_off(0, 72, |_| {}));
    }

    #[test]
    fn note_off_releases_what_was_played_even_after_a_change() {
        let mut session = Session::default();
        let table = ChordTable::new(&session);
        let mut engine = Engine::default();
        let on = collect(|e| {
            engine.note_on(&table, Style::Wide, 0, 40, e);
        });
        // The key changes while the pad is held: the note-off still stops the old notes.
        session.set_key(7, None);
        let off = collect(|e| {
            engine.note_off(0, 40, e);
        });
        let offs: Vec<u8> = off
            .iter()
            .filter_map(|o| if let Out::Off { key, .. } = o { Some(*key) } else { None })
            .collect();
        assert_eq!(offs, ons(&on));
    }

    #[test]
    fn transport_stop_keeps_window_pads() {
        let table = ChordTable::default();
        let mut engine = Engine::default();
        engine.note_on(&table, Style::Close, 0, 40, |_| {});
        engine.gui_down(&table, Style::Close, 5, |_| {});
        engine.release_channel(0, |_| {});
        assert_eq!(engine.active_mask(), 1 << 5);
        engine.gui_up(5, |_| {});
        assert_eq!(engine.active_mask(), 0);
    }

    #[test]
    fn circle_chords_do_not_light_pads() {
        let mut engine = Engine::default();
        let out = collect(|e| {
            engine.gui_chord_down(crate::held::SLOT_RING, Chord::from_notes(&[48, 52]), e)
        });
        assert_eq!(ons(&out), [48, 52]);
        assert_eq!(engine.active_mask(), 0);
        let off = collect(|e| engine.gui_up(crate::held::SLOT_RING, e));
        assert_eq!(off.len(), 2);
    }

    #[test]
    fn voicings_differ() {
        let table = ChordTable::default();
        assert_ne!(table.chord(Style::Close, 0), table.chord(Style::Wide, 0));
        assert!(table.chord(Style::Close, 7).notes().is_empty(), "pad 8 of the default is empty");
    }
}
