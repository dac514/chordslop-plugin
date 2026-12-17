//! Presets: 4x4 chord palettes written as scale degrees, so they render into any key and mode.
//! Port of `src/presets.lua`. The factory data is generated from the Lua tool into
//! `presets/factory.rs` by `tools/gen_presets.lua`.
//!
//! Every factory preset stays inside its key (minor presets may use the harmonic-minor V), and
//! no two pads of a factory preset play the same notes, in any key. The tests check both.

use crate::pads::{self, Pad};
use crate::theory;
use std::borrow::Cow;

mod factory;
pub mod user;
pub use factory::FACTORY;

/// One pad of a preset, relative to a key and mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresetPad {
    /// Scale degree, 1 to 7.
    pub d: u8,
    /// Accidental on the root: -1 flat, +1 sharp.
    pub a: i8,
    /// Chord type id. `None` is the diatonic chord, or major when the root is altered.
    pub t: Option<&'static str>,
    /// The diatonic seventh instead of the triad.
    pub s: bool,
    /// 9, 11 or 13 for the diatonic ninth, eleventh or thirteenth. The thirds are stacked in the
    /// key, so they follow the mode. When the mode has no chord type for that stack, the seventh
    /// plays.
    pub x: Option<u8>,
    /// Inversion, 0 to 3: which chord tone is lowest.
    pub i: i8,
    /// Octave offset. 0 puts the root where it lands in C (octave 4), moved by
    /// [`pads::key_offset`], so up from the tonic.
    pub o: i8,
    /// Scale degree (1 to 7) of a slash bass. `None` lets the inversion decide.
    pub b: Option<u8>,
    /// Accidental on the slash bass.
    pub ba: i8,
}

impl PresetPad {
    /// A pad spec on a degree, with everything else at its default.
    pub const fn degree(d: u8) -> Self {
        PresetPad { d, a: 0, t: None, s: false, x: None, i: 0, o: 0, b: None, ba: 0 }
    }
}

/// A preset: up to 16 pad specs, row by row. `None` leaves a pad empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    pub name: Cow<'static, str>,
    /// One line about the sound or use.
    pub desc: Cow<'static, str>,
    /// The mode the preset is written for. Loading it switches the mode.
    pub mode: Option<usize>,
    /// A user preset saved by an older ChordSlop: `o` counts from octave 4, whatever the key.
    pub legacy_octaves: bool,
    pub pads: [Option<PresetPad>; pads::COUNT],
}

/// The preset a first start loads.
pub const DEFAULT_NAME: &str = "Diatonic: triads + sevenths";

/// A factory preset by its exact name.
pub fn find(name: &str) -> Option<&'static Preset> {
    FACTORY.iter().find(|p| p.name == name)
}

pub fn default() -> &'static Preset {
    find(DEFAULT_NAME).expect("default preset missing")
}

pub fn names() -> Vec<&'static str> {
    FACTORY.iter().map(|p| p.name.as_ref()).collect()
}

/// Are the pads still the preset, rendered in this key and mode?
pub fn matches(preset: &Preset, pads: &[Pad], key: i32, mode: usize) -> bool {
    pads::all_equal(pads, &render(preset, key, mode, pads::DEFAULT_OCTAVE))
}

/// Semitones from the tonic up to the root of a pad spec: the degree in the scale (0 to 11), then
/// the accidental, which may step below the tonic or up to the next one.
fn interval(spec: &PresetPad, key: i32, mode: usize) -> i32 {
    theory::pc(theory::scale(key, mode)[spec.d as usize - 1] - key) + spec.a as i32
}

/// Turn one pad spec into a pad for a key and mode. The pad lands where the spec lands in C,
/// moved by [`pads::key_offset`], so a preset has the same shape in every key. `legacy` is the
/// old rule: every root in `base_octave + o`, whatever the key.
///
/// # Panics
/// On an unknown chord type id.
pub fn render_pad(spec: &PresetPad, key: i32, mode: usize, base_octave: i32, legacy: bool) -> Pad {
    let scale = theory::scale(key, mode);
    let d = spec.d as usize;
    let root = theory::pc(scale[d - 1] + spec.a as i32);
    let type_index = if let Some(t) = spec.t {
        theory::type_index(t).unwrap_or_else(|| panic!("unknown chord type {t}"))
    } else if spec.a != 0 {
        theory::type_index("maj").unwrap()
    } else {
        spec.x
            .and_then(|x| theory::diatonic_extended(key, mode, d, x).1)
            .unwrap_or_else(|| theory::diatonic_chord(key, mode, d, spec.s || spec.x.is_some()).1)
    };
    let bass = spec.b.map_or(pads::NO_BASS, |b| theory::pc(scale[b as usize - 1] + spec.ba as i32));
    let o = spec.o as i32;
    let octave = if legacy {
        base_octave + o
    } else {
        ((base_octave + o) * 12 + interval(spec, key, mode) + pads::key_offset(key)).div_euclid(12)
    };
    Pad::normalize(
        root as i64,
        type_index as i64,
        spec.i as i64,
        octave.clamp(pads::MIN_OCTAVE, pads::MAX_OCTAVE) as i64,
        bass as i64,
    )
}

