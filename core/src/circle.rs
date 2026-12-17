//! Circle-of-fifths geometry: positions on the circle, where the labels sit for a rotation, which
//! seven positions are in key, and the easing used when the circle turns. Port of
//! `src/circle.lua`.
//!
//! Positions `k` run 0 to 11 clockwise from 12 o'clock: C G D A E B F# C# G# D# A# F. Angles
//! are degrees clockwise from 12 o'clock. `rotation` is added to every position, so a rotation of
//! -30 moves position 1 (G) to the top.

use crate::pads::Pad;
use crate::theory::{self, Func, MODE_AEOLIAN, pc};
use crate::voicing;

/// Pitch class at each position, position 0 first.
pub const FIFTHS: [i32; 12] = [0, 7, 2, 9, 4, 11, 6, 1, 8, 3, 10, 5];
pub const POSITIONS: i32 = 12;
pub const STEP_DEG: f64 = 30.0;

/// How close a chord is to the key on the circle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// The chords of the key.
    Home,
    /// One step outside the key: it changes one note.
    Near,
    /// Far from the key.
    Far,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Home => "home",
            Level::Near => "near",
            Level::Far => "far",
        }
    }
}

/// The two rings of chord labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ring {
    /// Major chords.
    Outer,
    /// Relative minors, and the diminished degree.
    Inner,
}

impl Ring {
    pub fn as_str(self) -> &'static str {
        match self {
            Ring::Outer => "outer",
            Ring::Inner => "inner",
        }
    }
}

/// The position (0 to 11) of a pitch class.
pub fn position_of(pc_value: i32) -> i32 {
    let p = pc(pc_value);
    FIFTHS.iter().position(|&f| f == p).expect("unreachable") as i32
}

/// Major chord root on the outer ring at position `k`.
pub fn major_at(k: i32) -> i32 {
    FIFTHS[k.rem_euclid(POSITIONS) as usize]
}

/// Relative minor root on the inner ring at position `k`.
pub fn minor_at(k: i32) -> i32 {
    pc(major_at(k) + 9)
}

/// Sizes of the circle drawing for a square canvas of side `size`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub size: f64,
    pub cx: f64,
    pub cy: f64,
    /// Radius of the outer label ring.
    pub r_outer: f64,
    /// Radius of the inner label ring.
    pub r_inner: f64,
    /// Outer edge of the disc.
    pub r_edge: f64,
    /// Radius of the empty centre.
    pub r_hole: f64,
    pub btn_w: f64,
    pub btn_h: f64,
    pub btn_w_inner: f64,
    pub btn_h_inner: f64,
    pub center_w: f64,
    pub center_h: f64,
}

impl Layout {
    pub fn new(size: f64) -> Self {
        Layout {
            size,
            cx: size / 2.0,
            cy: size / 2.0,
            r_outer: size * 0.42,
            r_inner: size * 0.27,
            r_edge: size * 0.49,
            r_hole: size * 0.15,
            btn_w: (size * 0.135).floor(),
            btn_h: 22.0,
            btn_w_inner: (size * 0.115).floor(),
            btn_h_inner: 20.0,
            center_w: (size * 0.19).floor(),
            center_h: 26.0,
        }
    }

    /// Top-left corner of a label so that it is centred on its position, rounded like Lua.
    pub fn origin(&self, k: i32, ring: Ring, rotation_deg: f64) -> (i32, i32) {
        let (r, w, h) = match ring {
            Ring::Outer => (self.r_outer, self.btn_w, self.btn_h),
            Ring::Inner => (self.r_inner, self.btn_w_inner, self.btn_h_inner),
        };
        let (x, y) = self.point(k, r, rotation_deg);
        ((x - w / 2.0 + 0.5).floor() as i32, (y - h / 2.0 + 0.5).floor() as i32)
    }

    /// The centre of position `k` at radius `r`, for drawing.
    pub fn point(&self, k: i32, r: f64, rotation_deg: f64) -> (f64, f64) {
        let a = angle_deg(k, rotation_deg).to_radians();
        (self.cx + r * a.sin(), self.cy - r * a.cos())
    }

    /// Top-left corner of the centre label.
    pub fn center_origin(&self) -> (i32, i32) {
        (
            (self.cx - self.center_w / 2.0 + 0.5).floor() as i32,
            (self.cy - self.center_h / 2.0 + 0.5).floor() as i32,
        )
    }
}

