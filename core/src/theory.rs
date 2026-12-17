//! Music theory: note names, chord types, scales and modes, roman numeral analysis.
//!
//! Port of `src/theory.lua`. Pitch classes are 0 to 11 (C = 0). Notes are Renoise note values
//! 0 to 119, where 48 is C-4: octave 4 gives 48 plus the pitch class.

/// One chord type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordType {
    /// Stable identifier, used by presets.
    pub id: &'static str,
    /// Chord symbol suffix after the root name ("" for major).
    pub symbol: &'static str,
    /// Suffix after the roman numeral ("°", "7", "maj7", ...).
    pub numeral: &'static str,
    /// Semitones from the root, ascending.
    pub intervals: &'static [i32],
}

const fn ct(
    id: &'static str,
    symbol: &'static str,
    numeral: &'static str,
    intervals: &'static [i32],
) -> ChordType {
    ChordType { id, symbol, numeral, intervals }
}

/// Chord types. Pads store `index + 1`, and 0 means "empty": see [`chord_type`].
///
/// Append new types at the end. Never insert or reorder, or saved pads change. Extensions sit
/// above the octave (9th = 14, 11th = 17, 13th = 21), so the second interval is always the third
/// or the suspended tone.
pub const CHORD_TYPES: &[ChordType] = &[
    ct("maj", "", "", &[0, 4, 7]),
    ct("min", "m", "", &[0, 3, 7]),
    ct("dim", "dim", "°", &[0, 3, 6]),
    ct("aug", "aug", "+", &[0, 4, 8]),
    ct("sus2", "sus2", "sus2", &[0, 2, 7]),
    ct("sus4", "sus4", "sus4", &[0, 5, 7]),
    ct("maj7", "maj7", "maj7", &[0, 4, 7, 11]),
    ct("min7", "m7", "7", &[0, 3, 7, 10]),
    ct("dom7", "7", "7", &[0, 4, 7, 10]),
    ct("dim7", "dim7", "°7", &[0, 3, 6, 9]),
    ct("m7b5", "m7b5", "ø7", &[0, 3, 6, 10]),
    ct("mmaj7", "mMaj7", "mMaj7", &[0, 3, 7, 11]),
    ct("6", "6", "6", &[0, 4, 7, 9]),
    ct("m6", "m6", "6", &[0, 3, 7, 9]),
    ct("add9", "add9", "add9", &[0, 4, 7, 14]),
    ct("5", "5", "5", &[0, 7]),
    ct("maj9", "maj9", "maj9", &[0, 4, 7, 11, 14]),
    ct("m9", "m9", "9", &[0, 3, 7, 10, 14]),
    ct("9", "9", "9", &[0, 4, 7, 10, 14]),
    ct("m11", "m11", "11", &[0, 3, 7, 10, 14, 17]),
    ct("7sus4", "7sus4", "7sus4", &[0, 5, 7, 10]),
    ct("9sus4", "9sus4", "9sus4", &[0, 5, 7, 10, 14]),
    ct("madd9", "madd9", "add9", &[0, 3, 7, 14]),
    ct("6add9", "6add9", "6add9", &[0, 4, 7, 9, 14]),
    ct("13", "13", "13", &[0, 4, 7, 10, 14, 21]),
    ct("7b9", "7b9", "7b9", &[0, 4, 7, 10, 13]),
    ct("maj7#11", "maj7#11", "maj7#11", &[0, 4, 7, 11, 18]),
    ct("add11", "add11", "add11", &[0, 4, 7, 17]),
];

/// The chord type with a 1-based index, as pads store it.
///
/// # Panics
/// When `type_index` is 0 or past the end.
pub fn chord_type(type_index: usize) -> &'static ChordType {
    &CHORD_TYPES[type_index - 1]
}

/// One diatonic mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mode {
    pub name: &'static str,
    /// Abbreviation for tight labels.
    pub short: &'static str,
    /// The seven scale degrees, as semitone offsets from the tonic.
    pub steps: [i32; 7],
    /// 0 (Lydian) to 6 (Locrian): fifths below the tonic where the in-key span starts on the
    /// circle.
    pub brightness: i32,
}

