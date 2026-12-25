//! `paint::cached` keeps triangles between frames. When its key misses something that the drawing
//! reads, the window shows an old picture. This test draws many states one after the other in one
//! window, and each state again in a new window with an empty cache. Both must look the same. It
//! needs no GPU.

use chordslop::view::{HEIGHT, Model, View, WIDTH, theme};
use chordslop_core::presets::user::UserPresets;
use chordslop_core::session::Session;
use chordslop_core::voicing::Style;
use egui::epaint::Primitive;
use egui::{Color32, Context, Event, Pos2, RawInput, Rect, pos2, vec2};

#[derive(Debug, Clone)]
struct State {
    key: i32,
    mode: usize,
    voicing: Style,
    active: u32,
    learn_armed: bool,
    transpose: bool,
    selected: usize,
    mouse: Pos2,
    scale: f32,
}

/// A place in the window with no control under it.
const NOWHERE: Pos2 = pos2(2.0, 2.0);

const START: State = State {
    key: 0,
    mode: 1,
    voicing: Style::Open,
    active: 0,
    learn_armed: false,
    transpose: true,
    selected: 0,
    mouse: NOWHERE,
    scale: 1.0,
};

/// Each state differs from the one before it in one thing.
fn states() -> Vec<State> {
    let mut all = vec![START];
    let mut then = |change: fn(&mut State)| {
        let mut next = all[all.len() - 1].clone();
        change(&mut next);
        all.push(next);
    };
    then(|s| s.active = 0b101);
    then(|s| s.active = 0b110);
    then(|s| s.active = 0);
    then(|s| s.key = 7);
    then(|s| s.mode = 6);
    then(|s| s.voicing = Style::Wide);
    then(|s| s.voicing = Style::Close);
    then(|s| s.selected = 5);
    then(|s| s.learn_armed = true);
    then(|s| s.transpose = false);
    // Over the second pad, then away from it.
    then(|s| s.mouse = pos2(690.0, 60.0));
    then(|s| s.mouse = NOWHERE);
    then(|s| s.scale = 1.25);
    then(|s| s.scale = 1.0);
    all
}

struct Window {
    ctx: Context,
    view: View,
    frames: u32,
}

impl Window {
    fn open() -> Self {
        let mut window = Window { ctx: Context::default(), view: View::default(), frames: 0 };
        // The fonts are installed on the first frame and used from the next one.
        let input = window.input(&START);
        window.ctx.run_ui(input, |ui| theme::install(ui.ctx())).textures_delta.clear();
        window
    }

    fn input(&mut self, state: &State) -> RawInput {
        self.frames += 1;
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, HEIGHT))),
            time: Some(self.frames as f64 / 60.0),
            events: vec![Event::PointerMoved(state.mouse)],
            ..Default::default()
        };
        let viewport = input.viewports.entry(input.viewport_id).or_default();
        viewport.native_pixels_per_point = Some(state.scale);
        input
    }

    /// The place and colour of every corner of every triangle. The place in the font image is
    /// left out, because it depends on the order in which the window first used the letters.
    fn draw(&mut self, state: &State) -> Vec<(Pos2, Color32)> {
        let mut session = Session { animate: false, ..Session::default() };
        session.set_key(state.key, None);
        session.change_mode(state.mode, None);
        session.transpose_pads = state.transpose;
        let user = UserPresets::default();
        let model = Model {
            session: &session,
            voicing: state.voicing,
            active: state.active,
            learn_armed: state.learn_armed,
            user: &user,
        };
        self.view.selected = state.selected;
        let mut corners = Vec::new();
        // egui knows what the mouse is over one frame late.
        for _ in 0..3 {
            let input = self.input(state);
            let mut output = self.ctx.run_ui(input, |ui| {
                self.view.show(ui, &model);
            });
            output.textures_delta.clear();
            corners.clear();
            for clipped in self.ctx.tessellate(output.shapes, output.pixels_per_point) {
                if let Primitive::Mesh(mesh) = clipped.primitive {
                    let corner = |i: &u32| mesh.vertices[*i as usize];
                    corners.extend(mesh.indices.iter().map(corner).map(|v| (v.pos, v.color)));
                }
            }
        }
        corners
    }
}

#[test]
fn the_cache_never_shows_an_old_picture() {
    let mut kept = Window::open();
    let mut last = Vec::new();
    for (n, state) in states().iter().enumerate() {
        let picture = kept.draw(state);
        assert!(picture.len() > 10_000, "state {n} draws the window");
        assert!(picture != last, "state {n} looks different from the one before: {state:?}");
        assert!(picture == Window::open().draw(state), "state {n} shows an old picture: {state:?}");
        last = picture;
    }
}
