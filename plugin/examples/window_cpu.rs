//! Measure how much CPU one frame of the window costs, without a host and without a GPU. Run it
//! with `cargo run --release -p chordslop --example window_cpu`.
//!
//! A frame has two parts on the CPU: the window code makes its shapes, and egui turns the shapes
//! into triangles. The host then sends the triangles to the GPU, which this does not measure.
//! Each time is the median frame. The load is for 30 frames a second, in percent of one core.
//!
//! To compare two versions, run them in turns, three times each. A difference below 5% can be
//! chance.

use chordslop::view::{HEIGHT, Model, View, WIDTH, theme};
use chordslop_core::presets::user::UserPresets;
use chordslop_core::session::Session;
use chordslop_core::voicing::Style;
use egui::{Event, Pos2, RawInput, Rect, pos2, vec2};
use std::time::Instant;

const FRAMES: usize = 1000;
/// The first frames of a case fill the caches of egui.
const WARM_UP: usize = 30;
const FRAMES_PER_SECOND: f64 = 30.0;

/// What a case changes before each frame.
#[derive(Default)]
struct Step {
    active: u32,
    key: i32,
    mouse: Option<Pos2>,
}

/// The name of a case, and what it does on frame `n`.
type Case = (&'static str, fn(usize) -> Step);

const CASES: [Case; 4] = [
    ("nothing changes", |_| Step::default()),
    // Another two pads sound on each frame.
    ("chords play", |n| Step { active: 0b101 << (n % 14), ..Step::default() }),
    // A turn lasts 0.3 seconds, which is 9 frames, so the circle never stands still.
    ("the circle turns", |n| Step { key: (n / 9 % 12) as i32, ..Step::default() }),
    // The mouse goes to and fro over the first row of pads.
    ("the mouse moves", |n| Step {
        mouse: Some(pos2(520.0 + 3.0 * (n % 150) as f32, 60.0)),
        ..Step::default()
    }),
];

fn median(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

fn main() {
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    println!("{build} build, {WIDTH:.0} by {HEIGHT:.0} points, median of {FRAMES} frames");
    println!(
        "{:<18} {:>6} {:>9} {:>10} {:>12} {:>9} {:>8}",
        "case", "shapes", "triangles", "shapes ms", "triangles ms", "total ms", "load"
    );
    for (name, step) in CASES {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, HEIGHT));
        // The fonts are installed on the first frame and used from the next one.
        let input = RawInput { screen_rect: Some(screen), ..Default::default() };
        let mut first = ctx.run_ui(input, |ui| theme::install(ui.ctx()));
        first.textures_delta.clear();

        let mut session = Session::default();
        let user = UserPresets::default();
        let mut view = View::default();
        let (mut made, mut turned) = (Vec::new(), Vec::new());
        let (mut shapes, mut triangles) = (0, 0);
        for n in 0..WARM_UP + FRAMES {
            let now = step(n);
            if session.key != now.key {
                session.set_key(now.key, None);
            }
            let model = Model {
                session: &session,
                voicing: Style::Open,
                active: now.active,
                learn_armed: false,
                user: &user,
            };
            let input = RawInput {
                screen_rect: Some(screen),
                time: Some(1.0 + n as f64 / FRAMES_PER_SECOND),
                events: now.mouse.map(Event::PointerMoved).into_iter().collect(),
                ..Default::default()
            };
            let start = Instant::now();
            let mut output = ctx.run_ui(input, |ui| {
                std::hint::black_box(view.show(ui, &model));
            });
            let shapes_done = Instant::now();
            output.textures_delta.clear();
            let shape_count = output.shapes.len();
            let turn = Instant::now();
            let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
            let end = Instant::now();
            if n < WARM_UP {
                continue;
            }
            made.push((shapes_done - start).as_secs_f64());
            turned.push((end - turn).as_secs_f64());
            shapes = shape_count;
            triangles = primitives
                .iter()
                .map(|p| match &p.primitive {
                    egui::epaint::Primitive::Mesh(mesh) => mesh.indices.len() / 3,
                    egui::epaint::Primitive::Callback(_) => 0,
                })
                .sum();
        }
        let (made, turned) = (1000.0 * median(&mut made), 1000.0 * median(&mut turned));
        let total = made + turned;
        let load = total * FRAMES_PER_SECOND / 10.0;
        println!(
            "{name:<18} {shapes:>6} {triangles:>9} {made:>10.4} {turned:>12.4} {total:>9.4} {load:>7.2}%"
        );
    }
}