/// Degrees clockwise from 12 o'clock for position `k`.
pub fn angle_deg(k: i32, rotation_deg: f64) -> f64 {
    k as f64 * STEP_DEG + rotation_deg
}

/// Ring and position of the tonic chord. Major tonics sit on the outer ring, minor and
/// diminished ones on the inner ring (C minor sits under Eb).
pub fn tonic_slot(key: i32, mode: usize) -> (Ring, i32) {
    let (root, type_index) = theory::diatonic_chord(key, mode, 1, false);
    // Diatonic triads always have a third.
    ring_for_type(root, type_index).expect("tonic has a third")
}

/// The rotation that puts the tonic chord at 12 o'clock, under the marker.
pub fn target_rotation(key: i32, mode: usize) -> f64 {
    -STEP_DEG * tonic_slot(key, mode).1 as f64
}

/// The signed shortest way round from one rotation to another, in (-180, 180].
pub fn shortest_delta(from_deg: f64, to_deg: f64) -> f64 {
    let d = (to_deg - from_deg).rem_euclid(360.0);
    if d > 180.0 { d - 360.0 } else { d }
}

/// Cubic ease in-out, from 0 to 1.
pub fn ease(t: f64) -> f64 {
    if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else if t < 0.5 {
        4.0 * t * t * t
    } else {
        let u = -2.0 * t + 2.0;
        1.0 - u * u * u / 2.0
    }
}

/// The rotation at `frame` of `frames`.
pub fn tween(from_deg: f64, to_deg: f64, frame: i32, frames: i32) -> f64 {
    if frames <= 0 || frame >= frames {
        return to_deg;
    }
    from_deg + (to_deg - from_deg) * ease(frame as f64 / frames as f64)
}

/// The first column of the home window for a key and mode. The seven chords of a key sit in
/// three neighbouring columns (IV I V of the parent major key, with their relative minors inside)
/// plus the diminished chord, inside the next column on the inner ring.
pub fn diatonic_span(key: i32, mode: usize) -> i32 {
    (position_of(key) - theory::mode(mode).brightness).rem_euclid(POSITIONS)
}

/// The angle of the first home column, in circle space. This is the value the wedge tweens.
pub fn wedge_deg(key: i32, mode: usize) -> f64 {
    diatonic_span(key, mode) as f64 * STEP_DEG
}

/// The angles bounding a seven-position wedge that starts at `start_deg`.
pub fn wedge_arc_deg(start_deg: f64) -> (f64, f64) {
    (start_deg - STEP_DEG / 2.0, start_deg + 6.0 * STEP_DEG + STEP_DEG / 2.0)
}

/// The angles bounding the in-key wedge, in unrotated circle space.
pub fn span_arc_deg(k_start: i32) -> (f64, f64) {
    wedge_arc_deg(k_start as f64 * STEP_DEG)
}

/// How far a ring slot is from home. `rel` counts columns clockwise from the first home column.
///
/// - Home: the three home columns, and the diminished chord on the inner ring of the fourth. In
///   minor (Aeolian) the major V is home as well: it is the dominant of harmonic minor.
/// - Near: one column outside the window on either side. These are the chords of the two
///   closely related keys that this key lacks, so each one changes one note.
/// - Far: everything else.
pub fn slot_level(rel: i32, ring: Ring, mode: usize) -> Level {
    let rel = rel.rem_euclid(POSITIONS);
    if rel <= 2 || (ring == Ring::Inner && rel == 3) {
        return Level::Home;
    }
    if ring == Ring::Outer && rel == 5 && mode == MODE_AEOLIAN {
        return Level::Home;
    }
    if rel == 11 || (ring == Ring::Outer && rel == 3) {
        return Level::Near;
    }
    Level::Far
}

/// The level of the ring slot at position `k` for a key and mode.
pub fn level_at(k: i32, ring: Ring, key: i32, mode: usize) -> Level {
    slot_level(k - diatonic_span(key, mode), ring, mode)
}

/// The ring slot for a chord with a third. Major-flavoured chords go on the outer ring at the
/// root. Minor and diminished ones go on the inner ring, where the root is the relative minor.
/// Chords without a third (5, sus2, sus4) give `None`.
pub fn ring_for_type(root: i32, type_index: usize) -> Option<(Ring, i32)> {
    let intervals = theory::chord_type(type_index).intervals;
    if intervals.contains(&4) {
        Some((Ring::Outer, position_of(root)))
    } else if intervals.contains(&3) {
        Some((Ring::Inner, position_of(root + 3)))
    } else {
        None
    }
}

