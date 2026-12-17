//! Draw the window offscreen and save it as PNG files in `target/ui/`, to compare with the Renoise
//! dialog. Run with `cargo test -p chordslop --test render -- --ignored` (it needs a GPU adapter,
//! or a software Vulkan driver).

use chordslop::view::{self, Action, HEIGHT, Model, View, WIDTH, theme};
use chordslop_core::presets::user::UserPresets;
use chordslop_core::session::Session;
use chordslop_core::voicing::Style;
use egui_kittest::Harness;

struct Scene {
    session: Session,
    user: UserPresets,
    view: View,
    voicing: Style,
    active: u32,
    /// The fonts are installed on the first frame and used from the next one.
    fonts: bool,
}

fn render(name: &str, scene: Scene) {
    render_at(name, scene, 1.0);
}

/// Render at a display scale, as Windows does at 125% or 150%.
fn render_at(name: &str, scene: Scene, scale: f32) {
    render_sized(name, scene, scale, HEIGHT);
}

/// Render in a window of another height, as a host that gives fewer points than asked.
fn render_sized(name: &str, scene: Scene, scale: f32, height: f32) {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(WIDTH, height))
        .with_pixels_per_point(scale)
        .wgpu()
        .build_ui_state(
            |ui, s: &mut Scene| {
                if !s.fonts {
                    theme::install(ui.ctx());
                    s.fonts = true;
                    ui.ctx().request_repaint();
                    return;
                }
                let model = Model {
                    session: &s.session,
                    voicing: s.voicing,
                    active: s.active,
                    learn_armed: false,
                    user: &s.user,
                };
                let actions: Vec<Action> = s.view.show(ui, &model);
                for a in &actions {
                    view::apply_to_session(&mut s.session, &s.user, a);
                }
            },
            scene,
        );
    harness.run();
    let image = harness.render().expect("render");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/ui");
    std::fs::create_dir_all(&dir).unwrap();
    image.save(dir.join(format!("{name}.png"))).unwrap();
}

fn scene(f: impl FnOnce(&mut Session)) -> Scene {
    let mut session = Session::default();
    f(&mut session);
    Scene {
        session,
        user: UserPresets::default(),
        view: View::default(),
        voicing: Style::Open,
        active: 0,
        fonts: false,
    }
}

#[test]
#[ignore = "needs a GPU adapter; run by hand"]
fn render_scenes() {
    render("default", scene(|_| {}));
    // The scene of the Renoise screenshot: D Ionian, Neo-soul sevenths, pad 1 selected.
    render(
        "neo_soul_d",
        scene(|s| {
            let p = chordslop_core::presets::find("Neo-soul sevenths").unwrap();
            s.set_key(2, None);
            s.load_preset(p);
        }),
    );
    // The scene of the Windows screenshot, at the usual display scales.
    for (scale, tag) in [(1.0, "100"), (1.25, "125"), (1.5, "150")] {
        let dorian = scene(|s| {
            let p = chordslop_core::presets::find("Floating Dorian").unwrap();
            s.load_preset(p);
            s.set_key(0, None);
        });
        render_at(&format!("dorian_c_{tag}"), dorian, scale);
    }
    // MorningDAW on Windows gives a window 3 points shorter than asked.
    render_sized("short_582", scene(|_| {}), 1.0, HEIGHT - 3.0);
    let mut playing = scene(|s| s.change_mode(6, None));
    playing.active = 0b101;
    render("minor_playing", playing);
}
