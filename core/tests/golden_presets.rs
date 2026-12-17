//! Compare `presets` with the Lua tool. Cases from tools/golden/presets.lua.

use chordslop_core::pads::DEFAULT_OCTAVE;
use chordslop_core::presets::{FACTORY, capture, render};
use chordslop_core::theory::type_index;
use serde_json::Value;

const MOD: i64 = 2147483647;

fn mix(h: i64, v: i64) -> i64 {
    (h * 31 + v + 1000) % MOD
}

#[test]
fn renders_and_captures_match_lua() {
    let g: Value = serde_json::from_str(include_str!("golden/presets.json")).unwrap();
    let cases = g.as_array().unwrap();
    assert_eq!(cases.len(), FACTORY.len());
    for (preset, c) in FACTORY.iter().zip(cases) {
        assert_eq!(preset.name, c[0].as_str().unwrap(), "same order as Lua");
        let (mut h_render, mut h_capture) = (7i64, 7i64);
        for key in 0..12 {
            for mode in 1..=7 {
                let pads = render(preset, key, mode, DEFAULT_OCTAVE);
                for p in &pads {
                    for v in [p.root, p.type_index as i32, p.inversion, p.octave, p.bass] {
                        h_render = mix(h_render, v as i64);
                    }
                }
                for s in capture(&pads, key, mode, "x").pads {
                    match s {
                        None => h_capture = mix(h_capture, -99),
                        Some(s) => {
                            let t = s.t.and_then(type_index).unwrap_or(0) as i64;
                            for v in [
                                s.d as i64,
                                s.a as i64,
                                t,
                                s.s as i64,
                                s.x.unwrap_or(0) as i64,
                                s.i as i64,
                                s.o as i64,
                                s.b.unwrap_or(0) as i64,
                                s.ba as i64,
                            ] {
                                h_capture = mix(h_capture, v);
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(h_render, c[1].as_i64().unwrap(), "render of {}", preset.name);
        assert_eq!(h_capture, c[2].as_i64().unwrap(), "capture of {}", preset.name);
    }
}