/// Diatonic modes. Mode numbers are 1-based: see [`mode`].
pub const MODES: [Mode; 7] = [
    Mode { name: "Ionian (major)", short: "maj", steps: [0, 2, 4, 5, 7, 9, 11], brightness: 1 },
    Mode { name: "Dorian", short: "dor", steps: [0, 2, 3, 5, 7, 9, 10], brightness: 3 },
    Mode { name: "Phrygian", short: "phr", steps: [0, 1, 3, 5, 7, 8, 10], brightness: 5 },
    Mode { name: "Lydian", short: "lyd", steps: [0, 2, 4, 6, 7, 9, 11], brightness: 0 },
    Mode { name: "Mixolydian", short: "mix", steps: [0, 2, 4, 5, 7, 9, 10], brightness: 2 },
    Mode { name: "Aeolian (minor)", short: "min", steps: [0, 2, 3, 5, 7, 8, 10], brightness: 4 },
    Mode { name: "Locrian", short: "loc", steps: [0, 1, 3, 5, 6, 8, 10], brightness: 6 },
];

pub const MODE_IONIAN: usize = 1;
pub const MODE_AEOLIAN: usize = 6;

/// The mode with a 1-based number.
///
/// # Panics
/// When `mode` is not 1 to 7.
pub fn mode(mode: usize) -> &'static Mode {
    &MODES[mode - 1]
}

pub const NOTE_NAMES_SHARP: [&str; 12] =
    ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
pub const NOTE_NAMES_FLAT: [&str; 12] =
    ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];

const ROMAN: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];

pub const MIN_NOTE: i32 = 0;
pub const MAX_NOTE: i32 = 119;

/// Pitch class of any integer, always 0 to 11 (Lua's `%`).
pub fn pc(n: i32) -> i32 {
    n.rem_euclid(12)
}

/// 1-based index of a chord type by its id.
pub fn type_index(id: &str) -> Option<usize> {
    CHORD_TYPES.iter().position(|t| t.id == id).map(|i| i + 1)
}

/// The pitch class whose Ionian scale has the same notes as `key` in `mode`.
pub fn relative_major(key: i32, mode_n: usize) -> i32 {
    let steps = mode(mode_n).steps;
    let degree = (1 - mode_n as i32).rem_euclid(7) as usize;
    pc(key + steps[degree])
}

/// Whether note names in this key read better with flats (F, Bb, Eb, Ab, Db majors).
pub fn prefers_flats(key: i32, mode: usize) -> bool {
    matches!(relative_major(key, mode), 5 | 10 | 3 | 8 | 1)
}

pub fn note_name(pc_value: i32, flats: bool) -> &'static str {
    let names = if flats { &NOTE_NAMES_FLAT } else { &NOTE_NAMES_SHARP };
    names[pc(pc_value) as usize]
}

/// Move ascending notes by whole octaves until they all lie in 0..=119, so a chord at the ends of
/// the range keeps its shape instead of having notes squashed onto the same key.
pub fn fit_range(notes: &mut [i32]) {
    let (Some(&first), Some(&last)) = (notes.first(), notes.last()) else {
        return;
    };
    let mut shift = 0;
    while last + shift > MAX_NOTE {
        shift -= 12;
    }
    while first + shift < MIN_NOTE {
        shift += 12;
    }
    for n in notes.iter_mut() {
        *n += shift;
    }
}

/// The note values of a chord, ascending, in 0..=119 (see [`fit_range`]).
///
/// `inversion` is 0 to 3: the lowest `inversion` tones move up until the next tone is lowest. It
/// is clamped to the chord size. `octave` is the Renoise octave of the root (4 gives 48 + root).
pub fn build_notes(root: i32, type_index: usize, inversion: i32, octave: i32) -> Vec<i32> {
    let chord = chord_type(type_index);
    let base = octave * 12 + root;
    let mut notes: Vec<i32> = chord.intervals.iter().map(|i| base + i).collect();
    let inversion = inversion.clamp(0, notes.len() as i32 - 1) as usize;
    // The tone the inversion puts lowest. Every tone below it moves up by octaves until it is
    // above it (twice for the root under a ninth).
    let bass = notes[inversion];
    for n in notes.iter_mut().take(inversion) {
        while *n <= bass {
            *n += 12;
        }
    }
    notes.sort_unstable();
    fit_range(&mut notes);
    notes
}

/// The seven pitch classes of a scale.
pub fn scale(key: i32, mode_n: usize) -> [i32; 7] {
    mode(mode_n).steps.map(|s| pc(key + s))
}

