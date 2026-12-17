//! Voicing: which notes a pad plays. Port of `src/voicing.lua`.
//!
//! - **Close**: the chord stacked from its root. The inversion moves the lowest tones up an
//!   octave. A slash bass adds the nearest note of the bass below the chord.
//! - **Open**: one bass note an octave below the pad octave (C-3 to B-3 at octave 4), and above
//!   it the chord in close position in a fixed register. Chords of four or more tones leave out
//!   the tone the bass already plays, and chords of six tones also leave out the fifth. Every pad
//!   puts its top note as close as it can to the same target, so the top voice moves only a
//!   little from pad to pad, with no memory of the chord before.
//! - **Wide**: like Open, with the fifth (when it is a chord tone) and the octave above the bass.
//!
//! The bass is the slash bass of the pad when it has one. Otherwise it is the chord tone that the
//! inversion puts lowest (0 root, 1 third, 2 fifth, 3 seventh).

use crate::pads::Pad;
use crate::theory::{self, pc};

/// A voicing style. The numbers are the stored Lua indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    Close = 1,
    #[default]
    Open = 2,
    Wide = 3,
}

impl Style {
    pub const ALL: [Style; 3] = [Style::Close, Style::Open, Style::Wide];

    pub fn name(self) -> &'static str {
        match self {
            Style::Close => "Close",
            Style::Open => "Open",
            Style::Wide => "Wide",
        }
    }

    /// Normalise a stored style index: anything but 1 to 3 gives the default.
    pub fn from_index(value: i32) -> Self {
        match value {
            1 => Style::Close,
            3 => Style::Wide,
            _ => Style::Open,
        }
    }
}

/// The note the top voice aims at for a pad in octave 4 (F-5). Each octave moves it by 12.
pub const TARGET_TOP: i32 = 65;
/// Fewest semitones between the bass and the lowest upper note.
pub const MIN_GAP: i32 = 5;
/// Extra distance for a voicing whose top two notes are a semitone apart.
pub const CLASH_PENALTY: i32 = 3;
/// Wide: fewest semitones between the octave above the bass and the upper notes.
pub const WIDE_GAP: i32 = 3;

/// The most notes any pad plays (Wide m11 over a slash bass). The plugin sizes its fixed note
/// buffers from it, and `every_pad_sounds` checks that no pad plays more.
pub const MAX_NOTES: usize = 8;

/// Pitch classes of the chord, in the order of its intervals, without repeats.
fn chord_tones(root: i32, type_index: usize) -> Vec<i32> {
    let mut tones = Vec::with_capacity(6);
    for i in theory::chord_type(type_index).intervals {
        let p = pc(root + i);
        if !tones.contains(&p) {
            tones.push(p);
        }
    }
    tones
}

/// Does the pad have a slash bass?
pub fn has_bass(pad: &Pad) -> bool {
    pad.bass >= 0
}

/// Pitch class of the lowest note: the slash bass, or the chord tone the inversion puts lowest.
pub fn bass_pc(pad: &Pad) -> i32 {
    if has_bass(pad) {
        return pc(pad.bass);
    }
    let intervals = theory::chord_type(pad.type_index).intervals;
    let inversion = pad.inversion.clamp(0, intervals.len() as i32 - 1) as usize;
    pc(pad.root + intervals[inversion])
}

fn remove(list: &mut Vec<i32>, value: i32) {
    if let Some(i) = list.iter().position(|v| *v == value) {
        list.remove(i);
    }
}

/// The pitch classes above the bass in the Open style.
fn open_upper(tones: &[i32], root: i32, bass: i32) -> Vec<i32> {
    let mut upper = tones.to_vec();
    let fifth = pc(root + 7);
    if tones.len() >= 4 {
        if tones.contains(&bass) {
            remove(&mut upper, bass);
        } else {
            remove(&mut upper, fifth);
        }
    }
    if tones.len() >= 6 && fifth != bass {
        remove(&mut upper, fifth);
    }
    upper
}

