//! The pad model: sixteen pads, each a chord (root, type, inversion, octave) with an optional
//! slash bass. Port of `src/pads.lua`.

use crate::theory::{self, Analysis, Func, pc};
use crate::voicing::{self, Style};

pub const COUNT: usize = 16;
pub const MAX_INVERSION: i32 = 3;
pub const MIN_OCTAVE: i32 = 0;
pub const MAX_OCTAVE: i32 = 9;
pub const DEFAULT_OCTAVE: i32 = 4;
pub const NO_BASS: i32 = -1;

/// One pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pad {
    /// Pitch class, 0 to 11.
    pub root: i32,
    /// 0 is empty. Otherwise the 1-based index into [`theory::CHORD_TYPES`].
    pub type_index: usize,
    /// 0 to 3.
    pub inversion: i32,
    /// 0 to 9.
    pub octave: i32,
    /// `NO_BASS` (-1) means the chord tone the inversion puts lowest. Otherwise a pitch class.
    pub bass: i32,
}

impl Default for Pad {
    fn default() -> Self {
        Pad::empty()
    }
}

impl Pad {
    pub const fn empty() -> Self {
        Pad { root: 0, type_index: 0, inversion: 0, octave: DEFAULT_OCTAVE, bass: NO_BASS }
    }

    pub fn is_empty(&self) -> bool {
        self.type_index == 0
    }

    /// Normalise a pad: out-of-range fields fall back to defaults, and an invalid type makes it
    /// empty.
    pub fn normalize(root: i64, type_index: i64, inversion: i64, octave: i64, bass: i64) -> Self {
        fn int_in(v: i64, lo: i64, hi: i64, default: i64) -> i64 {
            if (lo..=hi).contains(&v) { v } else { default }
        }
        Pad {
            root: int_in(root, 0, 11, 0) as i32,
            type_index: int_in(type_index, 0, theory::CHORD_TYPES.len() as i64, 0) as usize,
            inversion: int_in(inversion, 0, MAX_INVERSION as i64, 0) as i32,
            octave: int_in(octave, MIN_OCTAVE as i64, MAX_OCTAVE as i64, DEFAULT_OCTAVE as i64)
                as i32,
            bass: int_in(bass, NO_BASS as i64, 11, NO_BASS as i64) as i32,
        }
    }

    /// The notes the pad plays, lowest first.
    pub fn notes(&self, style: Style) -> Vec<i32> {
        voicing::notes(self, style)
    }

    /// Analyse the pad against a key. A slash bass outside the key takes the pad out of it.
    ///
    /// # Panics
    /// On an empty pad.
    pub fn analyze(&self, key: i32, mode: usize) -> Analysis {
        let bass = voicing::has_bass(self).then_some(self.bass);
        theory::analyze(self.root, self.type_index, key, mode, bass)
    }

    /// Display strings for the pad in a key: name, numeral, and fit (`None` for an empty pad).
    /// The name shows the bass after a slash when the lowest note is not the root ("C/E", "F/G").
    pub fn label(&self, key: i32, mode: usize) -> (String, String, Option<Func>) {
        if self.is_empty() {
            return (String::new(), String::new(), None);
        }
        let analysis = self.analyze(key, mode);
        // Flattened degrees (bVII, bIII...) read as flats whatever the key prefers.
        let flats = theory::prefers_flats(key, mode) || analysis.numeral.starts_with('b');
        let mut name = theory::chord_name(self.root, self.type_index, flats);
        let bass = voicing::bass_pc(self);
        if bass != self.root {
            // The bass is spelled like the root, so a name never mixes C# and Ab.
            name.push('/');
            name.push_str(theory::note_name(bass, flats));
        }
        (name, analysis.numeral, Some(analysis.func))
    }
}

/// Do two pads play the same chord in the same octave? Empty pads are equal whatever else they
/// hold.
pub fn equal(a: &Pad, b: &Pad) -> bool {
    if a.is_empty() || b.is_empty() {
        return a.is_empty() && b.is_empty();
    }
    let a_bass = if voicing::has_bass(a) { pc(a.bass) } else { NO_BASS };
    let b_bass = if voicing::has_bass(b) { pc(b.bass) } else { NO_BASS };
    a.root == b.root
        && a.type_index == b.type_index
        && a.inversion == b.inversion
        && a.octave == b.octave
        && a_bass == b_bass
}