/// The harmonic minor scale on `key`: natural minor with the seventh raised.
pub fn harmonic_minor(key: i32) -> [i32; 7] {
    let mut pcs = scale(key, MODE_AEOLIAN);
    pcs[6] = pc(pcs[6] + 1);
    pcs
}

/// The 1-based scale degree of a pitch class, or `None` when it is not in the scale.
pub fn degree_of(pc_value: i32, key: i32, mode: usize) -> Option<usize> {
    scale(key, mode).iter().position(|&s| s == pc(pc_value)).map(|i| i + 1)
}

fn type_for_intervals(intervals: &[i32]) -> Option<usize> {
    CHORD_TYPES.iter().position(|t| t.intervals == intervals).map(|i| i + 1)
}

/// The chord built by stacking thirds on a scale degree (1 to 7). Returns the root pitch class
/// and the 1-based chord type.
pub fn diatonic_chord(key: i32, mode: usize, degree: usize, seventh: bool) -> (i32, usize) {
    let (root, index) = diatonic_extended(key, mode, degree, if seventh { 7 } else { 5 });
    (root, index.expect("no chord type for diatonic intervals"))
}

/// Scale steps above the root for each extension. The third, fifth, seventh, ninth, eleventh and
/// thirteenth are 2, 4, 6, 8, 10 and 12 steps up. A thirteenth chord leaves out the eleventh, as
/// players do.
fn extension_steps(extension: u8) -> &'static [usize] {
    match extension {
        5 => &[2, 4],
        7 => &[2, 4, 6],
        9 => &[2, 4, 6, 8],
        11 => &[2, 4, 6, 8, 10],
        13 => &[2, 4, 6, 8, 12],
        _ => panic!("unknown extension"),
    }
}

/// The chord built by stacking thirds on a scale degree up to an extension: 5 (triad), 7, 9, 11
/// or 13. The chord type is `None` when no chord type has those intervals (Em7b9).
pub fn diatonic_extended(
    key: i32,
    mode: usize,
    degree: usize,
    extension: u8,
) -> (i32, Option<usize>) {
    let scale = scale(key, mode);
    let root = scale[degree - 1];
    let mut intervals = [0i32; 6];
    let mut len = 1;
    for &step in extension_steps(extension) {
        let p = scale[(degree - 1 + step) % 7];
        let mut interval = pc(p - root);
        if step >= 8 {
            interval += 12;
        }
        intervals[len] = interval;
        len += 1;
    }
    (root, type_for_intervals(&intervals[..len]))
}

/// How well a chord fits a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Func {
    InKey,
    Borrowed,
    Out,
}

impl Func {
    /// The Lua name: "in_key", "borrowed" or "out".
    pub fn as_str(self) -> &'static str {
        match self {
            Func::InKey => "in_key",
            Func::Borrowed => "borrowed",
            Func::Out => "out",
        }
    }
}

/// A chord's roman numeral and how well it fits a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    /// Roman numeral with accidental and suffix, such as "ii", "V7", "bVII" or "vii°".
    pub numeral: String,
    pub func: Func,
}

fn all_in(tones: &[i32], set: &[i32]) -> bool {
    tones.iter().all(|t| set.contains(t))
}

