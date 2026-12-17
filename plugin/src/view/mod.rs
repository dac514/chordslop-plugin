//! The ChordSlop window, laid out like the Renoise dialog (`src/ui.lua`): the header with key,
//! mode and presets; the circle of fifths on the left; the pads, the pad editor and the voicing
//! on the right; the MIDI footer.
//!
//! The view reads a [`Model`] and returns [`Action`]s. It holds no plugin types, so the render
//! test can draw it without a host.

mod keys;
pub mod theme;
mod wheel;
mod widgets;

use crate::held::{Chord, SLOT_CENTER, SLOT_RING};
use chordslop_core::circle::{self, Level, Ring, RingChord};
use chordslop_core::colors::Palette;
use chordslop_core::input::{self, Layout};
use chordslop_core::pads::{self, COUNT, Pad};
use chordslop_core::presets::{self, user::UserPresets};
use chordslop_core::session::{MAX_LOW_NOTE, Session};
use chordslop_core::theory::{self, CHORD_TYPES, MODES, NOTE_NAMES_SHARP};
use chordslop_core::voicing::Style;
use egui::{Align2, Color32, Rect, Ui, pos2, vec2};
use theme::*;
use widgets::{CTRL_H, Row};

/// The window size, in logical pixels.
pub const WIDTH: f32 = 1016.0;
pub const HEIGHT: f32 = 585.0;

const MARGIN: f32 = 12.0;
const GAP: f32 = 8.0;
const SPACING: f32 = 4.0;
const PANEL_GAP: f32 = 16.0;
const PAD_W: f32 = 122.0;
const PAD_H: f32 = 59.0;
const PAD_GAP: f32 = 6.0;
const LABEL_H: f32 = 18.0;
const GRID_W: f32 = 4.0 * PAD_W + 3.0 * PAD_GAP;
const CIRCLE: f32 = 454.0;
const CIRCLE_W: f32 = CIRCLE + 2.0 * GAP;
const EDITOR_W: f32 = GRID_W - 2.0 * GAP;
const EDITOR_LABEL_W: f32 = 30.0;
const EDITOR_CTRL_W: f32 = 112.0;
/// Pad names longer than this use a smaller bold font so they fit the pad.
const BIG_NAME_MAX: usize = 8;
const ANIM_SECONDS: f64 = 0.3;

const KEY_ITEMS: [&str; 12] =
    ["C", "C# / Db", "D", "D# / Eb", "E", "F", "F# / Gb", "G", "G# / Ab", "A", "A# / Bb", "B"];

const TIP_KEY: &str = "Key: the root note everything is measured from. Changing it turns the circle and, with Transpose pads on, moves every pad along.";
const TIP_TRANSPOSE: &str = "On: the pads move with the key and keep their roman numerals. Off: the pads keep their notes, and the numerals and colours show how they fit the new key. Neither changes how many pads are in key. Use Fit pads to key for that.";
const TIP_FIT: &str = "Moves all pads together to where the most of them are in the key. The pads keep their chord types, their inversions and the distances between them.";
const TIP_FIT_DONE: &str = "Every pad is in the key, so there is nothing to fit.";
const TIP_FIT_BEST: &str = "This is the best fit: no move of all pads together puts more of them in the key. Fit pads to key never changes a single pad. To change one, select it and use the pad editor, or assign a green chord from the circle.";
const TIP_FIT_COUNT: &str = "How many pads use only notes of the key.";
const TIP_MODE: &str = "Mode: the scale built on the key (major, minor, Dorian...). It decides which chords count as in key (green) and how the circle is shaded. A preset you picked and have not edited is re-rendered in the new mode.";
const TIP_PRESET: &str = "Presets are ready-made layouts of 16 chords; pick one and it lands on the pads. Factory presets are written as scale degrees and render into the current key and mode; so do the ones you save. An asterisk after the name means the pads differ from the preset; pick the preset again to get it back.";
const TIP_LOW_NOTE: &str = "The lowest MIDI note of the controller pads; the 16 pads answer to this note and the 15 above it, arranged by the layout next to it. Default C2 (note 36) is pad 1 of bank A on an AKAI MPK mini. Or press Learn and hit that pad.";
const TIP_VOICING: &str = "How a pad's chord is spread over the keyboard.\n\nClose: the chord stacked from its root in one octave, with no bass.\nOpen: a bass note in the octave below, and the chord above it in a fixed register. Chords of four or more notes leave out the note the bass plays, so the sound stays clear, and the top note moves only a little from pad to pad.\nWide: like Open, with the fifth and the octave above the bass, for pads and strings.";
const TIP_BASS: &str = "Bass note of the selected pad. Inversion: the chord tone that the inversion puts lowest. A note here makes a slash chord, such as F/G: in Open and Wide it replaces the bass, in Close it sounds just below the chord.";
const TIP_KEYBOARD: &str = "The notes of the selected pad, or of the pads that sound right now. The bass is amber. An arrow at either end marks notes beyond the keyboard.";
const TIP_LAYOUT: &str = "How the 16 controller notes land on the grid. Rows top to bottom: lowest note top-left. Rows bottom to top: lowest note bottom-left, like a drum machine. MPK mini banks: bank A on the top two rows and bank B below, each laid out like the controller (pads 1-4 bottom, 5-8 top).";
const TIP_CIRCLE_MODE: &str = "Play: clicking a chord on the circle just plays it. Assign: it also lands on the selected pad, then the selection moves to the next pad.";