/// Place pitch classes in close position, with the top note as near the target as it can be and
/// the lowest note at or above `floor`. Every rotation is tried in every octave. The nearest top
/// note wins, and a tie goes to the lower voicing. A semitone between the top two notes counts as
/// `CLASH_PENALTY` semitones further away.
fn place(pcs: &[i32], target: i32, floor: i32) -> Vec<i32> {
    let mut sorted = pcs.to_vec();
    sorted.sort_unstable();
    let n = sorted.len();
    let mut best: Option<(Vec<i32>, i32)> = None;
    for start in 0..n {
        let mut notes: Vec<i32> = Vec::with_capacity(n);
        for k in 0..n {
            let p = sorted[(start + k) % n];
            match notes.last() {
                None => notes.push(p),
                Some(&last) => notes.push(last + pc(p - last)),
            }
        }
        let top = notes[n - 1];
        let shift = ((target - top) as f64 / 12.0 + 0.5).floor() as i32 * 12;
        for octave in (shift - 24..=shift + 24).step_by(12) {
            let low = notes[0] + octave;
            let mut dist = (top + octave - target).abs();
            if n >= 2 && top - notes[n - 2] <= 1 {
                // A semitone on top rubs, so prefer another rotation.
                dist += CLASH_PENALTY;
            }
            let better = match &best {
                None => true,
                Some((b, bd)) => dist < *bd || (dist == *bd && low < b[0]),
            };
            if low >= floor && better {
                best = Some((notes.iter().map(|x| x + octave).collect(), dist));
            }
        }
    }
    best.expect("no voicing above the floor").0
}

fn close(pad: &Pad) -> Vec<i32> {
    let mut notes = theory::build_notes(pad.root, pad.type_index, pad.inversion, pad.octave);
    if has_bass(pad) {
        // The nearest note of the bass below the chord.
        let first = notes[0];
        notes.insert(0, first - 1 - (first - 1 - pad.bass).rem_euclid(12));
    }
    theory::fit_range(&mut notes);
    notes
}

fn open(pad: &Pad, wide: bool) -> Vec<i32> {
    let tones = chord_tones(pad.root, pad.type_index);
    let bass_pc = bass_pc(pad);
    let bass = (pad.octave - 1) * 12 + bass_pc;
    let target = TARGET_TOP + (pad.octave - 4) * 12;
    let mut out = vec![bass];
    let mut floor = bass + MIN_GAP;
    if wide {
        // The fifth above the bass when it belongs to the chord, then the octave.
        if tones.contains(&pc(bass_pc + 7)) {
            out.push(bass + 7);
        }
        out.push(bass + 12);
        floor = bass + 12 + WIDE_GAP;
    }
    let notes = if tones.len() <= 2 {
        // Power chord: root and fifth, and the top note again an octave lower. When that would
        // crowd the bass, the lowest note goes an octave higher instead.
        let mut notes = place(&tones, target, floor);
        let top = notes[notes.len() - 1];
        if top - 12 >= floor {
            notes.insert(0, top - 12);
        } else {
            notes.push(notes[0] + 12);
        }
        notes
    } else {
        place(&open_upper(&tones, pad.root, bass_pc), target, floor)
    };
    out.extend(notes);
    out.sort_unstable();
    theory::fit_range(&mut out);
    out
}

/// The notes a pad plays in a voicing style, ascending. An empty pad plays nothing.
pub fn notes(pad: &Pad, style: Style) -> Vec<i32> {
    if pad.type_index == 0 {
        return Vec::new();
    }
    match style {
        Style::Close => close(pad),
        Style::Open => open(pad, false),
        Style::Wide => open(pad, true),
    }
}

#[cfg(test)]
mod tests {
    //! Translated from `tests/voicing_test.lua`.
    use super::*;
    use crate::theory::{CHORD_TYPES, MAX_NOTE, MIN_NOTE, type_index};

    fn pad(root: i32, id: &str, inversion: i32, octave: i32, bass: i32) -> Pad {
        Pad { root, type_index: type_index(id).unwrap(), inversion, octave, bass }
    }

    fn p(root: i32, id: &str) -> Pad {
        pad(root, id, 0, 4, -1)
    }

    fn has_pc(notes: &[i32], pcv: i32, from: usize) -> bool {
        notes[from..].iter().any(|n| pc(*n) == pcv)
    }

    #[test]
    fn styles() {
        assert_eq!(Style::from_index(0), Style::Open);
        assert_eq!(Style::from_index(9), Style::Open);
        assert_eq!(Style::from_index(1), Style::Close);
        assert!(notes(&Pad::empty(), Style::Open).is_empty());
    }