/// Analyse a chord against a key.
///
/// - `InKey`: every tone is in the scale. In a minor key the harmonic minor also counts, so the
///   major V and V7 everybody plays are in key.
/// - `Borrowed`: every tone is in the parallel major or minor scale, or the root is in the scale
///   but a tone is not (secondary dominants and the like).
/// - `Out`: anything else.
///
/// A slash `bass` that is not a chord tone (F/G) counts as one more tone. `None` or a negative
/// value means no slash bass.
pub fn analyze(
    root: i32,
    type_index: usize,
    key: i32,
    mode_n: usize,
    bass: Option<i32>,
) -> Analysis {
    let chord = chord_type(type_index);
    let mut tones: Vec<i32> = chord.intervals.iter().map(|i| pc(root + i)).collect();
    if let Some(b) = bass.filter(|b| *b >= 0) {
        tones.push(pc(b));
    }
    let scale = scale(key, mode_n);
    let func = if all_in(&tones, &scale)
        || (mode_n == MODE_AEOLIAN && all_in(&tones, &harmonic_minor(key)))
    {
        Func::InKey
    } else {
        let major_ish = mode(mode_n).brightness <= 2;
        let parallel = self::scale(key, if major_ish { MODE_AEOLIAN } else { MODE_IONIAN });
        if all_in(&tones, &parallel) || scale.contains(&pc(root)) {
            Func::Borrowed
        } else {
            Func::Out
        }
    };

    let mut accidental = "";
    let degree = degree_of(root, key, mode_n).or_else(|| {
        // Prefer the lowered upper neighbour (bVII, bIII, bVI). Every non-scale pitch class in a
        // diatonic scale sits a semitone below some degree.
        let d = scale.iter().position(|&p| pc(p - 1) == pc(root)).map(|i| i + 1);
        if d.is_some() {
            accidental = "b";
        }
        d
    });
    let degree = degree.expect("degree lookup failed");
    let mut numeral = ROMAN[degree - 1].to_string();
    if chord.intervals[1] == 3 {
        numeral = numeral.to_lowercase();
    }
    Analysis { numeral: format!("{accidental}{numeral}{}", chord.numeral), func }
}

/// A chord name such as "Dm7".
pub fn chord_name(root: i32, type_index: usize, flats: bool) -> String {
    format!("{}{}", note_name(root, flats), chord_type(type_index).symbol)
}

#[cfg(test)]
mod tests {
    //! Translated from `tests/theory_test.lua`.
    use super::*;

    fn ti(id: &str) -> usize {
        type_index(id).unwrap()
    }

    #[test]
    fn chord_types() {
        assert_eq!(type_index("min7"), Some(8));
        assert_eq!(type_index("nope"), None);
    }

    #[test]
    fn build_notes_cases() {
        assert_eq!(build_notes(0, ti("maj"), 0, 4), [48, 52, 55], "C major root position at C-4");
        assert_eq!(build_notes(0, ti("maj"), 1, 4), [52, 55, 60], "C major first inversion");
        assert_eq!(build_notes(0, ti("maj"), 2, 4), [55, 60, 64], "C major second inversion");
        assert_eq!(build_notes(0, ti("maj"), 3, 4), [55, 60, 64], "inversion clamps");
        assert_eq!(build_notes(2, ti("min7"), 0, 4), [50, 53, 57, 60], "Dm7 at octave 4");
        assert_eq!(
            build_notes(11, ti("maj7"), 0, 9),
            [107, 111, 114, 118],
            "a chord past B-9 moves down an octave"
        );
        assert_eq!(build_notes(0, ti("add9"), 1, 4), [52, 55, 60, 62], "Cadd9 first inversion");
        assert_eq!(build_notes(0, ti("add9"), 3, 4), [62, 64, 67, 72], "Cadd9 third inversion");
        assert_eq!(build_notes(0, ti("5"), 0, 0), [0, 7], "power chord at octave 0");
    }

    #[test]
    fn scales() {
        assert_eq!(scale(0, 1), [0, 2, 4, 5, 7, 9, 11]);
        assert_eq!(scale(9, 6), [9, 11, 0, 2, 4, 5, 7]);
        assert_eq!(scale(2, 2), [2, 4, 5, 7, 9, 11, 0]);
        assert_eq!(degree_of(7, 0, 1), Some(5));
        assert_eq!(degree_of(6, 0, 1), None);
    }

    #[test]
    fn relative_major_and_flats() {
        assert_eq!(relative_major(9, 6), 0);
        assert_eq!(relative_major(2, 2), 0);
        assert_eq!(relative_major(0, 1), 0);
        assert_eq!(relative_major(11, 7), 0);
        assert!(prefers_flats(5, 1));
        assert!(!prefers_flats(7, 1));
        assert!(prefers_flats(7, 6));
        assert_eq!(note_name(10, true), "Bb");
        assert_eq!(note_name(10, false), "A#");
    }

