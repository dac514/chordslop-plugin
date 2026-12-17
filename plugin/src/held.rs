//! Which chord each trigger holds, and how many triggers hold each output note.
//!
//! Two chords can share a note. The output note stops only when the last chord that holds it
//! stops, so one release never cuts a note that another pad still holds. Nothing here allocates,
//! because it runs on the audio thread.

use chordslop_core::voicing::MAX_NOTES;

/// The notes of one chord. Holds as many notes as any pad can play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Chord {
    notes: [u8; MAX_NOTES],
    len: u8,
}

impl Chord {
    /// Build a chord from MIDI note numbers. Notes outside 0..=127 are dropped, and so are notes
    /// past `MAX_NOTES` (a test in `core` checks that no pad plays more).
    pub fn from_notes(notes: &[i32]) -> Self {
        let mut chord = Chord::default();
        for &n in notes {
            if (0..=127).contains(&n) && (chord.len as usize) < MAX_NOTES {
                chord.notes[chord.len as usize] = n as u8;
                chord.len += 1;
            }
        }
        chord
    }

    /// The notes, in the order they were given.
    pub fn notes(&self) -> &[u8] {
        &self.notes[..self.len as usize]
    }
}

/// A note to send to the next device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    On { channel: u8, key: u8 },
    Off { channel: u8, key: u8 },
}

/// Who started a chord: an incoming note on a channel, or a slot in the plugin window (the 16
/// pads, then [`SLOT_RING`] and [`SLOT_CENTER`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Note { channel: u8, key: u8 },
    Gui { slot: u8 },
}

/// The window slot of a chord on the circle's rings.
pub const SLOT_RING: u8 = 16;
/// The window slot of the tonic chord in the circle's centre.
pub const SLOT_CENTER: u8 = 17;
const GUI_SLOTS: usize = 18;

/// The pad tag of a chord that no pad played (the circle).
pub const NO_PAD: u8 = u8::MAX;

/// A chord held by one trigger: its channel, its notes and the pad that played it.
#[derive(Debug, Clone, Copy)]
struct Slot {
    channel: u8,
    chord: Chord,
    pad: u8,
}

/// The chords that are held now.
pub struct Held {
    by_note: [[Option<Slot>; 128]; 16],
    by_slot: [Option<Slot>; GUI_SLOTS],
    count: [[u16; 128]; 16],
}

impl Default for Held {
    fn default() -> Self {
        Held { by_note: [[None; 128]; 16], by_slot: [None; GUI_SLOTS], count: [[0; 128]; 16] }
    }
}

impl Held {
    fn slot(&mut self, trigger: Trigger) -> Option<&mut Option<Slot>> {
        match trigger {
            Trigger::Note { channel, key } => {
                Some(&mut self.by_note[(channel & 15) as usize][(key & 127) as usize])
            }
            Trigger::Gui { slot } => self.by_slot.get_mut(slot as usize),
        }
    }

    /// Start `chord` of `pad` on `channel` for `trigger`. A trigger that already holds a chord
    /// releases it first.
    pub fn press(
        &mut self,
        trigger: Trigger,
        channel: u8,
        chord: Chord,
        pad: u8,
        mut emit: impl FnMut(Out),
    ) {
        self.release(trigger, &mut emit);
        let channel = channel & 15;
        for &key in chord.notes() {
            let c = &mut self.count[channel as usize][key as usize];
            if *c == 0 {
                emit(Out::On { channel, key });
            }
            *c += 1;
        }
        if let Some(slot) = self.slot(trigger) {
            *slot = Some(Slot { channel, chord, pad });
        }
    }

    /// Stop the chord that `trigger` holds. Returns the pad it played, or `None` when the trigger
    /// held nothing.
    pub fn release(&mut self, trigger: Trigger, mut emit: impl FnMut(Out)) -> Option<u8> {
        let Slot { channel, chord, pad } = self.slot(trigger).and_then(Option::take)?;
        for &key in chord.notes() {
            let c = &mut self.count[channel as usize][key as usize];
            if *c > 0 {
                *c -= 1;
                if *c == 0 {
                    emit(Out::Off { channel, key });
                }
            }
        }
        Some(pad)
    }

    /// Stop every chord that incoming notes hold on `channel`. Calls `released` with each pad.
    pub fn release_channel(
        &mut self,
        channel: u8,
        mut emit: impl FnMut(Out),
        mut released: impl FnMut(u8),
    ) {
        for key in 0..128u8 {
            if let Some(pad) = self.release(Trigger::Note { channel, key }, &mut emit) {
                released(pad);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(f: impl FnOnce(&mut Vec<Out>)) -> Vec<Out> {
        let mut out = Vec::new();
        f(&mut out);
        out
    }

    #[test]
    fn chord_drops_out_of_range_notes() {
        assert_eq!(Chord::from_notes(&[-1, 60, 128, 64]).notes(), &[60, 64]);
    }

    #[test]
    fn press_and_release_pair_up() {
        let mut held = Held::default();
        let t = Trigger::Note { channel: 0, key: 60 };
        let mut pad = None;
        let out = run(|o| {
            held.press(t, 0, Chord::from_notes(&[60, 64, 67]), 3, |e| o.push(e));
            pad = held.release(t, |e| o.push(e));
        });
        assert_eq!(out.len(), 6);
        assert!(matches!(out[3], Out::Off { key: 60, .. }));
        assert_eq!(pad, Some(3));
    }

    #[test]
    fn shared_note_stops_with_the_last_chord() {
        let mut held = Held::default();
        let a = Trigger::Note { channel: 0, key: 60 };
        let b = Trigger::Gui { slot: 0 };
        let out = run(|o| {
            held.press(a, 0, Chord::from_notes(&[60, 64, 67]), 0, |e| o.push(e));
            held.press(b, 0, Chord::from_notes(&[64, 67, 71]), 1, |e| o.push(e));
            o.clear();
            held.release(a, |e| o.push(e));
        });
        assert_eq!(out, vec![Out::Off { channel: 0, key: 60 }]);
    }

    #[test]
    fn release_channel_reports_pads() {
        let mut held = Held::default();
        let mut pads = Vec::new();
        let out = run(|o| {
            held.press(
                Trigger::Note { channel: 2, key: 40 },
                2,
                Chord::from_notes(&[40]),
                7,
                |e| o.push(e),
            );
            held.press(Trigger::Gui { slot: 3 }, 0, Chord::from_notes(&[60]), 3, |e| o.push(e));
            o.clear();
            held.release_channel(2, |e| o.push(e), |p| pads.push(p));
        });
        assert_eq!(out, vec![Out::Off { channel: 2, key: 40 }]);
        assert_eq!(pads, vec![7], "window pads keep playing");
    }

    #[test]
    fn release_without_press_does_nothing() {
        let mut held = Held::default();
        let mut pad = Some(0);
        let out = run(|o| pad = held.release(Trigger::Note { channel: 0, key: 1 }, |e| o.push(e)));
        assert!(out.is_empty());
        assert_eq!(pad, None, "an unknown note-off passes through");
    }
}
