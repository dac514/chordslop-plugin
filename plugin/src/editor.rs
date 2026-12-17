//! The plugin window: draws the [`View`] and carries out its actions. Session changes go through
//! [`ChordSlopEditor::edit`], which hands a new chord table to the audio thread.

use crate::view::{self, Action, Model, View, theme};
use crate::{ChordSlopParams, GuiMsg, KeyParam, ModeParam, Shared, VoicingParam, sync};
use chordslop_core::presets::{self, user::UserPresets};
use chordslop_core::session::Session;
use chordslop_core::voicing::Style;
use nice_plug::context::gui::GuiContext;
use nice_plug_egui::NiceEguiApp;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// The user's presets: one JSON file, shared by every project.
fn presets_path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("ChordSlop").join("user-presets.json"))
}

pub(crate) fn load_user_presets() -> UserPresets {
    presets_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| UserPresets::from_json(&t))
        .unwrap_or_default()
}

pub struct ChordSlopEditor {
    params: Arc<ChordSlopParams>,
    shared: Arc<Shared>,
    to_audio: rtrb::Producer<GuiMsg>,
    gui: Option<GuiContext>,
    view: View,
    user: UserPresets,
    /// The last note-on shown in the status line.
    last_note: u32,
    /// The window was resized once to bring baseview and egui back to one size.
    size_fixed: bool,
}

impl ChordSlopEditor {
    pub fn new(
        params: Arc<ChordSlopParams>,
        shared: Arc<Shared>,
        to_audio: rtrb::Producer<GuiMsg>,
    ) -> Self {
        ChordSlopEditor {
            params,
            shared,
            to_audio,
            gui: None,
            view: View::default(),
            user: UserPresets::default(),
            last_note: 0,
            size_fixed: false,
        }
    }

    /// Change the session, then hand the new chords to the audio thread.
    fn edit(&mut self, f: impl FnOnce(&mut Session, &UserPresets)) {
        let mut session = self.params.session.write();
        f(&mut session, &self.user);
        self.shared.publish(&session);
    }

    /// Set a host parameter as one gesture, so the host records it.
    fn set_param<P: nice_plug::prelude::Param>(&self, param: &P, value: P::Plain) {
        if let Some(gui) = &self.gui {
            let setter = gui.param_setter();
            setter.begin_set_parameter(param);
            setter.set_parameter(param, value);
            setter.end_set_parameter(param);
        }
    }

    /// Apply the parameters just set to the session at once, rather than on the next audio block.
    fn sync_now(&mut self) {
        sync::apply(&self.params, &self.shared, &self.user);
    }

    /// Bring the parameters back in line with the session: after a preset switched the mode, or a
    /// user preset was loaded.
    fn reconcile(&mut self) {
        let session = self.params.session.read().clone();
        let c = sync::reconcile(&self.params, &session);
        if c.key.is_none() && c.mode.is_none() && c.transpose.is_none() && c.preset.is_none() {
            return;
        }
        if let Some(k) = c.key {
            self.set_param(&self.params.key, k);
        }
        if let Some(m) = c.mode {
            self.set_param(&self.params.mode, m);
        }
        if let Some(t) = c.transpose {
            self.set_param(&self.params.transpose, t);
        }
        if let Some(p) = c.preset {
            self.set_param(&self.params.preset, p);
        }
        sync::mark_seen(&self.params, &self.shared);
    }

