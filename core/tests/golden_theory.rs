//! Compare `theory` with the Lua tool, case by case. The cases come from tools/golden/theory.lua.

use chordslop_core::theory;
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("golden/theory.json")).unwrap()
}

fn i(v: &Value) -> i32 {
    v.as_i64().unwrap() as i32
}

fn u(v: &Value) -> usize {
    v.as_u64().unwrap() as usize
}

#[test]
fn build_notes_matches_lua() {
    let g = golden();
    let cases = g["build"].as_array().unwrap();
    assert!(cases.len() > 10_000);
    for c in cases {
        let want: Vec<i32> = c[4].as_array().unwrap().iter().map(i).collect();
        assert_eq!(theory::build_notes(i(&c[0]), u(&c[1]), i(&c[2]), i(&c[3])), want, "{c}");
    }
}

#[test]
fn analyze_matches_lua() {
    let g = golden();
    for c in g["analyze"].as_array().unwrap() {
        let bass = i(&c[4]);
        let a = theory::analyze(i(&c[0]), u(&c[1]), i(&c[2]), u(&c[3]), Some(bass));
        assert_eq!(a.numeral, c[5].as_str().unwrap(), "{c}");
        assert_eq!(a.func.as_str(), c[6].as_str().unwrap(), "{c}");
    }
}

#[test]
fn diatonic_extended_matches_lua() {
    let g = golden();
    for c in g["extended"].as_array().unwrap() {
        let (root, ti) = theory::diatonic_extended(i(&c[0]), u(&c[1]), u(&c[2]), u(&c[3]) as u8);
        assert_eq!(root, i(&c[4]), "{c}");
        assert_eq!(ti.unwrap_or(0), u(&c[5]), "{c}");
    }
}

#[test]
fn keys_match_lua() {
    let g = golden();
    for c in g["keys"].as_array().unwrap() {
        assert_eq!(theory::relative_major(i(&c[0]), u(&c[1])), i(&c[2]), "{c}");
        assert_eq!(theory::prefers_flats(i(&c[0]), u(&c[1])), c[3].as_bool().unwrap(), "{c}");
    }
}