/// Do two sets of pads hold the same chords? Missing pads count as empty.
pub fn all_equal(a: &[Pad], b: &[Pad]) -> bool {
    let empty = Pad::empty();
    (0..COUNT).all(|i| equal(a.get(i).unwrap_or(&empty), b.get(i).unwrap_or(&empty)))
}

/// Where a key sits from C, in semitones: -5 (G) to +6 (F#). Presets render in C and move by
/// this much, and a key change moves the pads by the difference, so the pads in a key never
/// depend on the keys visited before. The cost is one seam: from F# to G the pads go down 11.
pub fn key_offset(key: i32) -> i32 {
    let key = pc(key);
    if key <= 6 { key } else { key - 12 }
}

/// Semitones to move the pads when the key changes from `from` to `to`.
pub fn key_delta(from: i32, to: i32) -> i32 {
    key_offset(to) - key_offset(from)
}

/// Transpose every pad by `delta` semitones. The root wraps and the octave carries, clamped to
/// the valid range. A slash bass moves with the root. Empty pads are left alone.
pub fn transpose(pads: &[Pad], delta: i32) -> Vec<Pad> {
    pads.iter()
        .map(|pad| {
            if pad.is_empty() {
                return *pad;
            }
            let absolute = pad.octave * 12 + pad.root + delta;
            let octave = absolute.div_euclid(12).clamp(MIN_OCTAVE, MAX_OCTAVE);
            let bass = if voicing::has_bass(pad) { pc(pad.bass + delta) } else { NO_BASS };
            Pad { root: pc(absolute), octave, bass, ..*pad }
        })
        .collect()
}

/// Count the pads that are in key. Returns `(in_key, total)`, where `total` counts the pads that
/// are not empty.
pub fn fit(pads: &[Pad], key: i32, mode: usize) -> (usize, usize) {
    let mut in_key = 0;
    let mut total = 0;
    for pad in pads.iter().filter(|p| !p.is_empty()) {
        total += 1;
        if pad.analyze(key, mode).func == Func::InKey {
            in_key += 1;
        }
    }
    (in_key, total)
}

/// Moves that [`best_fit`] tries, the preferred one first: the smallest move wins a tie, and a
/// move down wins over the same move up.
const FIT_MOVES: [i32; 12] = [0, -1, 1, -2, 2, -3, 3, -4, 4, -5, 5, 6];

/// The transposition of all pads together that puts the most of them in key. Returns
/// `(delta, in_key)`: `delta` is -5 to 6, and 0 when no move beats the pads as they are. Moving
/// the pads by `delta` fits like moving the key by `-delta`, so nothing is transposed here.
pub fn best_fit(pads: &[Pad], key: i32, mode: usize) -> (i32, usize) {
    let mut best: (i32, Option<usize>) = (0, None);
    for delta in FIT_MOVES {
        let (in_key, _) = fit(pads, pc(key - delta), mode);
        if best.1.is_none_or(|b| in_key > b) {
            best = (delta, Some(in_key));
        }
    }
    (best.0, best.1.unwrap_or(0))
}

/// Are all pads empty?
pub fn all_empty(pads: &[Pad]) -> bool {
    pads.iter().all(Pad::is_empty)
}

#[cfg(test)]
mod tests {
    //! Translated from `tests/pads_test.lua`. The cases that use presets are in `presets`.
    use super::*;
    use crate::theory::type_index;

    fn maj() -> usize {
        type_index("maj").unwrap()
    }

    fn chord(root: i32, ti: usize, inversion: i32, octave: i32, bass: i32) -> Pad {
        Pad { root, type_index: ti, inversion, octave, bass }
    }