    #[test]
    fn close_is_build_notes() {
        for i in 1..=CHORD_TYPES.len() {
            for inv in 0..=3 {
                let pd = Pad { root: 2, type_index: i, inversion: inv, octave: 4, bass: -1 };
                assert_eq!(notes(&pd, Style::Close), theory::build_notes(2, i, inv, 4));
            }
        }
        assert_eq!(notes(&pad(5, "maj", 0, 4, 7), Style::Close), [43, 53, 57, 60]);
    }

    #[test]
    fn open_cases() {
        assert_eq!(notes(&p(0, "min"), Style::Open), [36, 55, 60, 63]);
        assert_eq!(notes(&p(7, "min"), Style::Open)[0], 43);
        let g13 = notes(&p(7, "13"), Style::Open);
        assert_eq!(g13[0], 43);
        assert!(!has_pc(&g13, 7, 1) && !has_pc(&g13, 2, 1));
        assert_eq!(g13.len(), 5);
        let cmaj7 = notes(&p(0, "maj7"), Style::Open);
        assert!(!has_pc(&cmaj7, 0, 1));
        assert_eq!(cmaj7.len(), 4);
        let first = notes(&pad(0, "maj7", 1, 4, -1), Style::Open);
        assert_eq!(pc(first[0]), 4);
        assert!(has_pc(&first, 0, 1) && !has_pc(&first, 4, 1));
        let fg = notes(&pad(5, "maj", 0, 4, 7), Style::Open);
        assert_eq!(fg[0], 43);
        assert_eq!(fg.len(), 4);
        let fmaj7_g = notes(&pad(5, "maj7", 0, 4, 7), Style::Open);
        assert!(!has_pc(&fmaj7_g, 0, 1) && has_pc(&fmaj7_g, 5, 1));
        let power = notes(&p(0, "5"), Style::Open);
        assert_eq!(power.len(), 4);
        assert!(power.iter().all(|n| pc(*n) == 0 || pc(*n) == 7));
        assert_eq!(notes(&p(7, "13"), Style::Open), [43, 53, 57, 59, 64]);
        assert_eq!(notes(&p(2, "m9"), Style::Open), [38, 53, 57, 60, 64]);
        assert_eq!(notes(&pad(0, "min", 0, 5, -1), Style::Open), [48, 67, 72, 75]);
        assert_eq!(notes(&p(0, "maj"), Style::Wide), [36, 43, 48, 55, 60, 64]);
    }

    #[test]
    fn open_shape_for_every_type() {
        for i in 1..=CHORD_TYPES.len() {
            for root in 0..12 {
                for inv in 0..=3 {
                    let pd = Pad { root, type_index: i, inversion: inv, octave: 4, bass: -1 };
                    let n = notes(&pd, Style::Open);
                    let what = format!("{} root {root} inv {inv}: {n:?}", CHORD_TYPES[i - 1].id);
                    let last = n.len() - 1;
                    assert!((36..=47).contains(&n[0]), "{what} bass");
                    assert_eq!(pc(n[0]), bass_pc(&pd), "{what}");
                    assert!((n[last] - TARGET_TOP).abs() <= 5, "{what} top");
                    assert!(n[last] - n[last - 1] >= 2, "{what} semitone on top");
                    assert!(n[1] - n[0] >= MIN_GAP, "{what} gap");
                    assert!(n.windows(2).all(|w| w[1] > w[0]), "{what} ascending");
                    let w = notes(&pd, Style::Wide);
                    assert_eq!(w[0], n[0]);
                    assert!(w.len() > n.len());
                    assert!(w.windows(2).all(|x| x[1] > x[0]));
                }
            }
        }
    }

    #[test]
    fn every_pad_sounds() {
        let mut most = 0;
        for style in Style::ALL {
            for ti in 1..=CHORD_TYPES.len() {
                for root in 0..12 {
                    for inversion in 0..=3 {
                        for bass in -1..=11 {
                            for octave in 0..=9 {
                                let pd = Pad { root, type_index: ti, inversion, octave, bass };
                                let n = notes(&pd, style);
                                let what = format!("{style:?} {pd:?}: {n:?}");
                                assert!(n.len() >= 2 && n.len() <= MAX_NOTES, "{what}");
                                most = most.max(n.len());
                                assert!(n.iter().all(|x| (MIN_NOTE..=MAX_NOTE).contains(x)));
                                assert!(n.windows(2).all(|w| w[1] > w[0]), "{what}");
                                assert_eq!(pc(n[0]), bass_pc(&pd), "{what}");
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(most, MAX_NOTES, "MAX_NOTES is the real maximum");
    }
}