/// What the view reads each frame.
pub struct Model<'a> {
    pub session: &'a Session,
    pub voicing: Style,
    /// One bit per sounding pad.
    pub active: u32,
    pub learn_armed: bool,
    pub user: &'a UserPresets,
}

/// What the user did this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    SetKey(i32),
    SetMode(usize),
    LoadPreset(String),
    SavePreset(String),
    DeletePreset,
    SetTranspose(bool),
    SetAnimate(bool),
    SetVoicing(Style),
    Fit,
    SetPad(usize, Pad),
    SetLayout(Layout),
    SetLowNote(i32),
    ToggleLearn,
    /// A pad pressed in the window.
    PadDown(u8),
    /// A chord of the circle pressed, in a window slot.
    ChordDown(u8, Chord),
    /// A window slot let go.
    Up(u8),
}

/// A note name as MorningDAW writes it, where MIDI note 60 is C4: "C2", "F#3".
pub fn note_label(note: i32) -> String {
    let name = NOTE_NAMES_SHARP[note.rem_euclid(12) as usize];
    format!("{name}{}", octave_label(note.div_euclid(12)))
}

/// An octave as MorningDAW numbers it. The core counts octaves from MIDI note 0 (Renoise's way),
/// so the core's octave 4 starts at MIDI note 48, which MorningDAW calls C3.
pub fn octave_label(octave: i32) -> i32 {
    octave - 1
}

/// A short chord label for a ring button: "Bb", "F#m", "B°".
fn ring_label(chord: &RingChord) -> String {
    let suffix = match theory::chord_type(chord.type_index).id {
        "min" => "m",
        "dim" => "°",
        _ => "",
    };
    format!("{}{suffix}", theory::note_name(chord.root, chord.flats))
}

/// The pad a ring chord puts on the grid.
fn ring_pad(chord: &RingChord) -> Pad {
    Pad {
        root: chord.root,
        type_index: chord.type_index,
        inversion: 0,
        octave: pads::DEFAULT_OCTAVE,
        bass: pads::NO_BASS,
    }
}

/// The colour of a level. Far and empty use the theme's button colour.
fn level_color(palette: &Palette, level: Option<Level>) -> Color32 {
    match level {
        Some(Level::Home) => rgb(palette.home),
        Some(Level::Near) => rgb(palette.near),
        _ => BUTTON,
    }
}

fn highlight(palette: &Palette, c: Color32) -> Color32 {
    rgb(palette.highlight([c.r(), c.g(), c.b()]))
}

/// The circle's turn: rotation and wedge, tweened when the key or mode changes.
#[derive(Default)]
struct Anim {
    rot: f64,
    wedge: f64,
    from: (f64, f64),
    to: (f64, f64),
    start: f64,
    running: bool,
    key_mode: Option<(i32, usize)>,
}

impl Anim {
    /// The angles to draw now. Port of `anim.go` and its timer in `src/anim.lua`.
    fn angles(&mut self, now: f64, key: i32, mode: usize, animate: bool) -> (f64, f64) {
        let target = (circle::target_rotation(key, mode), circle::wedge_deg(key, mode));
        if self.key_mode != Some((key, mode)) {
            let first = self.key_mode.is_none();
            self.key_mode = Some((key, mode));
            let dr = circle::shortest_delta(self.rot, target.0);
            // The window sits on screen at rotation + wedge: let that sum take the short way
            // round, not the wedge on its own.
            let ds = circle::shortest_delta(self.rot + self.wedge, target.0 + target.1);
            let dw = ds - dr;
            if first || !animate || (dr == 0.0 && dw == 0.0) {
                self.running = false;
                self.rot = target.0.rem_euclid(360.0);
                self.wedge = target.1.rem_euclid(360.0);
            } else {
                self.from = (self.rot, self.wedge);
                self.to = (self.rot + dr, self.wedge + dw);
                self.start = now;
                self.running = true;
            }
        }
        if self.running {
            let t = (now - self.start) / ANIM_SECONDS;
            if t >= 1.0 {
                self.running = false;
                self.rot = self.to.0.rem_euclid(360.0);
                self.wedge = self.to.1.rem_euclid(360.0);
            } else {
                let e = circle::ease(t);
                self.rot = self.from.0 + (self.to.0 - self.from.0) * e;
                self.wedge = self.from.1 + (self.to.1 - self.from.1) * e;
            }
        }
        (self.rot, self.wedge)
    }
}

