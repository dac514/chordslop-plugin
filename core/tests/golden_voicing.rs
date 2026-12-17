//! Compare `voicing` and pad labels with the Lua tool. Cases from tools/golden/voicing.lua.

use chordslop_core::pads::Pad;
use chordslop_core::voicing::{Style, notes};
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("golden/voicing.json")).unwrap()
}

fn i(v: &Value) -> i32 {
    v.as_i64().unwrap() as i32
}

const MOD: i64 = 2147483647;

#[test]
fn notes_match_lua() {
    let g = golden();
    for c in g["detail"].as_array().unwrap() {
        let pad = Pad {
            root: i(&c[2]),
            type_index: i(&c[1]) as usize,
            inversion: i(&c[3]),
            octave: i(&c[5]),
            bass: i(&c[4]),
        };
        let want: Vec<i32> = c[6].as_array().unwrap().iter().map(i).collect();
        assert_eq!(notes(&pad, Style::from_index(i(&c[0]))), want, "{c}");
    }
}

#[test]
fn every_pad_matches_lua() {
    let g = golden();
    let sums = g["sums"].as_array().unwrap();
    assert_eq!(sums.len(), 3 * chordslop_core::theory::CHORD_TYPES.len());
    for c in sums {
        let style = Style::from_index(i(&c[0]));
        let type_index = i(&c[1]) as usize;
        let mut h: i64 = 7;
        for root in 0..12 {
            for inversion in 0..=3 {
                for bass in -1..=11 {
                    for octave in 0..=9 {
                        let pad = Pad { root, type_index, inversion, octave, bass };
                        for n in notes(&pad, style) {
                            h = (h * 31 + n as i64 + 1) % MOD;
                        }
                        h = (h * 31) % MOD;
                    }
                }
            }
        }
        assert_eq!(h, c[2].as_i64().unwrap(), "{c}");
    }
}

#[test]
fn labels_match_lua() {
    let g = golden();
    for c in g["labels"].as_array().unwrap() {
        let pad = Pad {
            root: i(&c[2]),
            type_index: i(&c[3]) as usize,
            inversion: i(&c[4]),
            octave: 4,
            bass: i(&c[5]),
        };
        let (name, numeral, func) = pad.label(i(&c[0]), i(&c[1]) as usize);
        assert_eq!(name, c[6].as_str().unwrap(), "{c}");
        assert_eq!(numeral, c[7].as_str().unwrap(), "{c}");
        assert_eq!(func.map_or("empty", |f| f.as_str()), c[8].as_str().unwrap(), "{c}");
    }
}
