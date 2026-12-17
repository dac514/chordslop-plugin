//! Which chord each trigger holds, and how many triggers hold each output note.
//!
//! Two chords can share a note. The output note stops only when the last chord that holds it
//! stops, so one release never cuts a note that another pad still holds. Nothing here allocates,
//! because it runs on the audio thread.

/// Most notes one chord can hold.
pub const MAX_CHORD: usize = 8;

/// The notes of one chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    notes: [u8; MAX_CHORD],
    len: u8,
}

impl Chord {
    /// Build a chord from MIDI note numbers. Notes outside 0..=127 and notes past `MAX_CHORD`
    /// are dropped.
    pub fn from_notes(notes: &[i32]) -> Self {
        let mut chord = Chord { notes: [0; MAX_CHORD], len: 0 };
        for &n in notes {
            if (0..=127).contains(&n) && (chord.len as usize) < MAX_CHORD {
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

/// Who started a chord: an incoming note on a channel, or a pad in the plugin window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Note { channel: u8, key: u8 },
    Gui { pad: u8 },
}

const GUI_PADS: usize = 16;

/// The chords that are held now.
pub struct Held {
    by_note: [[Option<Chord>; 128]; 16],
    by_pad: [Option<(u8, Chord)>; GUI_PADS],
    count: [[u16; 128]; 16],
}

impl Default for Held {
    fn default() -> Self {
        Held { by_note: [[None; 128]; 16], by_pad: [None; GUI_PADS], count: [[0; 128]; 16] }
    }
}

impl Held {
    fn slot(&mut self, trigger: Trigger) -> Option<&mut Option<Chord>> {
        match trigger {
            Trigger::Note { channel, key } => {
                Some(&mut self.by_note[(channel & 15) as usize][(key & 127) as usize])
            }
            Trigger::Gui { .. } => None,
        }
    }

    /// Start `chord` on `channel` for `trigger`. A trigger that already holds a chord releases
    /// it first.
    pub fn press(
        &mut self,
        trigger: Trigger,
        channel: u8,
        chord: Chord,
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
        match trigger {
            Trigger::Gui { pad } => {
                if let Some(slot) = self.by_pad.get_mut(pad as usize) {
                    *slot = Some((channel, chord));
                }
            }
            _ => {
                if let Some(slot) = self.slot(trigger) {
                    *slot = Some(chord);
                }
            }
        }
    }

    /// Stop the chord that `trigger` holds, if any.
    pub fn release(&mut self, trigger: Trigger, mut emit: impl FnMut(Out)) {
        let (channel, chord) = match trigger {
            Trigger::Gui { pad } => {
                match self.by_pad.get_mut(pad as usize).and_then(Option::take) {
                    Some(held) => held,
                    None => return,
                }
            }
            Trigger::Note { channel, .. } => match self.slot(trigger).and_then(Option::take) {
                Some(chord) => (channel & 15, chord),
                None => return,
            },
        };
        for &key in chord.notes() {
            let c = &mut self.count[channel as usize][key as usize];
            if *c > 0 {
                *c -= 1;
                if *c == 0 {
                    emit(Out::Off { channel, key });
                }
            }
        }
    }

    /// Stop every chord that incoming notes hold on `channel`.
    pub fn release_channel(&mut self, channel: u8, mut emit: impl FnMut(Out)) {
        for key in 0..128u8 {
            self.release(Trigger::Note { channel, key }, &mut emit);
        }
    }

    /// Stop everything.
    pub fn release_all(&mut self, mut emit: impl FnMut(Out)) {
        for channel in 0..16u8 {
            self.release_channel(channel, &mut emit);
        }
        for pad in 0..GUI_PADS as u8 {
            self.release(Trigger::Gui { pad }, &mut emit);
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
        let out = run(|o| {
            held.press(t, 0, Chord::from_notes(&[60, 64, 67]), |e| o.push(e));
            held.release(t, |e| o.push(e));
        });
        assert_eq!(out.len(), 6);
        assert!(matches!(out[3], Out::Off { key: 60, .. }));
    }

    #[test]
    fn shared_note_stops_with_the_last_chord() {
        let mut held = Held::default();
        let a = Trigger::Note { channel: 0, key: 60 };
        let b = Trigger::Gui { pad: 0 };
        let out = run(|o| {
            held.press(a, 0, Chord::from_notes(&[60, 64, 67]), |e| o.push(e));
            held.press(b, 0, Chord::from_notes(&[64, 67, 71]), |e| o.push(e));
            o.clear();
            held.release(a, |e| o.push(e));
        });
        assert_eq!(out, vec![Out::Off { channel: 0, key: 60 }]);
    }

    #[test]
    fn release_all_leaves_nothing_on() {
        let mut held = Held::default();
        let out = run(|o| {
            held.press(
                Trigger::Note { channel: 2, key: 40 },
                2,
                Chord::from_notes(&[40, 44]),
                |e| o.push(e),
            );
            held.press(Trigger::Gui { pad: 3 }, 0, Chord::from_notes(&[60]), |e| o.push(e));
            o.clear();
            held.release_all(|e| o.push(e));
        });
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn release_without_press_does_nothing() {
        let mut held = Held::default();
        let out = run(|o| held.release(Trigger::Note { channel: 0, key: 1 }, |e| o.push(e)));
        assert!(out.is_empty());
    }
}