/// The view's own state: what is selected and held, the circle's turn, the preset name field.
#[derive(Default)]
pub struct View {
    pub selected: usize,
    assign: bool,
    name_field: String,
    held_pad: Option<u8>,
    held_ring: Option<(Ring, i32, Pad)>,
    held_center: Option<Pad>,
    anim: Anim,
    pub status: String,
    /// The window size as the windowing layer knows it, for the status tooltip.
    pub window_size: Option<(f32, f32)>,
}

impl View {
    /// Let go of everything the mouse holds (the window is closing).
    pub fn release_all(&mut self) -> Vec<Action> {
        let mut out = Vec::new();
        if let Some(p) = self.held_pad.take() {
            out.push(Action::Up(p));
        }
        if self.held_ring.take().is_some() {
            out.push(Action::Up(SLOT_RING));
        }
        if self.held_center.take().is_some() {
            out.push(Action::Up(SLOT_CENTER));
        }
        out
    }

    /// Draw the window and collect what the user did.
    pub fn show(&mut self, ui: &mut Ui, m: &Model) -> Vec<Action> {
        let mut out = Vec::new();
        let s = m.session;
        self.selected = self.selected.min(COUNT - 1);
        // Lay out from the window itself, not from the padded panel egui puts the root in.
        let window = ui.ctx().content_rect();
        let o = window.min;
        let painter = ui.ctx().layer_painter(egui::LayerId::background());
        painter.rect_filled(window, 0.0, BG);
        let palette = Palette::new(Some(PALETTE_BASE));
        let now = ui.input(|i| i.time);
        let (rot, wedge) = self.anim.angles(now, s.key, s.mode, s.animate);
        if self.anim.running {
            ui.ctx().request_repaint();
        }

        let body_y = o.y + MARGIN + CTRL_H + GAP;
        let left_x = o.x + MARGIN;
        let right_x = left_x + CIRCLE_W + PANEL_GAP;
        self.header(ui, m, &mut out, pos2(left_x, o.y + MARGIN), right_x);
        self.circle_panel(
            ui,
            m,
            &mut out,
            &palette,
            Rect::from_min_size(pos2(left_x, body_y), vec2(CIRCLE_W, 496.0)),
            rot,
            wedge,
        );
        self.grid(ui, m, &mut out, &palette, pos2(right_x, body_y));
        let editor_y = body_y + 4.0 * (PAD_H + LABEL_H) + 3.0 * PAD_GAP + GAP;
        self.editor(
            ui,
            m,
            &mut out,
            Rect::from_min_size(pos2(right_x, editor_y), vec2(GRID_W, 140.0)),
        );
        self.pads_footer(ui, m, &mut out, pos2(right_x, editor_y + 140.0 + GAP));
        self.footer(
            ui,
            m,
            &mut out,
            pos2(left_x, o.y + HEIGHT - MARGIN - CTRL_H),
            right_x + GRID_W,
        );
        out
    }