    fn save_user_presets(&mut self) {
        let Some(path) = presets_path() else {
            self.view.status = "No folder for user presets on this system".into();
            return;
        };
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::write(&path, self.user.to_json()));
        if let Err(e) = written {
            self.view.status = format!("Could not save presets: {e}");
        }
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::PadDown(pad) => {
                let _ = self.to_audio.push(GuiMsg::PadDown(pad));
            }
            Action::ChordDown(slot, chord) => {
                let _ = self.to_audio.push(GuiMsg::ChordDown(slot, chord));
            }
            Action::Up(slot) => {
                let _ = self.to_audio.push(GuiMsg::Up(slot));
            }
            Action::SetVoicing(style) => {
                self.set_param(&self.params.voicing, VoicingParam::from(style))
            }
            Action::SetKey(k) => {
                self.set_param(&self.params.key, KeyParam::from_index(k));
                self.sync_now();
            }
            Action::SetMode(m) => {
                self.set_param(&self.params.mode, ModeParam::from_index(m));
                self.sync_now();
            }
            Action::SetTranspose(on) => {
                self.set_param(&self.params.transpose, on);
                self.sync_now();
            }
            Action::ToggleLearn => {
                let armed = self.shared.learn_armed.load(Ordering::Relaxed);
                self.shared.learn_armed.store(!armed, Ordering::Relaxed);
            }
            Action::SavePreset(name) => {
                // Another ChordSlop may have changed the file since this window opened.
                self.user = load_user_presets();
                let session = self.params.session.read().clone();
                let preset = presets::capture(&session.pads, session.key, session.mode, &name);
                self.user.save(&preset);
                self.save_user_presets();
                let flats = chordslop_core::theory::prefers_flats(session.key, session.mode);
                self.view.status = format!(
                    "Saved {name} (relative to {} {})",
                    chordslop_core::theory::note_name(session.key, flats),
                    chordslop_core::theory::mode(session.mode).short
                );
                self.edit(|s, _| {
                    s.preset_name = Some(name);
                    s.dirty = false;
                });
            }
            Action::DeletePreset => {
                self.user = load_user_presets();
                let name = self.params.session.read().preset_name.clone();
                if let Some(name) = name
                    && self.user.delete(&name)
                {
                    self.save_user_presets();
                    self.view.status = format!("Deleted {name}");
                    self.edit(|s, _| {
                        s.preset_name = None;
                        s.dirty = false;
                    });
                }
            }
            Action::Fit => {
                let mut result = None;
                self.edit(|s, user| {
                    let origin =
                        s.preset_name.as_deref().and_then(|n| presets::user::resolve(n, user));
                    result = s.fit_pads(origin.as_ref());
                });
                if let Some(f) = result {
                    let dir = if f.delta < 0 { "down" } else { "up" };
                    let n = f.delta.abs();
                    let plural = if n == 1 { "" } else { "s" };
                    self.view.status = format!(
                        "Moved the pads {dir} {n} semitone{plural}. {} of {} are in the key.",
                        f.in_key, f.total
                    );
                }
            }
            Action::LoadPreset(ref name) => {
                if let Some(p) = presets::user::resolve(name, &self.user) {
                    self.view.status = if p.desc.is_empty() {
                        p.name.to_string()
                    } else {
                        format!("{}. {}", p.name, p.desc)
                    };
                    self.view.selected = 0;
                }
                match presets::FACTORY.iter().position(|p| p.name == *name) {
                    // A factory preset is a host parameter: set it, then apply it.
                    Some(i) => {
                        self.set_param(&self.params.preset, i as i32);
                        // Choosing the same preset again restores it: force the load.
                        self.edit(|s, user| view::apply_to_session(s, user, &action));
                        sync::mark_seen(&self.params, &self.shared);
                    }
                    None => self.edit(|s, user| view::apply_to_session(s, user, &action)),
                }
            }
            other => self.edit(|s, user| view::apply_to_session(s, user, &other)),
        }
    }
}

impl ChordSlopEditor {
    /// Make baseview and egui agree on the window size.
    ///
    /// baseview on Windows stores a new size before its handler exists, so a host that resizes
    /// the window while it opens (MorningDAW makes it 3 points shorter) leaves egui drawing at the
    /// old size, and Windows squeezes the image. Resizing the window once sends a fresh size to
    /// both: the host either keeps the asked size or shrinks it again, and egui hears about it.
    fn check_size(&mut self, ui: &egui::Ui, frame: &mut nice_plug_egui::Frame) {
        let window = frame.baseview_window().size().logical;
        let drawn = ui.ctx().content_rect().size();
        let differs = (window.width as f32 - drawn.x).abs() > 0.5
            || (window.height as f32 - drawn.y).abs() > 0.5;
        self.view.window_size = Some((window.width as f32, window.height as f32));
        if differs && !self.size_fixed {
            self.size_fixed = true;
            let size = nice_plug_egui::baseview::dpi::LogicalSize::new(
                view::WIDTH as f64,
                view::HEIGHT as f64,
            );
            let _ = frame.baseview_window().resize(size);
        }
    }
}

impl NiceEguiApp for ChordSlopEditor {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut nice_plug_egui::Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        theme::install(&egui_ctx);
        self.user = load_user_presets();
        self.gui = Some(nice_gui_ctx);
        Ok(())
    }

    fn editor_closed(&mut self) {
        for action in self.view.release_all() {
            self.apply(action);
        }
        self.shared.learn_armed.store(false, Ordering::Relaxed);
        self.gui = None;
        self.size_fixed = false;
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut nice_plug_egui::Frame) {
        self.check_size(ui, frame);
        let learned = self.shared.learned.swap(-1, Ordering::Relaxed);
        if learned >= 0 {
            let note = learned.min(chordslop_core::session::MAX_LOW_NOTE);
            self.edit(|s, _| s.low_note = note);
            self.view.status = format!("Pads start at MIDI note {}", view::note_label(note));
        }
        // Show what velocity arrives and what the chord plays at.
        let last = self.shared.last_note.load(Ordering::Relaxed);
        if last != self.last_note && last != 0 {
            self.last_note = last;
            let key = (last >> 16 & 0xff) as i32;
            self.view.status = format!(
                "{} in at velocity {}, chord out at {}",
                view::note_label(key),
                last >> 8 & 0xff,
                last & 0xff
            );
        }
        // Parameters changed by the host while the window was closed, or just now.
        if sync::changed(&self.params, &self.shared) {
            self.sync_now();
        }
        self.reconcile();
        let session = self.params.session.read().clone();
        let voicing: Style = self.params.voicing.value().into();
        let model = Model {
            session: &session,
            voicing,
            active: self.shared.active.load(Ordering::Relaxed),
            learn_armed: self.shared.learn_armed.load(Ordering::Relaxed),
            user: &self.user,
        };
        for action in self.view.show(ui, &model) {
            self.apply(action);
        }
    }
}
