//! Compare `circle` with the Lua tool. Cases from tools/golden/circle.lua.

use chordslop_core::circle::{self, Ring};
use chordslop_core::pads::Pad;
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("golden/circle.json")).unwrap()
}

fn i(v: &Value) -> i32 {
    v.as_i64().unwrap() as i32
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}

#[test]
fn ring_chords_match_lua() {
    let g = golden();
    for c in g["rings"].as_array().unwrap() {
        let (key, mode) = (i(&c[0]), i(&c[1]) as usize);
        if s(&c[2]) == "tonic" {
            let (ring, k) = circle::tonic_slot(key, mode);
            assert_eq!((ring.as_str(), k), (s(&c[4]), i(&c[3])), "{c}");
            assert_eq!(circle::target_rotation(key, mode), c[5].as_f64().unwrap(), "{c}");
            continue;
        }
        let (outer, inner) = circle::ring_chords(key, mode);
        let rc = &if s(&c[2]) == "outer" { outer } else { inner }[i(&c[3]) as usize];
        assert_eq!(rc.root, i(&c[4]), "{c}");
        assert_eq!(rc.type_index, i(&c[5]) as usize, "{c}");
        assert_eq!(rc.numeral, s(&c[6]), "{c}");
        assert_eq!(rc.level.as_str(), s(&c[7]), "{c}");
        let outside: Vec<i32> = c[8].as_array().unwrap().iter().map(i).collect();
        assert_eq!(rc.outside, outside, "{c}");
        assert_eq!(rc.flats, c[9].as_bool().unwrap(), "{c}");
        assert_eq!(circle::ring_tooltip(rc), s(&c[10]), "{c}");
    }
}

#[test]
fn pad_levels_match_lua() {
    let g = golden();
    for c in g["pads"].as_array().unwrap() {
        let (key, mode) = (i(&c[0]), i(&c[1]) as usize);
        let pad = Pad {
            root: i(&c[2]),
            type_index: i(&c[3]) as usize,
            inversion: 0,
            octave: 4,
            bass: i(&c[4]),
        };
        let (ring, k) = circle::ring_for_pad(&pad, key, mode);
        let want_ring = if s(&c[5]) == "outer" { Ring::Outer } else { Ring::Inner };
        assert_eq!((ring, k), (want_ring, i(&c[6])), "{c}");
        assert_eq!(circle::pad_level(&pad, key, mode).as_str(), s(&c[7]), "{c}");
    }
}