/// The ring label a pad lights. A chord without a third fits both the major and the minor chord
/// on its root, so it lights the one closer to home (D5 in C major lights Dm, D5 in D major
/// lights D).
pub fn ring_for_pad(pad: &Pad, key: i32, mode: usize) -> (Ring, i32) {
    if let Some(slot) = ring_for_type(pad.root, pad.type_index) {
        return slot;
    }
    let ko = position_of(pad.root);
    let ki = position_of(pad.root + 3);
    if level_at(ki, Ring::Inner, key, mode) < level_at(ko, Ring::Outer, key, mode) {
        (Ring::Inner, ki)
    } else {
        (Ring::Outer, ko)
    }
}

/// The level of a pad: the level of the ring label it lights. A chord on a home slot with a note
/// outside the key (Bm on the B° slot of C major, Gmaj7 on the V slot of C minor, a slash bass
/// outside the key) is only near.
pub fn pad_level(pad: &Pad, key: i32, mode: usize) -> Level {
    let (ring, k) = ring_for_pad(pad, key, mode);
    let level = level_at(k, ring, key, mode);
    let bass = voicing::has_bass(pad).then_some(pad.bass);
    if level == Level::Home
        && theory::analyze(pad.root, pad.type_index, key, mode, bass).func != Func::InKey
    {
        return Level::Near;
    }
    level
}

/// The chord shown at one ring position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingChord {
    pub root: i32,
    /// 1-based chord type.
    pub type_index: usize,
    /// Roman numeral relative to the key.
    pub numeral: String,
    /// How far the slot is from home.
    pub level: Level,
    /// Pitch classes of the chord that are not in the key.
    pub outside: Vec<i32>,
    /// Spell the root with a flat (the flat side of the circle from the tonic).
    pub flats: bool,
}

/// The chords at each ring position for a key and mode: majors outside, relative minors inside.
/// The diminished degree replaces the minor on the inner ring. Returns `(outer, inner)`, each
/// indexed by position `k`.
pub fn ring_chords(key: i32, mode: usize) -> (Vec<RingChord>, Vec<RingChord>) {
    let maj = theory::type_index("maj").unwrap();
    let min = theory::type_index("min").unwrap();
    let mut diatonic = [0usize; 12];
    for degree in 1..=7 {
        let (root, type_index) = theory::diatonic_chord(key, mode, degree, false);
        diatonic[root as usize] = type_index;
    }
    let scale = theory::scale(key, mode);
    let chord = |root: i32, type_index: usize, flats: bool, k: i32, ring: Ring| RingChord {
        root,
        type_index,
        numeral: theory::analyze(root, type_index, key, mode, None).numeral,
        level: level_at(k, ring, key, mode),
        outside: theory::chord_type(type_index)
            .intervals
            .iter()
            .map(|i| pc(root + i))
            .filter(|p| !scale.contains(p))
            .collect(),
        flats,
    };
    let tonic = position_of(key);
    let key_flats = theory::prefers_flats(key, mode);
    let mut outer = Vec::with_capacity(12);
    let mut inner = Vec::with_capacity(12);
    for k in 0..POSITIONS {
        let (opc, ipc) = (major_at(k), minor_at(k));
        // Positions 1 to 5 clockwise from the tonic are the sharp side, 7 to 11 the flat side.
        // The tritone follows the key's own preference.
        let steps = (k - tonic).rem_euclid(POSITIONS);
        let flats = steps >= 7 || (steps == 6 && key_flats);
        outer.push(chord(opc, maj, flats, k, Ring::Outer));
        let d = diatonic[ipc as usize];
        let inner_type = if d != 0 && d != maj { d } else { min };
        inner.push(chord(ipc, inner_type, flats, k, Ring::Inner));
    }
    (outer, inner)
}

/// The tooltip for a ring label.
pub fn ring_tooltip(chord: &RingChord) -> String {
    let uses = chord
        .outside
        .iter()
        .map(|p| theory::note_name(*p, chord.flats))
        .collect::<Vec<_>>()
        .join(" and ");
    let n = &chord.numeral;
    match chord.level {
        Level::Home if !chord.outside.is_empty() => {
            format!("{n}: home in minor. The usual dominant, with {uses} from harmonic minor.")
        }
        Level::Home => format!("{n}: in the key."),
        Level::Near => {
            format!("{n}: next door. One step from the key, it changes one note: {uses}.")
        }
        Level::Far => format!("{n}: far from home. It uses {uses}."),
    }
}

