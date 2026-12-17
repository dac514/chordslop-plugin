//! The small keyboard under the pad editor, C-1 to B-7. Port of `draw_keyboard` and its colours
//! in `src/ui.lua`.

use super::theme::*;
use chordslop_core::circle::{self, Level};
use chordslop_core::colors;
use chordslop_core::keyboard;
use chordslop_core::pads::Pad;
use chordslop_core::voicing::{self, Style};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use std::collections::HashMap;

pub const LOW: i32 = 12;
pub const HIGH: i32 = 95;
pub const WHITE_W: f32 = 10.0;
pub const BLACK_W: f32 = 6.0;
pub const H: f32 = 34.0;
pub const BLACK_H: f32 = 21.0;

pub fn width() -> f32 {
    keyboard::white_count(LOW, HIGH) as f32 * WHITE_W
}

/// The notes to show: colour by note, the bass notes, and the arrows for notes beyond the ends.
#[derive(Default)]
pub struct Lit {
    color: HashMap<i32, Color32>,
    bass: HashMap<i32, bool>,
    below: Option<Color32>,
    above: Option<Color32>,
}

impl Lit {
    /// Light the notes of one chord. Its lowest note is the bass when it sounds apart from the
    /// chord (Open, Wide, or a slash bass in Close).
    pub fn light(&mut self, pad: &Pad, notes: &[i32], style: Style, key: i32, mode: usize) {
        let bass_color = rgb(colors::blend(colors::AMBER, [255, 255, 255], 0.1));
        let hue = if pad.is_empty() {
            colors::GREEN
        } else {
            match circle::pad_level(pad, key, mode) {
                Level::Home => colors::GREEN,
                Level::Near => colors::BLUE,
                Level::Far => [105, 105, 120],
            }
        };
        let color = rgb(hue);
        let separate = style != Style::Close || voicing::has_bass(pad);
        for (n, &note) in notes.iter().enumerate() {
            let c = if n == 0 && separate { bass_color } else { color };
            if note < LOW {
                self.below.get_or_insert(c);
            } else if note > HIGH {
                self.above.get_or_insert(c);
            } else if n == 0 && separate {
                self.bass.insert(note, true);
                self.color.insert(note, bass_color);
            } else if !self.bass.contains_key(&note) {
                self.color.insert(note, color);
            }
        }
    }
}

pub fn draw(painter: &Painter, origin: Pos2, lit: &Lit) {
    let base = PALETTE_BASE;
    let white = rgb(colors::blend(base, [255, 255, 255], 0.72));
    let black = rgb(colors::blend(base, [0, 0, 0], 0.55));
    let w = width();
    for note in LOW..=HIGH {
        if !keyboard::is_black(note) {
            let (x, _, _) = keyboard::key_x(note, LOW, WHITE_W, BLACK_W);
            let r = Rect::from_min_size(origin + vec2(x, 0.0), vec2(WHITE_W - 1.0, H));
            painter.rect_filled(r, 0.0, *lit.color.get(&note).unwrap_or(&white));
        }
    }
    for note in LOW..=HIGH {
        if keyboard::is_black(note) {
            let (x, bw, _) = keyboard::key_x(note, LOW, WHITE_W, BLACK_W);
            let r = Rect::from_min_size(origin + vec2(x, 0.0), vec2(bw, BLACK_H));
            painter.rect_filled(r, 0.0, *lit.color.get(&note).unwrap_or(&black));
        }
    }
    // Notes beyond the keyboard: a small arrow at that end, in their colour.
    let mid = origin.y + BLACK_H + (H - BLACK_H) / 2.0;
    for (color, x, dir) in [(lit.below, origin.x + 1.0, 1.0), (lit.above, origin.x + w - 2.0, -1.0)]
    {
        if let Some(c) = color {
            let tri =
                vec![pos2(x, mid), pos2(x + dir * 7.0, mid - 5.0), pos2(x + dir * 7.0, mid + 5.0)];
            painter.add(Shape::convex_polygon(tri, c, Stroke::NONE));
        }
    }
    // A thin shadow under the frame, like the key bed of a real piano.
    painter.rect_filled(
        Rect::from_min_size(origin, vec2(w, 2.0)),
        0.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, 90),
    );
}