    fn header(
        &mut self,
        ui: &mut Ui,
        m: &Model,
        out: &mut Vec<Action>,
        at: egui::Pos2,
        right_x: f32,
    ) {
        let s = m.session;
        let mut row = Row::new(at.x, at.y);
        row.label(ui, "Key", TEXT_DIM).on_hover_text(TIP_KEY);
        let items: Vec<Option<String>> = KEY_ITEMS.iter().map(|k| Some(k.to_string())).collect();
        let (pick, r) = widgets::popup(
            ui,
            "key",
            row.next(80.0),
            KEY_ITEMS[s.key as usize],
            &items,
            Some(s.key as usize),
        );
        r.on_hover_text(TIP_KEY);
        if let Some(k) = pick {
            out.push(Action::SetKey(k as i32));
        }
        let modes: Vec<Option<String>> = MODES.iter().map(|md| Some(md.name.to_string())).collect();
        let (pick, r) = widgets::popup(
            ui,
            "mode",
            row.next(124.0),
            theory::mode(s.mode).name,
            &modes,
            Some(s.mode - 1),
        );
        r.on_hover_text(TIP_MODE);
        if let Some(md) = pick {
            out.push(Action::SetMode(md + 1));
        }
        row.space(GAP);
        let cb = widgets::checkbox(ui, "transpose", pos2(row.x, row.y + 2.0), s.transpose_pads);
        row.space(18.0);
        let label = row.label(ui, "Transpose pads with key", TEXT);
        if cb.clicked() || label.clicked() {
            out.push(Action::SetTranspose(!s.transpose_pads));
        }
        cb.on_hover_text(TIP_TRANSPOSE);

        // Presets: the factory ones, then the user's after a separator.
        let mut row = Row::new(right_x, at.y);
        row.label(ui, "Preset", TEXT_DIM).on_hover_text(TIP_PRESET);
        let mut names: Vec<Option<String>> =
            presets::FACTORY.iter().map(|p| Some(p.name.to_string())).collect();
        if !m.user.is_empty() {
            names.push(None);
            names.extend(m.user.names().into_iter().map(|n| Some(n.to_string())));
        }
        let origin =
            s.preset_name.as_deref().filter(|n| presets::user::resolve(n, m.user).is_some());
        let shown = match (origin, s.dirty) {
            (Some(n), false) => n.to_string(),
            (Some(n), true) => format!("{n} *"),
            (None, _) => "(unsaved)".to_string(),
        };
        let current = origin.and_then(|n| names.iter().position(|x| x.as_deref() == Some(n)));
        let (pick, r) = widgets::popup(ui, "preset", row.next(200.0), &shown, &names, current);
        let tip = match origin.and_then(|n| presets::user::resolve(n, m.user)) {
            Some(p) => {
                let desc = if p.desc.is_empty() { "Your own preset." } else { p.desc.as_ref() };
                let mut t = format!("{}\n\n{desc}\n\n{TIP_PRESET}", p.name);
                if let Some(md) = p.mode {
                    t.push_str(&format!(
                        "\nWritten in {}; loading switches the mode.",
                        theory::mode(md).name
                    ));
                }
                t
            }
            None => TIP_PRESET.to_string(),
        };
        r.on_hover_text(tip);
        if let Some(Some(name)) = pick.and_then(|i| names.get(i)) {
            out.push(Action::LoadPreset(name.clone()));
        }
        // Save and delete, against the right edge.
        let del_w = widgets::text_width(ui, "Delete", font(SIZE)) + 16.0;
        let save_w = widgets::text_width(ui, "Save", font(SIZE)) + 16.0;
        let end = right_x + GRID_W;
        let del = Rect::from_min_size(pos2(end - del_w, at.y), vec2(del_w, CTRL_H));
        let save =
            Rect::from_min_size(pos2(del.left() - SPACING - save_w, at.y), vec2(save_w, CTRL_H));
        let field =
            Rect::from_min_size(pos2(save.left() - SPACING - 120.0, at.y), vec2(120.0, CTRL_H));
        widgets::textfield(ui, field, &mut self.name_field, "")
            .on_hover_text("Name for saving the current pads as your own preset");
        if widgets::button(ui, "save", save, "Save", None, font(SIZE), true)
            .on_hover_text("Save the current pads as a preset of yours. It is stored relative to the key, so it follows key changes like the factory ones.")
            .clicked()
        {
            let name = self.name_field.trim().to_string();
            let name = if name.is_empty() { format!("Preset {}", m.user.len() + 1) } else { name };
            out.push(Action::SavePreset(name));
        }
        let deletable =
            origin.is_some_and(|n| presets::find(n).is_none() && m.user.find(n).is_some());
        if widgets::button(ui, "delete", del, "Delete", None, font(SIZE), deletable)
            .on_hover_text("Delete the chosen preset of yours (factory presets cannot be deleted)")
            .clicked()
        {
            out.push(Action::DeletePreset);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn circle_panel(
        &mut self,
        ui: &mut Ui,
        m: &Model,
        out: &mut Vec<Action>,
        palette: &Palette,
        rect: Rect,
        rot: f64,
        wedge: f64,
    ) {
        let s = m.session;
        widgets::group(ui, rect);
        let origin = rect.min + vec2(GAP, GAP);
        let layout = circle::Layout::new(CIRCLE as f64);
        wheel::draw(ui.painter(), origin, &layout, palette, s.mode, rot, wedge);
        let (outer, inner) = circle::ring_chords(s.key, s.mode);
        let (tonic_ring, tonic_k) = circle::tonic_slot(s.key, s.mode);

        // Ring buttons lit by sounding pads show that pad's level.
        let lit_by_pads = |ring: Ring, k: i32| -> Option<Level> {
            s.pads.iter().enumerate().find_map(|(i, p)| {
                (m.active & (1 << i) != 0
                    && !p.is_empty()
                    && circle::ring_for_pad(p, s.key, s.mode) == (ring, k))
                    .then(|| circle::pad_level(p, s.key, s.mode))
            })
        };

        let mut pressed: Option<(Ring, i32, Pad)> = None;
        for (ring, chords) in [(Ring::Outer, &outer), (Ring::Inner, &inner)] {
            for (k, chord) in chords.iter().enumerate() {
                let k = k as i32;
                let (x, y) = layout.origin(k, ring, rot);
                let size = match ring {
                    Ring::Outer => vec2(layout.btn_w as f32, layout.btn_h as f32),
                    Ring::Inner => vec2(layout.btn_w_inner as f32, layout.btn_h_inner as f32),
                };
                let r = Rect::from_min_size(origin + vec2(x as f32, y as f32), size);
                let by_pads = lit_by_pads(ring, k);
                let held = self.held_ring.is_some_and(|(hr, hk, _)| hr == ring && hk == k);
                let mut fill = level_color(palette, by_pads.or(Some(chord.level)));
                if held || by_pads.is_some() {
                    fill = highlight(palette, fill);
                }
                let tonic = ring == tonic_ring && k == tonic_k;
                let f = if tonic { font_bold(SIZE) } else { font(SIZE) };
                let resp = widgets::button(
                    ui,
                    ("ring", ring.as_str(), k),
                    r,
                    &ring_label(chord),
                    Some(fill),
                    f,
                    true,
                );
                let tip = circle::ring_tooltip(chord);
                let tip = if tonic { format!("{tip} Tonic chord of the key.") } else { tip };
                if resp.is_pointer_button_down_on() {
                    pressed = Some((ring, k, ring_pad(chord)));
                }
                resp.on_hover_text(tip);
            }
        }
        // The centre: the tonic chord.
        let (cx, cy) = layout.center_origin();
        let cr = Rect::from_min_size(
            origin + vec2(cx as f32, cy as f32),
            vec2(layout.center_w as f32, layout.center_h as f32),
        );
        let flats = theory::prefers_flats(s.key, s.mode);
        let center_text =
            format!("{} {}", theory::note_name(s.key, flats), theory::mode(s.mode).short);
        let center = widgets::button(ui, "center", cr, &center_text, None, font_bold(SIZE), true);
        let scale: Vec<&str> =
            theory::scale(s.key, s.mode).iter().map(|p| theory::note_name(*p, flats)).collect();
        let mut tip = vec![
            format!("{} {}. Press to hear the tonic chord.", theory::note_name(s.key, flats), theory::mode(s.mode).name),
            format!("Notes of the key: {}.", scale.join(" ")),
            "Green is home: the seven chords of the key, in three columns plus the diminished chord.".to_string(),
            "Blue is next door: one column further, each chord changes one note.".to_string(),
            "Gray is far from home.".to_string(),
        ];
        if s.mode == theory::MODE_AEOLIAN {
            tip.push(format!(
                "In minor, {} major is home too: the usual dominant.",
                theory::note_name(s.key + 7, flats)
            ));
        }
        let center_down = center.is_pointer_button_down_on();
        center.on_hover_text(tip.join("\n"));

        // Ring presses: play the chord, and in Assign mode put it on the selected pad.
        let changed = pressed.map(|(r, k, _)| (r, k)) != self.held_ring.map(|(r, k, _)| (r, k));
        if changed {
            if self.held_ring.take().is_some() {
                out.push(Action::Up(SLOT_RING));
                if self.assign && pressed.is_none() {
                    self.selected = (self.selected + 1) % COUNT;
                }
            }
            if let Some((r, k, pad)) = pressed {
                if self.assign {
                    out.push(Action::SetPad(self.selected, pad));
                }
                out.push(Action::ChordDown(SLOT_RING, Chord::from_notes(&pad.notes(m.voicing))));
                self.held_ring = Some((r, k, pad));
            }
        }
        if center_down != self.held_center.is_some() {
            if center_down {
                let (root, ti) = theory::diatonic_chord(s.key, s.mode, 1, false);
                let pad = Pad {
                    root,
                    type_index: ti,
                    inversion: 0,
                    octave: pads::DEFAULT_OCTAVE,
                    bass: pads::NO_BASS,
                };
                out.push(Action::ChordDown(SLOT_CENTER, Chord::from_notes(&pad.notes(m.voicing))));
                self.held_center = Some(pad);
            } else {
                self.held_center = None;
                out.push(Action::Up(SLOT_CENTER));
            }
        }

        // Below the circle: Play or Assign, and the notes of the key.
        let y = origin.y + CIRCLE + GAP;
        let (pick, r) = widgets::switch(
            ui,
            "circle_mode",
            Rect::from_min_size(pos2(origin.x, y), vec2(190.0, CTRL_H)),
            &["Play", "Assign to pad"],
            self.assign as usize,
        );
        r.on_hover_text(TIP_CIRCLE_MODE);
        if let Some(i) = pick {
            self.assign = i == 1;
        }
        let notes = scale.join("   ");
        widgets::label(
            ui,
            Rect::from_min_size(pos2(origin.x, y), vec2(CIRCLE, CTRL_H)),
            &notes,
            font_mono(),
            TEXT_DIM,
            Align2::RIGHT_CENTER,
        )
        .on_hover_text("The notes of the current key and mode");
    }

    fn grid(
        &mut self,
        ui: &mut Ui,
        m: &Model,
        out: &mut Vec<Action>,
        palette: &Palette,
        at: egui::Pos2,
    ) {
        let s = m.session;
        let ring_held = self.held_ring.map(|(r, k, _)| (r, k));
        let mut pressed: Option<u8> = None;
        for (i, pad) in s.pads.iter().take(COUNT).enumerate() {
            let (col, row) = ((i % 4) as f32, (i / 4) as f32);
            let r = Rect::from_min_size(
                pos2(at.x + col * (PAD_W + PAD_GAP), at.y + row * (PAD_H + LABEL_H + PAD_GAP)),
                vec2(PAD_W, PAD_H),
            );
            let (name, numeral, _) = pad.label(s.key, s.mode);
            let level = (!pad.is_empty()).then(|| circle::pad_level(pad, s.key, s.mode));
            let mut fill = level_color(palette, level);
            let lit_by_ring =
                !pad.is_empty() && ring_held == Some(circle::ring_for_pad(pad, s.key, s.mode));
            if m.active & (1 << i) != 0 || i == self.selected || lit_by_ring {
                fill = highlight(palette, fill);
            }
            let f = if name.chars().count() > BIG_NAME_MAX {
                font_bold(SIZE + 0.5)
            } else {
                font(SIZE_BIG)
            };
            let note = input::pad_note(i + 1, s.low_note, s.layout);
            let resp = widgets::button(ui, ("pad", i), r, &name, Some(fill), f, true);
            if resp.is_pointer_button_down_on() {
                pressed = Some(i as u8);
            }
            resp.on_hover_text(format!("Pad {} · MIDI {}", i + 1, note_label(note)));
            let label = Rect::from_min_size(pos2(r.left(), r.bottom()), vec2(PAD_W, LABEL_H));
            let nc = if i == self.selected { TEXT_STRONG } else { TEXT };
            let nf = font(SIZE_SMALL);
            widgets::label(ui, label, &numeral, nf, nc, Align2::LEFT_CENTER)
                .on_hover_text("Roman numeral of this chord in the current key");
            widgets::label(
                ui,
                label,
                &note_label(note),
                font_mono_small(),
                TEXT_DIM,
                Align2::RIGHT_CENTER,
            )
            .on_hover_text("Controller note that plays this pad");
        }
        if pressed != self.held_pad {
            if let Some(old) = self.held_pad.take() {
                out.push(Action::Up(old));
            }
            if let Some(new) = pressed {
                self.selected = new as usize;
                out.push(Action::PadDown(new));
                self.held_pad = Some(new);
            }
        }
    }

    fn editor(&mut self, ui: &mut Ui, m: &Model, out: &mut Vec<Action>, rect: Rect) {
        let s = m.session;
        widgets::group(ui, rect);
        let x0 = rect.left() + GAP;
        let mut y = rect.top() + GAP;
        let i = self.selected;
        let pad = s.pads[i];
        let notes = pad.notes(m.voicing);
        widgets::label(
            ui,
            Rect::from_min_size(pos2(x0, y), vec2(EDITOR_W, CTRL_H)),
            &format!("Pad {}", i + 1),
            font_bold(SIZE),
            TEXT_STRONG,
            Align2::LEFT_CENTER,
        )
        .on_hover_text("The selected pad");
        let names: Vec<String> = notes.iter().map(|n| note_label(*n)).collect();
        let shown = if names.is_empty() { "empty".to_string() } else { names.join(" ") };
        widgets::label(
            ui,
            Rect::from_min_size(pos2(x0, y), vec2(EDITOR_W, CTRL_H)),
            &shown,
            font_mono(),
            TEXT_DIM,
            Align2::RIGHT_CENTER,
        )
        .on_hover_text("The notes the selected pad plays, lowest first");
        y += CTRL_H + SPACING;

        // Three cells per row, spread across the editor so both edges line up.
        let cell_w = EDITOR_LABEL_W + SPACING + EDITOR_CTRL_W;
        let step = (EDITOR_W - cell_w) / 2.0;
        let cell = |j: usize, y: f32| -> (Rect, Rect) {
            let x = x0 + step * j as f32;
            (
                Rect::from_min_size(pos2(x, y), vec2(EDITOR_LABEL_W, CTRL_H)),
                Rect::from_min_size(
                    pos2(x + EDITOR_LABEL_W + SPACING, y),
                    vec2(EDITOR_CTRL_W, CTRL_H),
                ),
            )
        };
        let mut set = |p: Pad| out.push(Action::SetPad(i, p));

        let (l, c) = cell(0, y);
        widgets::label(ui, l, "Root", font(SIZE), TEXT_DIM, Align2::LEFT_CENTER);
        let keys: Vec<Option<String>> = KEY_ITEMS.iter().map(|k| Some(k.to_string())).collect();
        let (pick, r) = widgets::popup(
            ui,
            "pad_root",
            c,
            KEY_ITEMS[pad.root as usize],
            &keys,
            Some(pad.root as usize),
        );
        r.on_hover_text("Root note of the selected pad's chord");
        if let Some(v) = pick {
            let type_index = if pad.is_empty() { 1 } else { pad.type_index };
            set(Pad { root: v as i32, type_index, ..pad });
        }
        let (l, c) = cell(1, y);
        widgets::label(ui, l, "Type", font(SIZE), TEXT_DIM, Align2::LEFT_CENTER);
        let types: Vec<Option<String>> = std::iter::once(Some("(empty)".to_string()))
            .chain(CHORD_TYPES.iter().map(|t| Some(t.id.to_string())))
            .collect();
        let shown = if pad.is_empty() { "(empty)" } else { theory::chord_type(pad.type_index).id };
        let (pick, r) = widgets::popup(ui, "pad_type", c, shown, &types, Some(pad.type_index));
        r.on_hover_text("Chord type of the selected pad");
        if let Some(v) = pick {
            set(Pad { type_index: v, ..pad });
        }
        let (l, c) = cell(2, y);
        widgets::label(ui, l, "Bass", font(SIZE), TEXT_DIM, Align2::LEFT_CENTER)
            .on_hover_text(TIP_BASS);
        let basses: Vec<Option<String>> = std::iter::once(Some("Inversion".to_string()))
            .chain(KEY_ITEMS.iter().map(|k| Some(k.to_string())))
            .collect();
        let shown = if pad.bass >= 0 { KEY_ITEMS[pad.bass as usize] } else { "Inversion" };
        let (pick, r) =
            widgets::popup(ui, "pad_bass", c, shown, &basses, Some((pad.bass + 1) as usize));
        r.on_hover_text(TIP_BASS);
        if let Some(v) = pick {
            set(Pad { bass: v as i32 - 1, ..pad });
        }
        y += CTRL_H + SPACING;

        let (l, c) = cell(0, y);
        widgets::label(ui, l, "Inv", font(SIZE), TEXT_DIM, Align2::LEFT_CENTER);
        let (v, r) =
            widgets::valuebox(ui, "pad_inv", c, pad.inversion, 0, pads::MAX_INVERSION, |v| {
                format!("{v:02}")
            });
        r.on_hover_text("Inversion: which chord tone is lowest (0 root, 1 third, 2 fifth, 3 seventh). A Bass note overrides it in Open and Wide.");
        if let Some(v) = v {
            set(Pad { inversion: v, ..pad });
        }
        let (l, c) = cell(1, y);
        widgets::label(ui, l, "Oct", font(SIZE), TEXT_DIM, Align2::LEFT_CENTER);
        let (v, r) = widgets::valuebox(
            ui,
            "pad_oct",
            c,
            pad.octave,
            pads::MIN_OCTAVE,
            pads::MAX_OCTAVE,
            |v| format!("{:02}", octave_label(v)),
        );
        r.on_hover_text(
            "Octave of the chord (3: the bass at C2..B2 in Open and Wide, the root at C3 in Close)",
        );
        if let Some(v) = v {
            set(Pad { octave: v, ..pad });
        }
        let (_, c) = cell(2, y);
        if widgets::button(ui, "pad_clear", c, "Clear", None, font(SIZE), true)
            .on_hover_text("Empty the selected pad")
            .clicked()
        {
            set(Pad { type_index: 0, bass: pads::NO_BASS, ..pad });
        }
        y += CTRL_H + SPACING + 6.0 + SPACING;

        // The keyboard: the sounding pads and circle chords, or the selected pad.
        let mut lit = keys::Lit::default();
        let mut any = false;
        for (j, p) in s.pads.iter().enumerate() {
            if m.active & (1 << j) != 0 {
                lit.light(p, &p.notes(m.voicing), m.voicing, s.key, s.mode);
                any = true;
            }
        }
        for p in self.held_ring.map(|(_, _, p)| p).into_iter().chain(self.held_center) {
            lit.light(&p, &p.notes(m.voicing), m.voicing, s.key, s.mode);
            any = true;
        }
        if !any {
            lit.light(&pad, &notes, m.voicing, s.key, s.mode);
        }
        let kx = x0 + (EDITOR_W - keys::width()) / 2.0;
        keys::draw(ui.painter(), pos2(kx, y), &lit);
        ui.interact(
            Rect::from_min_size(pos2(kx, y), vec2(keys::width(), keys::H)),
            ui.scope_id().with("keys"),
            egui::Sense::hover(),
        )
        .on_hover_text(TIP_KEYBOARD);
        y += keys::H;
        for (n, note) in (keys::LOW..=keys::HIGH).step_by(12).enumerate() {
            let r = Rect::from_min_size(
                pos2(kx + n as f32 * 7.0 * keys::WHITE_W, y),
                vec2(7.0 * keys::WHITE_W, 14.0),
            );
            widgets::label(ui, r, &note_label(note), font_mono(), TEXT_DIM, Align2::LEFT_CENTER);
        }
    }

    fn pads_footer(&mut self, ui: &mut Ui, m: &Model, out: &mut Vec<Action>, at: egui::Pos2) {
        let s = m.session;
        let mut row = Row::new(at.x, at.y);
        row.label(ui, "Voicing", TEXT_DIM).on_hover_text(TIP_VOICING);
        let (pick, r) = widgets::switch(
            ui,
            "voicing",
            row.next(180.0),
            &["Close", "Open", "Wide"],
            m.voicing as usize - 1,
        );
        r.on_hover_text(TIP_VOICING);
        if let Some(i) = pick {
            out.push(Action::SetVoicing(Style::ALL[i]));
        }
        let (in_key, total) = pads::fit(&s.pads, s.key, s.mode);
        let delta = pads::best_fit(&s.pads, s.key, s.mode).0;
        let tip = if delta == 0 && total > 0 {
            if in_key == total { TIP_FIT_DONE } else { TIP_FIT_BEST }
        } else {
            TIP_FIT
        };
        let end = at.x + GRID_W;
        let bw = widgets::text_width(ui, "Fit pads to key", font(SIZE)) + 14.0;
        let b = Rect::from_min_size(pos2(end - bw, at.y), vec2(bw, CTRL_H));
        if widgets::button(ui, "fit", b, "Fit pads to key", None, font(SIZE), delta != 0)
            .on_hover_text(tip)
            .clicked()
        {
            out.push(Action::Fit);
        }
        if total > 0 {
            let text = format!("{in_key} of {total} pads in key");
            widgets::label(
                ui,
                Rect::from_min_size(pos2(at.x, at.y), vec2(b.left() - SPACING - at.x, CTRL_H)),
                &text,
                font(SIZE),
                TEXT_DIM,
                Align2::RIGHT_CENTER,
            )
            .on_hover_text(format!("{TIP_FIT_COUNT}\n\n{tip}"));
        }
    }

    fn footer(&mut self, ui: &mut Ui, m: &Model, out: &mut Vec<Action>, at: egui::Pos2, end: f32) {
        let s = m.session;
        let mut row = Row::new(at.x, at.y);
        row.label(ui, "MIDI", TEXT_DIM).on_hover_text(TIP_LAYOUT);
        let layouts: Vec<Option<String>> =
            Layout::ALL.iter().map(|l| Some(l.name().to_string())).collect();
        let current = Layout::ALL.iter().position(|l| *l == s.layout);
        let (pick, r) =
            widgets::popup(ui, "layout", row.next(150.0), s.layout.name(), &layouts, current);
        r.on_hover_text(TIP_LAYOUT);
        if let Some(i) = pick {
            out.push(Action::SetLayout(Layout::ALL[i]));
        }
        row.space(GAP);
        row.label(ui, "Low note", TEXT_DIM).on_hover_text(TIP_LOW_NOTE);
        let (v, r) = widgets::valuebox(
            ui,
            "low_note",
            row.next(64.0),
            s.low_note,
            0,
            MAX_LOW_NOTE,
            note_label,
        );
        r.on_hover_text(TIP_LOW_NOTE);
        if let Some(v) = v {
            out.push(Action::SetLowNote(v));
        }
        let learn_text = if m.learn_armed { "Hit pad 1..." } else { "Learn" };
        let palette = Palette::new(Some(PALETTE_BASE));
        let fill = m.learn_armed.then(|| rgb(palette.learn));
        let lw = widgets::text_width(ui, learn_text, font(SIZE)) + 14.0;
        if widgets::button(ui, "learn", row.next(lw), learn_text, fill, font(SIZE), true)
            .on_hover_text("Press, then hit the controller pad that sends the lowest note; the other pads follow chromatically")
            .clicked()
        {
            out.push(Action::ToggleLearn);
        }
        row.space(GAP);
        let cb = widgets::checkbox(ui, "animate", pos2(row.x, row.y + 2.0), s.animate);
        row.space(18.0);
        let label = row.label(ui, "Animate", TEXT);
        if cb.clicked() || label.clicked() {
            out.push(Action::SetAnimate(!s.animate));
        }
        cb.on_hover_text("Turn the circle smoothly when the key or mode changes");
        let r = Rect::from_min_max(pos2(row.x, at.y), pos2(end, at.y + CTRL_H));
        // A long status (a preset description) is cut to fit, with its full text in the tooltip.
        let shown = widgets::fit_text(ui, &self.status, font(SIZE), r.width() - GAP);
        let resp = widgets::label(ui, r, &shown, font(SIZE), TEXT_DIM, Align2::RIGHT_CENTER);
        // The tooltip also tells the window size egui draws at, to find host size problems.
        let window = ui.ctx().content_rect();
        let mut size = format!(
            "Window: {:.0} x {:.0} points at scale {:.2} (expected {WIDTH:.0} x {HEIGHT:.0})",
            window.width(),
            window.height(),
            ui.ctx().pixels_per_point()
        );
        if let Some((w, h)) = self.window_size {
            size.push_str(&format!("\nHost window: {w:.0} x {h:.0} points"));
        }
        if shown != self.status {
            resp.on_hover_text(format!("{}\n\n{size}", self.status));
        } else {
            resp.on_hover_text(size);
        }
    }
}

/// Apply the actions that change the session, as the plugin does. The render test uses it too.
pub fn apply_to_session(session: &mut Session, user: &UserPresets, action: &Action) {
    let origin = session.preset_name.as_deref().and_then(|n| presets::user::resolve(n, user));
    let origin = origin.as_ref();
    match action {
        Action::SetKey(k) => session.set_key(*k, origin),
        Action::SetMode(md) => session.change_mode(*md, origin),
        Action::LoadPreset(name) => {
            if let Some(p) = presets::user::resolve(name, user) {
                session.load_preset(&p);
            }
        }
        Action::SetTranspose(on) => session.transpose_pads = *on,
        Action::SetAnimate(on) => session.animate = *on,
        Action::Fit => {
            session.fit_pads(origin);
        }
        Action::SetPad(i, pad) => {
            let p = Pad::normalize(
                pad.root as i64,
                pad.type_index as i64,
                pad.inversion as i64,
                pad.octave as i64,
                pad.bass as i64,
            );
            session.set_pad(*i, p, origin);
        }
        Action::SetLayout(l) => session.layout = *l,
        Action::SetLowNote(n) => session.low_note = (*n).clamp(0, MAX_LOW_NOTE),
        _ => {}
    }
}