#[cfg(test)]
mod tests {
    //! Translated from `tests/circle_test.lua`.
    use super::*;
    use crate::theory::{chord_type, note_name, type_index};

    #[test]
    fn positions() {
        assert_eq!(position_of(0), 0);
        assert_eq!(position_of(7), 1);
        assert_eq!(position_of(5), 11);
        assert_eq!(major_at(13), 7);
        assert_eq!(minor_at(0), 9);
        assert_eq!(minor_at(1), 4);
    }

    #[test]
    fn layout() {
        let l = Layout::new(340.0);
        let o = l.origin(0, Ring::Outer, 0.0);
        assert_eq!(o.0, (l.cx - l.btn_w / 2.0 + 0.5).floor() as i32);
        assert_eq!(o.1, (l.cy - l.r_outer - l.btn_h / 2.0 + 0.5).floor() as i32);
        let east = l.origin(3, Ring::Outer, 0.0);
        assert!(east.0 as f64 > l.cx && (east.1 as f64 + l.btn_h / 2.0 - l.cy).abs() <= 1.0);
        assert_eq!(l.origin(1, Ring::Outer, -30.0), o);
        assert!(l.origin(0, Ring::Inner, 0.0).1 > o.1);
        assert_eq!(l.center_origin().0, (l.cx - l.center_w / 2.0 + 0.5).floor() as i32);
    }

    #[test]
    fn rotation() {
        assert_eq!(target_rotation(0, 1), 0.0);
        assert_eq!(target_rotation(7, 1), -30.0);
        assert_eq!(target_rotation(5, 1), -330.0);
        assert_eq!(target_rotation(9, 6), 0.0);
        assert_eq!(target_rotation(0, 6), -270.0);
        assert_eq!(target_rotation(0, 2), -270.0);
        assert_eq!(tonic_slot(0, 7), (Ring::Inner, 9));
        assert_eq!(shortest_delta(350.0, 10.0), 20.0);
        assert_eq!(shortest_delta(10.0, 350.0), -20.0);
        assert_eq!(shortest_delta(0.0, 180.0), 180.0);
        assert_eq!(shortest_delta(0.0, -330.0), 30.0);
    }

    #[test]
    fn easing() {
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
        assert!((ease(0.5) - 0.5).abs() < 1e-9);
        let values: Vec<f64> = (1..=20).map(|i| ease(i as f64 / 20.0)).collect();
        assert!(values.windows(2).all(|w| w[1] >= w[0]));
        assert_eq!(tween(0.0, 90.0, 12, 12), 90.0);
        assert_eq!(tween(0.0, 90.0, 0, 12), 0.0);
        assert_eq!(tween(0.0, 90.0, 5, 0), 90.0);
    }

    #[test]
    fn spans_and_wedges() {
        assert_eq!(diatonic_span(0, 1), 11);
        assert_eq!(diatonic_span(0, 4), 0);
        assert_eq!(diatonic_span(9, 6), 11);
        assert_eq!(diatonic_span(0, 7), 6);
        assert_eq!(span_arc_deg(11), (315.0, 525.0));
        assert_eq!(wedge_deg(0, 1), 330.0);
        assert_eq!(wedge_deg(0, 4), 0.0);
        assert_eq!(wedge_arc_deg(90.0), (75.0, 285.0));
    }

    #[test]
    fn slot_levels() {
        assert_eq!(slot_level(0, Ring::Outer, 1), Level::Home);
        assert_eq!(slot_level(2, Ring::Outer, 1), Level::Home);
        assert_eq!(slot_level(3, Ring::Inner, 1), Level::Home);
        assert_eq!(slot_level(3, Ring::Outer, 1), Level::Near);
        assert_eq!(slot_level(11, Ring::Outer, 1), Level::Near);
        assert_eq!(slot_level(11, Ring::Inner, 1), Level::Near);
        assert_eq!(slot_level(4, Ring::Inner, 1), Level::Far);
        assert_eq!(slot_level(5, Ring::Outer, 1), Level::Far);
        assert_eq!(slot_level(5, Ring::Outer, 6), Level::Home);
        assert_eq!(slot_level(-1, Ring::Outer, 1), Level::Near);
    }

