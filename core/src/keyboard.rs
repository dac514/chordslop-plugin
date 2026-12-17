//! Geometry of the small piano keyboard under the pad editor. Port of `src/keyboard.lua`.
//!
//! The keyboard starts on a C. White keys are `white_w` wide. A black key is `black_w` wide and
//! sits on the line between its two white keys, a little to the left or right as on a piano.

/// Is the note on a black key?
pub fn is_black(note: i32) -> bool {
    matches!(note.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

/// White keys below each pitch class within its octave (C 0, C# 1, D 1, ...).
const WHITE_INDEX: [i32; 12] = [0, 1, 1, 2, 2, 3, 4, 4, 5, 5, 6, 6];

/// Where a black key sits on its line: -1 leans left, +1 leans right.
fn lean(pc: i32) -> f32 {
    match pc {
        1 | 6 => -1.0,
        3 | 10 => 1.0,
        _ => 0.0,
    }
}

/// Number of white keys from `low` (a C) to `high`, both included.
pub fn white_count(low: i32, high: i32) -> i32 {
    (low..=high).filter(|n| !is_black(*n)).count() as i32
}

/// Horizontal extent of a key: `(x, width, black)`. `low` is the first key, a C.
pub fn key_x(note: i32, low: i32, white_w: f32, black_w: f32) -> (f32, f32, bool) {
    let rel = note - low;
    let octave = rel.div_euclid(12);
    let pc = rel.rem_euclid(12);
    let whites_before = (octave * 7 + WHITE_INDEX[pc as usize]) as f32;
    if !is_black(note) {
        return (whites_before * white_w, white_w, false);
    }
    // A black key sits on the line between the white keys around it.
    let line = whites_before * white_w;
    (line - black_w / 2.0 + lean(pc) * black_w / 6.0, black_w, true)
}

#[cfg(test)]
mod tests {
    //! Translated from `tests/keyboard_test.lua`.
    use super::*;

    #[test]
    fn keys() {
        assert!(is_black(49));
        assert!(!is_black(48));
        assert_eq!(white_count(12, 95), 49);
        assert_eq!(key_x(12, 12, 10.0, 6.0), (0.0, 10.0, false));
        assert_eq!(key_x(24, 12, 10.0, 6.0).0, 70.0);
        assert_eq!(key_x(23, 12, 10.0, 6.0).0, 60.0);
        let (cs, csw, csb) = key_x(13, 12, 10.0, 6.0);
        assert!(csb);
        assert_eq!(csw, 6.0);
        assert!(cs < 10.0 && cs + csw > 10.0, "C# sits between C and D");
        let fs = key_x(18, 12, 10.0, 6.0).0;
        assert!(fs < 40.0 && fs + 6.0 > 40.0, "F# sits between F and G");
    }

    #[test]
    fn black_keys_never_overlap() {
        for note in 12..=94 {
            if !is_black(note) {
                continue;
            }
            if let Some(other) = (note + 1..=95).find(|o| is_black(*o)) {
                let a = key_x(note, 12, 10.0, 6.0).0;
                let b = key_x(other, 12, 10.0, 6.0).0;
                assert!(a + 6.0 <= b, "black keys {note} and {other} overlap");
            }
        }
    }
}