    #[test]
    fn empty_and_transpose() {
        assert!(Pad::empty().is_empty());
        let p = chord(11, maj(), 0, 4, NO_BASS);
        let up = transpose(&[p], 2)[0];
        assert_eq!((up.root, up.octave), (1, 5));
        let down = transpose(&[chord(0, maj(), 1, 0, NO_BASS)], -1)[0];
        assert_eq!((down.root, down.octave, down.inversion), (11, 0, 1));
        assert!(transpose(&[Pad::empty()], 5)[0].is_empty());
        let slash = chord(5, maj(), 0, 4, 7);
        let su = transpose(&[slash], 2)[0];
        assert_eq!((su.root, su.bass), (7, 9));
        assert_eq!(transpose(&[p], 2)[0].bass, NO_BASS);
    }

    #[test]
    fn normalize() {
        let bad = Pad::normalize(99, 200, -1, 40, 12);
        assert_eq!(bad, Pad::empty());
        assert_eq!(Pad::normalize(5, 1, 0, 4, 7).bass, 7);
    }

    #[test]
    fn labels() {
        let label = |p: Pad, key, mode| p.label(key, mode).0;
        assert_eq!(label(chord(5, maj(), 0, 4, 7), 0, 1), "F/G");
        assert_eq!(label(chord(0, maj(), 1, 4, -1), 0, 1), "C/E");
        assert_eq!(label(chord(0, maj(), 0, 4, 0), 0, 1), "C");
        assert_eq!(label(chord(5, maj(), 0, 4, 1), 0, 1), "F/C#");
        assert_eq!(label(chord(1, maj(), 0, 4, 8), 2, 1), "C#/G#");
        assert_eq!(label(chord(10, maj(), 0, 4, 1), 0, 1), "Bb/Db");
        assert_eq!(chord(5, maj(), 0, 4, 6).label(0, 1).2, Some(Func::Borrowed));
        let dm7 = chord(2, type_index("min7").unwrap(), 0, 4, -1).label(0, 1);
        assert_eq!(dm7, ("Dm7".into(), "ii7".into(), Some(Func::InKey)));
        assert_eq!(Pad::empty().label(0, 1).2, None);
        assert_eq!(label(chord(10, maj(), 0, 4, -1), 5, 1), "Bb");
        assert_eq!(label(chord(10, maj(), 0, 4, -1), 0, 1), "Bb");
        assert_eq!(label(chord(6, maj(), 0, 4, -1), 7, 1), "F#");
    }

    #[test]
    fn notes_and_empties() {
        let p = chord(11, maj(), 0, 4, NO_BASS);
        assert_eq!(p.notes(Style::Close), [59, 63, 66]);
        assert!(Pad::empty().notes(Style::Open).is_empty());
        assert!(all_empty(&[Pad::empty(), Pad::empty()]));
        assert!(!all_empty(&[Pad::empty(), p]));
    }

    #[test]
    fn fit_ties() {
        let ab = [chord(8, maj(), 0, 4, -1)];
        assert_eq!(fit(&ab, 2, 1).0, 0);
        assert_eq!(best_fit(&ab, 2, 1), (-1, 1));
        let c = [chord(0, maj(), 0, 4, -1)];
        assert_eq!(best_fit(&c, 2, 1).0, 2);
        assert_eq!(fit(&[Pad::empty()], 0, 1), (0, 0));
        assert_eq!(best_fit(&[Pad::empty()], 0, 1).0, 0);
    }

    #[test]
    fn key_offsets() {
        assert_eq!(key_offset(0), 0);
        assert_eq!(key_offset(6), 6);
        assert_eq!(key_offset(7), -5);
        assert_eq!(key_offset(11), -1);
        assert_eq!(key_delta(9, 0), 3);
        assert_eq!(key_delta(4, 9), -7);
        assert_eq!(key_delta(6, 7), -11);
    }

    #[test]
    fn equality() {
        let p = chord(11, maj(), 0, 4, NO_BASS);
        assert!(equal(&Pad::empty(), &chord(5, 0, 2, 7, -1)));
        assert!(!equal(&p, &Pad::empty()));
        assert!(equal(&p, &chord(11, maj(), 0, 4, -1)));
        assert!(!equal(&p, &chord(11, maj(), 0, 5, -1)));
        assert!(!equal(&p, &chord(11, maj(), 0, 4, 2)));
        assert!(all_equal(&[p], &[p]));
        assert!(!all_equal(&[p], &[]));
    }
}