    fn levels(key: i32, mode: usize) -> (String, String) {
        let (o, i) = ring_chords(key, mode);
        let mut home = Vec::new();
        let mut near = Vec::new();
        for c in o.iter().chain(i.iter()) {
            let suffix = match chord_type(c.type_index).id {
                "min" => "m",
                "dim" => "°",
                _ => "",
            };
            let name = format!("{}{suffix}", note_name(c.root, c.flats));
            match c.level {
                Level::Home => home.push(name),
                Level::Near => near.push(name),
                Level::Far => {}
            }
        }
        (home.join(" "), near.join(" "))
    }

    #[test]
    fn ring_levels() {
        assert_eq!(levels(0, 1), ("C G F Am Em B° Dm".into(), "D Bb Gm".into()));
        assert_eq!(levels(0, 6), ("G Ab Eb Bb Fm Cm Gm D°".into(), "Db F Bbm".into()));
        assert_eq!(levels(9, 6).0, "C G E F Am Em B° Dm");
    }

    #[test]
    fn ring_chords_and_tooltips() {
        let (outer, inner) = ring_chords(0, 1);
        assert_eq!(outer[0].numeral, "I");
        assert_eq!(outer[1].numeral, "V");
        assert_eq!(outer[11].numeral, "IV");
        assert_eq!(outer[2].numeral, "II");
        assert_eq!(outer[6].numeral, "bV");
        assert_eq!(inner[0].numeral, "vi");
        assert_eq!(inner[1].numeral, "iii");
        assert_eq!(inner[2].numeral, "vii°");
        assert_eq!(chord_type(inner[2].type_index).id, "dim");
        assert_eq!(inner[11].numeral, "ii");
        assert!(outer[0].outside.is_empty());
        assert_eq!(outer[2].outside[0], 6);
        assert_eq!(ring_tooltip(&outer[0]), "I: in the key.");
        assert_eq!(
            ring_tooltip(&outer[2]),
            "II: next door. One step from the key, it changes one note: F#."
        );
        assert_eq!(ring_tooltip(&outer[8]), "bVI: far from home. It uses Ab and Eb.");
        let (cmin, _) = ring_chords(0, 6);
        assert_eq!(
            ring_tooltip(&cmin[1]),
            "V: home in minor. The usual dominant, with B from harmonic minor."
        );
        assert!(outer[10].flats);
        assert!(!outer[1].flats);
        assert!(!outer[6].flats);
        let (fo, _) = ring_chords(5, 1);
        assert!(fo[5].flats);
        assert!(!fo[11].flats);
        assert!(!fo[0].flats);
    }

    fn pad(root: i32, id: &str) -> Pad {
        Pad { root, type_index: type_index(id).unwrap(), inversion: 0, octave: 4, bass: -1 }
    }

    #[test]
    fn pads_on_the_circle() {
        let slot = |p: Pad, key, mode| {
            let (r, k) = ring_for_pad(&p, key, mode);
            format!("{}{k}", r.as_str())
        };
        assert_eq!(slot(pad(7, "maj"), 0, 1), "outer1");
        assert_eq!(slot(pad(9, "min"), 0, 1), "inner0");
        assert_eq!(slot(pad(11, "dim"), 0, 1), "inner2");
        assert_eq!(slot(pad(0, "dom7"), 0, 1), "outer0");
        assert_eq!(slot(pad(2, "5"), 0, 1), "inner11");
        assert_eq!(slot(pad(2, "5"), 2, 1), "outer2");
        assert_eq!(slot(pad(7, "sus4"), 0, 1), "outer1");
        assert_eq!(pad_level(&pad(2, "5"), 0, 1), Level::Home);
        assert_eq!(pad_level(&pad(4, "5"), 0, 1), Level::Home);
        assert_eq!(pad_level(&pad(2, "maj"), 0, 1), Level::Near);
        assert_eq!(pad_level(&pad(2, "dom7"), 0, 1), Level::Near);
        assert_eq!(pad_level(&pad(11, "min"), 0, 1), Level::Near);
        assert_eq!(pad_level(&pad(8, "maj"), 0, 1), Level::Far);
        assert_eq!(pad_level(&pad(7, "dom7"), 0, 6), Level::Home);
        assert_eq!(pad_level(&pad(7, "maj7"), 0, 6), Level::Near);
        assert_eq!(pad_level(&pad(2, "5"), 0, 6), Level::Near);
    }
}
