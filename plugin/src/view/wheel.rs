//! The circle of fifths: the disc with the home and next-door sectors, ring separators, spokes,
//! the centre hole and the tonic marker. Port of `draw_wheel` in `src/ui.lua`.

use super::theme::*;
use chordslop_core::circle::{self, Layout, Ring};
use chordslop_core::colors::Palette;
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, Painter, Pos2, Shape, Stroke, pos2};

/// An annular sector between radii `r_in` and `r_out`, from angle `a0` to `a1` (radians,
/// clockwise from 3 o'clock, as on a canvas with y down).
fn sector(painter: &Painter, c: Pos2, r_in: f32, r_out: f32, a0: f32, a1: f32, color: Color32) {
    const STEPS: usize = 16;
    let mut mesh = Mesh::default();
    for s in 0..=STEPS {
        let a = a0 + (a1 - a0) * s as f32 / STEPS as f32;
        let (sin, cos) = a.sin_cos();
        for r in [r_in, r_out] {
            mesh.vertices.push(Vertex {
                pos: pos2(c.x + r * cos, c.y + r * sin),
                uv: WHITE_UV,
                color,
            });
        }
        if s > 0 {
            let i = (s as u32) * 2;
            mesh.indices.extend_from_slice(&[i - 2, i - 1, i, i - 1, i + 1, i]);
        }
    }
    painter.add(Shape::mesh(mesh));
}

fn with_alpha(c: [u8; 3], a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], a)
}

/// Draw the disc. `origin` is the top-left corner of the circle canvas.
pub fn draw(
    painter: &Painter,
    origin: Pos2,
    layout: &Layout,
    palette: &Palette,
    mode: usize,
    rotation: f64,
    wedge: f64,
) {
    let l = layout;
    let c = origin + egui::vec2(l.cx as f32, l.cy as f32);
    let (r_edge, r_hole) = (l.r_edge as f32, l.r_hole as f32);
    let r_mid = ((l.r_outer + l.r_inner) / 2.0) as f32;
    painter.circle_filled(c, r_edge, DISC);
    // Home and next-door slots, relative to the (animated) first home column.
    for rel in 0..circle::POSITIONS {
        for ring in [Ring::Outer, Ring::Inner] {
            let fill = match circle::slot_level(rel, ring, mode) {
                circle::Level::Home => with_alpha(palette.home, 96),
                circle::Level::Near => with_alpha(palette.near, 72),
                circle::Level::Far => continue,
            };
            let mid = rotation + wedge + rel as f64 * circle::STEP_DEG - 90.0;
            let a0 = (mid - circle::STEP_DEG / 2.0).to_radians() as f32;
            let a1 = (mid + circle::STEP_DEG / 2.0).to_radians() as f32;
            let (r_out, r_in) = match ring {
                Ring::Outer => (r_edge, r_mid),
                Ring::Inner => (r_mid, r_hole),
            };
            sector(painter, c, r_in, r_out, a0, a1, fill);
        }
    }
    // Ring separators and spokes.
    let line = Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 28));
    for r in [r_edge - 1.0, r_mid] {
        painter.circle_stroke(c, r, line);
    }
    for k in 0..circle::POSITIONS {
        let a =
            (rotation + k as f64 * circle::STEP_DEG + circle::STEP_DEG / 2.0 - 90.0).to_radians();
        let (sin, cos) = (a.sin() as f32, a.cos() as f32);
        painter.line_segment(
            [
                pos2(c.x + r_hole * cos, c.y + r_hole * sin),
                pos2(c.x + r_edge * cos, c.y + r_edge * sin),
            ],
            line,
        );
    }
    painter.circle_filled(c, r_hole, HOLE);
    // The tonic marker, fixed at 12 o'clock.
    let top = origin.y;
    let marker = vec![pos2(c.x - 8.0, top), pos2(c.x + 8.0, top), pos2(c.x, top + 10.0)];
    painter.add(Shape::convex_polygon(marker, rgb(palette.home), Stroke::NONE));
}