    #[test]
    fn diatonic_chords_in_c_major() {
        let triads = ["maj", "min", "min", "maj", "maj", "min", "dim"];
        for (i, id) in triads.iter().enumerate() {
            let (root, idx) = diatonic_chord(0, 1, i + 1, false);
            assert_eq!(chord_type(idx).id, *id, "triad degree {}", i + 1);
            assert_eq!(root, scale(0, 1)[i]);
        }
        let sevenths = ["maj7", "min7", "min7", "maj7", "dom7", "min7", "m7b5"];
        for (i, id) in sevenths.iter().enumerate() {
            let (_, idx) = diatonic_chord(0, 1, i + 1, true);
            assert_eq!(chord_type(idx).id, *id, "seventh degree {}", i + 1);
        }
        for m in 1..=7 {
            for d in 1..=7 {
                diatonic_chord(5, m, d, true);
            }
        }
    }

    fn an(root: i32, id: &str, key: i32, m: usize) -> String {
        slash(root, id, key, m, None)
    }

    fn slash(root: i32, id: &str, key: i32, m: usize, bass: Option<i32>) -> String {
        let a = analyze(root, ti(id), key, m, bass);
        format!("{}|{}", a.numeral, a.func.as_str())
    }

    #[test]
    fn analysis() {
        assert_eq!(an(0, "maj", 0, 1), "I|in_key");
        assert_eq!(an(2, "min", 0, 1), "ii|in_key");
        assert_eq!(an(7, "dom7", 0, 1), "V7|in_key");
        assert_eq!(an(11, "dim", 0, 1), "vii°|in_key");
        assert_eq!(an(11, "m7b5", 0, 1), "viiø7|in_key");
        assert_eq!(an(10, "maj", 0, 1), "bVII|borrowed");
        assert_eq!(an(2, "maj", 0, 1), "II|borrowed");
        assert_eq!(an(1, "maj", 0, 1), "bII|out");
        assert_eq!(an(9, "min", 9, 6), "i|in_key");
        assert_eq!(an(7, "maj", 9, 6), "VII|in_key");
    }

    #[test]
    fn old_type_indices_are_stable() {
        let old = [
            "maj", "min", "dim", "aug", "sus2", "sus4", "maj7", "min7", "dom7", "dim7", "m7b5",
            "mmaj7", "6", "m6", "add9", "5",
        ];
        for (i, id) in old.iter().enumerate() {
            assert_eq!(chord_type(i + 1).id, *id);
        }
    }

    #[test]
    fn extended_chords() {
        assert_eq!(an(2, "m9", 0, 1), "ii9|in_key");
        assert_eq!(an(2, "m11", 0, 1), "ii11|in_key");
        assert_eq!(an(0, "maj9", 0, 1), "Imaj9|in_key");
        assert_eq!(an(7, "13", 0, 1), "V13|in_key");
        assert_eq!(an(7, "9sus4", 0, 1), "V9sus4|in_key");
        assert_eq!(an(5, "maj7#11", 0, 1), "IVmaj7#11|in_key");
        assert_eq!(an(4, "7b9", 9, 6), "V7b9|in_key");
        assert_eq!(an(7, "7b9", 0, 1), "V7b9|borrowed");
        assert_eq!(an(4, "m9", 0, 1), "iii9|borrowed");
        assert_eq!(an(9, "madd9", 0, 1), "viadd9|in_key");
        for (i, c) in CHORD_TYPES.iter().enumerate() {
            assert!(c.intervals.windows(2).all(|w| w[1] > w[0]), "{} intervals ascend", c.id);
            assert_eq!(type_index(c.id), Some(i + 1), "{} id is unique", c.id);
        }
    }

    #[test]
    fn slash_bass_counts_as_a_tone() {
        assert_eq!(slash(5, "maj", 0, 1, Some(7)), "IV|in_key");
        assert_eq!(slash(5, "maj", 0, 1, Some(6)), "IV|borrowed");
        assert_eq!(slash(5, "maj", 0, 1, Some(-1)), "IV|in_key");
        assert_eq!(an(4, "maj", 9, 6), "V|in_key");
        assert_eq!(an(4, "dom7", 9, 6), "V7|in_key");
        assert_eq!(an(9, "mmaj7", 9, 6), "imMaj7|in_key");
        assert_eq!(an(4, "maj", 9, 2), "V|borrowed");
        assert_eq!(harmonic_minor(9), [9, 11, 0, 2, 4, 5, 8]);
        assert_eq!(an(0, "aug", 0, 1), "I+|borrowed");
        assert_eq!(chord_name(2, ti("min7"), false), "Dm7");
        assert_eq!(chord_name(10, ti("maj"), true), "Bb");
    }
}
