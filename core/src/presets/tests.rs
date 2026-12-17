//! Translated from `tests/presets_test.lua`, plus the preset cases of `tests/pads_test.lua`.

use super::*;
use crate::circle::{self, Level};
use crate::pads::{DEFAULT_OCTAVE, all_equal, best_fit, fit, key_delta, transpose};
use crate::theory::{Func, MODE_AEOLIAN, chord_type};
use crate::voicing::Style;

const ALL_MODES: [usize; 7] = [1, 2, 3, 4, 5, 6, 7];

fn modes_of(preset: &Preset) -> Vec<usize> {
    preset.mode.map_or(ALL_MODES.to_vec(), |m| vec![m])
}

fn r(preset: &Preset, key: i32, mode: usize) -> Vec<Pad> {
    render(preset, key, mode, DEFAULT_OCTAVE)
}

fn find_part(part: &str) -> &'static Preset {
    FACTORY.iter().find(|p| p.name.contains(part)).unwrap_or_else(|| panic!("no preset {part}"))
}

fn labels(pads: &[Pad], key: i32, mode: usize) -> String {
    pads.iter()
        .map(|p| {
            let n = p.label(key, mode).0;
            if n.is_empty() { "-".to_string() } else { n }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn descriptions_and_names() {
    assert!(FACTORY.len() >= 18);
    for p in FACTORY {
        assert!(p.desc.len() > 10, "{} has a description", p.name);
    }
    assert_eq!(names().len(), FACTORY.len());
    for w in FACTORY.windows(2) {
        assert!(w[0].name.to_lowercase() < w[1].name.to_lowercase(), "sorted: {}", w[1].name);
    }
    assert_eq!(default().name, DEFAULT_NAME);
}

#[test]
fn every_factory_pad_is_home_in_its_key() {
    for preset in FACTORY {
        for mode in modes_of(preset) {
            for key in 0..12 {
                for (i, pad) in r(preset, key, mode).iter().enumerate() {
                    if pad.is_empty() {
                        continue;
                    }
                    let (name, numeral, func) = pad.label(key, mode);
                    let level = circle::pad_level(pad, key, mode);
                    assert!(
                        func == Some(Func::InKey) && level == Level::Home,
                        "{} pad {} ({name} {numeral}) is {func:?}/{level:?} in key {key} mode {mode}",
                        preset.name,
                        i + 1
                    );
                }
            }
        }
    }
}

#[test]
fn no_two_pads_play_the_same_notes() {
    for preset in FACTORY {
        for mode in modes_of(preset) {
            for key in 0..12 {
                let rendered = r(preset, key, mode);
                for style in Style::ALL {
                    let mut seen: Vec<(Vec<i32>, usize)> = Vec::new();
                    for (i, pad) in rendered.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
                        let notes = pad.notes(style);
                        if let Some((_, first)) = seen.iter().find(|(n, _)| *n == notes) {
                            panic!(
                                "{} pad {} plays the notes of pad {} in key {key} mode {mode}, {style:?}",
                                preset.name,
                                i + 1,
                                first + 1
                            );
                        }
                        seen.push((notes, i));
                    }
                }
            }
        }
    }
}

#[test]
fn diatonic_power_and_minor() {
    let diatonic = r(default(), 0, 1);
    assert_eq!(labels(&diatonic, 0, 1), "C Dm Em F G Am Bdim - Cmaj7 Dm7 Em7 Fmaj7 G7 Am7 Bm7b5 -");
    assert!(diatonic[7].is_empty());
    let power = r(find_part("Power"), 0, 1);
    assert_eq!(chord_type(power[0].type_index).id, "5");
    assert_eq!(power[8].octave, 3, "octave offset applied");
    for i in [7, 8, 15, 16] {
        assert!(power[i - 1].is_empty(), "power pad {i} is empty");
    }
    assert_eq!(render(find_part("Power"), 0, 1, 0)[8].octave, 0, "octave offset clamps at 0");
    let minor = find_part("Minor");
    assert_eq!(minor.mode, Some(MODE_AEOLIAN));
    let am = r(minor, 9, MODE_AEOLIAN);
    assert!(labels(&am, 9, MODE_AEOLIAN).starts_with("Am Dm Em F "));
    assert_eq!(chord_type(am[7].type_index).id, "maj");
}

#[test]
fn capture_round_trip() {
    let source = r(find_part("Jazz"), 2, 1);
    let captured = capture(&source, 2, 1, "mine");
    assert_eq!(captured.name, "mine");
    assert_eq!(captured.mode, Some(1));
    let back = r(&captured, 2, 1);
    for i in 0..16 {
        assert_eq!(labels(&back[i..=i], 2, 1), labels(&source[i..=i], 2, 1), "pad {}", i + 1);
        assert_eq!((back[i].inversion, back[i].octave), (source[i].inversion, source[i].octave));
    }
    assert_eq!(r(&captured, 4, 1)[2].root, 4, "Imaj7 lands on E");
    assert_eq!(capture_pad(&Pad::empty(), 0, 1), None);
    let low = capture_pad(&Pad { root: 0, type_index: 1, inversion: 2, octave: 3, bass: -1 }, 0, 1)
        .unwrap();
    assert_eq!((low.o, low.i), (-1, 2));
    let p13 = captured.pads[12].unwrap();
    assert!(p13.s && p13.t.is_none());
    let p1 = captured.pads[0].unwrap();
    assert_eq!((p1.x, p1.t), (Some(9), None));
    assert_eq!(captured.pads[1].unwrap().x, Some(13));
    assert_eq!(captured.pads[3].unwrap().t, Some("6add9"));
    assert_eq!(labels(&r(&captured, 2, MODE_AEOLIAN)[0..1], 2, 6), "Em7b5");
    let triads = capture(&r(default(), 0, 1), 0, 1, "tri");
    let t2 = triads.pads[1].unwrap();
    assert!(t2.t.is_none() && !t2.s);
    assert_eq!(triads.pads[7], None);
}

#[test]
fn remode_cases() {
    let jazz = find_part("Jazz");
    let c_major = r(jazz, 0, 1);
    let c_minor = remode(jazz, &c_major, 0, 1, MODE_AEOLIAN, DEFAULT_OCTAVE);
    assert_eq!(
        labels(&c_minor, 0, MODE_AEOLIAN),
        "Dm7b5 Gm7 Cm9 C6add9 Ebmaj7 Abmaj9 Dm7b5 Gm7 Fm7 Bb7 Eb7sus4 Abmaj7 Dm7b5 G9sus4 Cm7 Fm9"
    );
    let green = c_minor.iter().filter(|p| p.label(0, MODE_AEOLIAN).2 == Some(Func::InKey)).count();
    assert_eq!(green, 13);
    let pop = find_part("Pop");
    let pop_minor = remode(pop, &r(pop, 0, 1), 0, 1, MODE_AEOLIAN, DEFAULT_OCTAVE);
    assert_eq!(pop_minor[4].inversion, 1);
    assert_eq!(labels(&pop_minor[7..8], 0, MODE_AEOLIAN), "Fm/G");
    let b_major = transpose(&c_major, -1);
    assert_eq!(b_major[2].octave, 3);
    let b_minor = remode(jazz, &b_major, 11, 1, MODE_AEOLIAN, DEFAULT_OCTAVE);
    assert_eq!((b_minor[2].root, b_minor[2].octave), (11, 3));
    assert_eq!(labels(&b_minor[2..3], 11, MODE_AEOLIAN), "Bm9");
    assert_eq!(b_minor[0].octave, 4);
    let cs_major = r(default(), 1, 1);
    assert_eq!(cs_major[6].root, 0);
    let cs_minor = remode(default(), &cs_major, 1, 1, MODE_AEOLIAN, DEFAULT_OCTAVE);
    assert_eq!(cs_minor[6].root, 11);
    assert_eq!(cs_minor[6].octave, cs_major[6].octave - 1);
    assert!(cs_minor[7].is_empty());
}

#[test]
fn slash_bass_specs() {
    let spec = |d, b| PresetPad { b, ..PresetPad::degree(d) };
    let slash = render_pad(&spec(4, Some(5)), 2, 1, 4, false);
    assert_eq!((slash.root, slash.bass), (7, 9));
    assert_eq!(render_pad(&PresetPad::degree(1), 2, 1, 4, false).bass, -1);
    let captured = capture_pad(&slash, 2, 1).unwrap();
    assert_eq!((captured.b, captured.ba), (Some(5), 0));
    let flat =
        capture_pad(&Pad { root: 0, type_index: 1, inversion: 0, octave: 4, bass: 10 }, 0, 1)
            .unwrap();
    assert_eq!((flat.b, flat.ba), (Some(7), -1));
    assert_eq!(render_pad(&flat, 0, 1, 4, false).bass, 10);
}

#[test]
fn extensions_follow_the_mode() {
    let ext = |d, x, key, mode| {
        let p = render_pad(&PresetPad { x: Some(x), ..PresetPad::degree(d) }, key, mode, 4, false);
        labels(&[p], key, mode)
    };
    assert_eq!(ext(2, 9, 0, 1), "Dm9");
    assert_eq!(ext(1, 9, 0, 1), "Cmaj9");
    assert_eq!(ext(5, 9, 0, 1), "G9");
    assert_eq!(ext(5, 13, 0, 1), "G13");
    assert_eq!(ext(6, 11, 0, 1), "Am11");
    assert_eq!(ext(1, 9, 9, 6), "Am9");
    assert_eq!(ext(3, 9, 0, 1), "Em7");
    assert_eq!(ext(1, 11, 0, 1), "Cmaj7");
}

#[test]
fn every_preset_round_trips_and_survives_every_mode() {
    for preset in FACTORY {
        for from in modes_of(preset) {
            for key in 0..12 {
                let rendered = r(preset, key, from);
                let again = r(&capture(&rendered, key, from, "x"), key, from);
                assert_eq!(rendered, again, "{} key {key} mode {from}", preset.name);
                for to in 1..=7 {
                    for (i, pad) in
                        remode(preset, &rendered, key, from, to, DEFAULT_OCTAVE).iter().enumerate()
                    {
                        let n = Pad::normalize(
                            pad.root as i64,
                            pad.type_index as i64,
                            pad.inversion as i64,
                            pad.octave as i64,
                            pad.bass as i64,
                        );
                        assert_eq!(*pad, n, "{} {key} {from}->{to} pad {i} invalid", preset.name);
                        if !pad.is_empty() {
                            assert!(!pad.label(key, to).0.is_empty());
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn one_place_per_key_whatever_the_route() {
    for preset in FACTORY {
        let mode = preset.mode.unwrap_or(1);
        for from in 0..12 {
            let start = r(preset, from, mode);
            for to in 0..12 {
                let moved = transpose(&start, key_delta(from, to));
                assert!(matches(preset, &moved, to, mode), "{} {from}->{to}", preset.name);
            }
        }
    }
    let epic = find("Epic heroes").unwrap();
    let in_a = r(epic, 9, MODE_AEOLIAN);
    let mut a_to_c = transpose(&in_a, key_delta(9, 0));
    assert_eq!(a_to_c[0].octave, 4);
    assert!(matches(epic, &a_to_c, 0, MODE_AEOLIAN));
    a_to_c[0].octave = 5;
    assert!(!matches(epic, &a_to_c, 0, MODE_AEOLIAN));
    a_to_c[0].octave = 4;
    assert!(matches(epic, &a_to_c, 0, MODE_AEOLIAN));
    let in_c = r(epic, 0, MODE_AEOLIAN);
    let in_g = r(epic, 7, MODE_AEOLIAN);
    assert_eq!(in_c[0].octave * 12 + in_c[0].root, 48);
    assert_eq!(in_g[0].octave * 12 + in_g[0].root, 43);
    assert_eq!(in_g[10].octave * 12 + in_g[10].root, 48 + 10 - 5);
}

#[test]
fn capture_is_the_inverse_of_render() {
    for preset in FACTORY {
        let mode = preset.mode.unwrap_or(1);
        for key in 0..12 {
            let pads = r(preset, key, mode);
            let captured = capture(&pads, key, mode, "x");
            assert!(matches(&captured, &pads, key, mode), "{} in {key}", preset.name);
            let other = (key + 5) % 12;
            assert!(all_equal(&r(&captured, other, mode), &r(preset, other, mode)));
        }
    }
    let epic = find("Epic heroes").unwrap();
    let mut high = r(epic, 9, MODE_AEOLIAN);
    high[0].octave += 1;
    assert_eq!(capture(&high, 9, MODE_AEOLIAN, "high").pads[0].unwrap().o, 1);
}

#[test]
fn remode_of_an_unedited_preset_is_the_preset() {
    for preset in FACTORY {
        for key in 0..12 {
            for from in 1..=7 {
                for to in 1..=7 {
                    let moved =
                        remode(preset, &r(preset, key, from), key, from, to, DEFAULT_OCTAVE);
                    assert!(matches(preset, &moved, key, to), "{} {key} {from}->{to}", preset.name);
                }
            }
        }
    }
}

#[test]
fn legacy_octaves() {
    let mut pads = [None; 16];
    pads[0] = Some(PresetPad::degree(1));
    pads[1] = Some(PresetPad { o: 1, ..PresetPad::degree(3) });
    let legacy =
        Preset { name: "old".into(), desc: "".into(), mode: None, legacy_octaves: true, pads };
    let old_a = r(&legacy, 9, MODE_AEOLIAN);
    assert_eq!((old_a[0].octave, old_a[1].octave), (4, 5));
}

#[test]
fn longest_pad_name_fits() {
    let mut longest = String::new();
    for preset in FACTORY {
        for mode in modes_of(preset) {
            for key in 0..12 {
                for pad in r(preset, key, mode) {
                    let name = pad.label(key, mode).0;
                    if name.len() > longest.len() {
                        longest = name;
                    }
                }
            }
        }
    }
    assert!(longest.len() <= 12, "{longest}");
}

#[test]
fn fit_with_presets() {
    // From tests/pads_test.lua.
    let pop = r(find_part("Pop"), 0, 1);
    assert_eq!(fit(&pop, 0, 1), (16, 16));
    assert_eq!(fit(&pop, 9, 1).0, 0);
    assert_eq!(best_fit(&pop, 9, 1), (-3, 16));
    let moved = transpose(&pop, -3);
    assert_eq!(fit(&moved, 9, 1).0, 16);
    assert_eq!(best_fit(&moved, 9, 1).0, 0);
    let power = r(find_part("Power"), 0, 1);
    assert_eq!(fit(&power, 0, 1).1, 12);
    assert_eq!(fit(&power, 9, 1).0, 6);
    for d in -5..=6 {
        assert_eq!(fit(&transpose(&power, d), (9 + d).rem_euclid(12), 1).0, 6, "delta {d}");
    }
}