/// Render a preset into sixteen pads. `base_octave` is normally [`pads::DEFAULT_OCTAVE`].
pub fn render(preset: &Preset, key: i32, mode: usize, base_octave: i32) -> Vec<Pad> {
    preset
        .pads
        .iter()
        .map(|spec| match spec {
            Some(s) => render_pad(s, key, mode, base_octave, preset.legacy_octaves),
            None => Pad::empty(),
        })
        .collect()
}

/// Re-render a preset into another mode while keeping each pad's register. `pads` are the preset
/// as it is on the grid now (rendered in `from_mode`, maybe transposed since). Every pad gets the
/// chord of `to_mode`. Its root moves by the shortest route from the old one, so the octave
/// carries like [`pads::transpose`].
pub fn remode(
    preset: &Preset,
    pads_now: &[Pad],
    key: i32,
    from_mode: usize,
    to_mode: usize,
    base_octave: i32,
) -> Vec<Pad> {
    let before = render(preset, key, from_mode, base_octave);
    let after = render(preset, key, to_mode, base_octave);
    (0..pads::COUNT)
        .map(|i| {
            let pad = pads_now.get(i).copied().unwrap_or_default();
            let (a, b) = (after[i], before[i]);
            if a.is_empty() || pad.is_empty() {
                return a;
            }
            let delta = (a.root - b.root + 6).rem_euclid(12) - 6;
            let absolute = pad.octave * 12 + pad.root + delta;
            let root = theory::pc(absolute);
            // The bass keeps its distance to the root of the new chord.
            let bass = if a.bass >= 0 { theory::pc(a.bass + root - a.root) } else { pads::NO_BASS };
            Pad::normalize(
                root as i64,
                a.type_index as i64,
                a.inversion as i64,
                absolute.div_euclid(12).clamp(pads::MIN_OCTAVE, pads::MAX_OCTAVE) as i64,
                bass as i64,
            )
        })
        .collect()
}

/// Spell a pitch class as a scale degree and an accidental. Notes outside the scale are the
/// flattened upper degree (bVII, bIII, ...).
fn spell(pc_value: i32, key: i32, mode: usize) -> (u8, i8) {
    if let Some(d) = theory::degree_of(pc_value, key, mode) {
        return (d as u8, 0);
    }
    let scale = theory::scale(key, mode);
    let i = scale
        .iter()
        .position(|&s| theory::pc(s - 1) == theory::pc(pc_value))
        .expect("pitch class not representable");
    (i as u8 + 1, -1)
}

/// Write one pad as a spec relative to a key and mode. Roots outside the scale are spelled as the
/// flattened upper degree. A chord that is the diatonic triad, seventh, ninth, eleventh or
/// thirteenth of its degree is written as such (no `t`), so the preset adapts to another mode.
pub fn capture_pad(pad: &Pad, key: i32, mode: usize) -> Option<PresetPad> {
    if pad.is_empty() {
        return None;
    }
    let (degree, acc) = spell(pad.root, key, mode);
    let d = degree as usize;
    let mut spec = PresetPad::degree(degree);
    spec.t = Some(theory::chord_type(pad.type_index).id);
    if acc != 0 {
        spec.a = acc;
    } else if pad.type_index == theory::diatonic_chord(key, mode, d, false).1 {
        spec.t = None;
    } else if pad.type_index == theory::diatonic_chord(key, mode, d, true).1 {
        spec.t = None;
        spec.s = true;
    } else if let Some(x) = [9u8, 11, 13]
        .into_iter()
        .find(|&x| theory::diatonic_extended(key, mode, d, x).1 == Some(pad.type_index))
    {
        spec.t = None;
        spec.x = Some(x);
    }
    spec.i = pad.inversion as i8;
    // The inverse of render_pad: the octave offset that puts the root back here.
    let placed = render_pad(&spec, key, mode, pads::DEFAULT_OCTAVE, false);
    spec.o = (pad.octave - placed.octave) as i8;
    if pad.bass >= 0 {
        let (b, ba) = spell(pad.bass, key, mode);
        spec.b = Some(b);
        spec.ba = ba;
    }
    Some(spec)
}

/// Capture the pads as a preset relative to the current key and mode, so it renders back into
/// any key.
pub fn capture(pads_now: &[Pad], key: i32, mode: usize, name: &str) -> Preset {
    Preset {
        name: Cow::Owned(name.to_string()),
        desc: Cow::Borrowed(""),
        mode: Some(mode),
        legacy_octaves: false,
        pads: std::array::from_fn(|i| {
            capture_pad(&pads_now.get(i).copied().unwrap_or_default(), key, mode)
        }),
    }
}

#[cfg(test)]
mod tests;
