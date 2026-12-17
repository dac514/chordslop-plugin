//! The plugin window: key, mode, preset, voicing, the 4x4 pads and the MIDI mapping.
//!
//! Every change goes through [`ChordSlopEditor::edit`], which updates the saved session and
//! hands a new chord table to the audio thread.

use crate::{ChordSlopParams, GuiMsg, Shared, VoicingParam};
use chordslop_core::circle;
use chordslop_core::colors::{Palette, Rgb};
use chordslop_core::input::Layout;
use chordslop_core::pads::{self, COUNT};
use chordslop_core::presets::{self, Preset};
use chordslop_core::session::Session;
use chordslop_core::theory::{self, MODES};
use chordslop_core::voicing::Style;
use egui::{Color32, RichText, Sense, Vec2};
use nice_plug::context::gui::GuiContext;
use nice_plug_egui::NiceEguiApp;
use std::sync::Arc;
use std::sync::atomic::Ordering;

const PAD_SIZE: Vec2 = Vec2::new(122.0, 64.0);
/// The base colour the pad palette is built around, as Renoise's default button.
const BUTTON: Rgb = [70, 70, 70];

fn color(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub struct ChordSlopEditor {
    params: Arc<ChordSlopParams>,
    shared: Arc<Shared>,
    to_audio: rtrb::Producer<GuiMsg>,
    gui: Option<GuiContext>,
    /// The window pad under the pressed mouse button.
    held_pad: Option<u8>,
    status: String,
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
            held_pad: None,
            status: String::new(),
        }
    }

    /// Change the session, then hand the new chords to the audio thread.
    fn edit(&mut self, f: impl FnOnce(&mut Session, Option<&'static Preset>)) {
        let mut session = self.params.session.write();
        let origin = session.preset_name.as_deref().and_then(presets::find);
        f(&mut session, origin);
        self.shared.publish(&session);
    }

    fn set_voicing(&self, style: Style) {
        if let Some(gui) = &self.gui {
            let setter = gui.param_setter();
            setter.begin_set_parameter(&self.params.voicing);
            setter.set_parameter(&self.params.voicing, VoicingParam::from(style));
            setter.end_set_parameter(&self.params.voicing);
        }
    }

    fn press(&mut self, pad: Option<u8>) {
        if pad == self.held_pad {
            return;
        }
        if let Some(old) = self.held_pad.take() {
            let _ = self.to_audio.push(GuiMsg::PadUp(old));
        }
        if let Some(new) = pad
            && self.to_audio.push(GuiMsg::PadDown(new)).is_ok()
        {
            self.held_pad = Some(new);
        }
    }

    fn header(&mut self, ui: &mut egui::Ui, s: &Session) {
        ui.horizontal(|ui| {
            let flats = theory::prefers_flats(s.key, s.mode);
            let mut key = s.key;
            egui::ComboBox::from_label("Key")
                .selected_text(theory::note_name(key, flats))
                .width(60.0)
                .show_ui(ui, |ui| {
                    for k in 0..12 {
                        ui.selectable_value(&mut key, k, theory::note_name(k, flats));
                    }
                });
            if key != s.key {
                self.edit(|s, o| s.set_key(key, o));
            }

            let mut mode = s.mode;
            egui::ComboBox::from_label("Mode")
                .selected_text(theory::mode(mode).name)
                .width(130.0)
                .show_ui(ui, |ui| {
                    for (i, m) in MODES.iter().enumerate() {
                        ui.selectable_value(&mut mode, i + 1, m.name);
                    }
                });
            if mode != s.mode {
                self.edit(|s, o| s.change_mode(mode, o));
            }
        });

        ui.horizontal(|ui| {
            let name = s.preset_name.as_deref().unwrap_or("(none)");
            let shown = if s.dirty { format!("{name} *") } else { name.to_string() };
            let mut chosen: Option<&'static Preset> = None;
            egui::ComboBox::from_label("Preset").selected_text(shown).width(260.0).show_ui(
                ui,
                |ui| {
                    for p in presets::FACTORY {
                        let on = s.preset_name.as_deref() == Some(p.name.as_ref());
                        if ui
                            .selectable_label(on, p.name.as_ref())
                            .on_hover_text(p.desc.as_ref())
                            .clicked()
                        {
                            chosen = Some(p);
                        }
                    }
                },
            );
            if let Some(p) = chosen {
                self.edit(|s, _| s.load_preset(p));
                self.status = format!("{}. {}", p.name, p.desc);
            }
        });
    }

    fn voicing_row(&mut self, ui: &mut egui::Ui, s: &Session) {
        ui.horizontal(|ui| {
            ui.label("Voicing");
            let current: Style = self.params.voicing.value().into();
            for style in Style::ALL {
                if ui.selectable_label(current == style, style.name()).clicked() {
                    self.set_voicing(style);
                }
            }
            ui.separator();
            let mut transpose = s.transpose_pads;
            if ui
                .checkbox(&mut transpose, "Transpose pads with key")
                .on_hover_text("When on, the pads move with the key.")
                .changed()
            {
                self.edit(|s, _| s.transpose_pads = transpose);
            }
        });
    }

    fn grid(&mut self, ui: &mut egui::Ui, s: &Session) {
        let palette = Palette::new(Some(BUTTON));
        let active = self.shared.active.load(Ordering::Relaxed);
        let mut pressed: Option<u8> = None;
        egui::Grid::new("pads").spacing(Vec2::splat(6.0)).show(ui, |ui| {
            for (i, pad) in s.pads.iter().take(COUNT).enumerate() {
                let (name, numeral, _) = pad.label(s.key, s.mode);
                let level = (!pad.is_empty()).then(|| circle::pad_level(pad, s.key, s.mode));
                let mut fill = palette.for_level(level);
                if fill == [0, 0, 0] {
                    fill = palette.base;
                }
                if active & (1 << i) != 0 {
                    fill = palette.highlight(fill);
                }
                let note = s.layout_note(i);
                let text = if pad.is_empty() {
                    RichText::new(format!("\n\n{note}")).small()
                } else {
                    RichText::new(format!("{name}\n{numeral}\n{note}")).color(Color32::WHITE)
                };
                let response = ui.add_sized(
                    PAD_SIZE,
                    egui::Button::new(text).fill(color(fill)).sense(Sense::click_and_drag()),
                );
                if response.is_pointer_button_down_on() {
                    pressed = Some(i as u8);
                }
                if (i + 1) % 4 == 0 {
                    ui.end_row();
                }
            }
        });
        self.press(pressed);
    }

    fn fit_row(&mut self, ui: &mut egui::Ui, s: &Session) {
        ui.horizontal(|ui| {
            let (in_key, total) = pads::fit(&s.pads, s.key, s.mode);
            ui.label(format!("{in_key} of {total} pads are in the key."));
            let better = pads::best_fit(&s.pads, s.key, s.mode).0 != 0;
            let fit = ui
                .add_enabled(better, egui::Button::new("Fit pads to key"))
                .on_hover_text("Move all pads together to where the most of them are in the key.");
            if fit.clicked() {
                let mut result = None;
                self.edit(|s, o| result = s.fit_pads(o));
                if let Some(f) = result {
                    let dir = if f.delta < 0 { "down" } else { "up" };
                    let n = f.delta.abs();
                    let plural = if n == 1 { "" } else { "s" };
                    self.status = format!(
                        "Moved the pads {dir} {n} semitone{plural}. {} of {} are in the key.",
                        f.in_key, f.total
                    );
                }
            }
        });
    }

    fn midi_row(&mut self, ui: &mut egui::Ui, s: &Session) {
        ui.horizontal(|ui| {
            let mut layout = s.layout;
            egui::ComboBox::from_label("Pad layout").selected_text(layout.name()).show_ui(
                ui,
                |ui| {
                    for l in Layout::ALL {
                        ui.selectable_value(&mut layout, l, l.name());
                    }
                },
            );
            if layout != s.layout {
                self.edit(|s, _| s.layout = layout);
            }
            ui.separator();
            ui.label(format!("Low note: {}", s.low_note));
            let armed = self.shared.learn_armed.load(Ordering::Relaxed);
            let label = if armed { "Hit the lowest pad..." } else { "Learn" };
            if ui
                .selectable_label(armed, label)
                .on_hover_text("Press, then hit the lowest pad of your controller.")
                .clicked()
            {
                self.shared.learn_armed.store(!armed, Ordering::Relaxed);
            }
        });
    }

    fn footer(&self, ui: &mut egui::Ui) {
        let c = &self.shared.counters;
        ui.label(
            RichText::new(format!(
                "Notes in: {}   Notes out: {}   Refused: {}",
                c.notes_in.load(Ordering::Relaxed),
                c.notes_out.load(Ordering::Relaxed),
                c.send_failed.load(Ordering::Relaxed),
            ))
            .small(),
        );
        if !self.status.is_empty() {
            ui.label(RichText::new(&self.status).small());
        }
    }
}

trait LayoutNote {
    /// The controller note that plays the pad at grid index `i` (0-based).
    fn layout_note(&self, i: usize) -> i32;
}

impl LayoutNote for Session {
    fn layout_note(&self, i: usize) -> i32 {
        chordslop_core::input::pad_note(i + 1, self.low_note, self.layout)
    }
}

impl NiceEguiApp for ChordSlopEditor {
    fn build(
        &mut self,
        _egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut nice_plug_egui::Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        self.gui = Some(nice_gui_ctx);
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.press(None);
        self.shared.learn_armed.store(false, Ordering::Relaxed);
        self.gui = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut nice_plug_egui::Frame) {
        let learned = self.shared.learned.swap(-1, Ordering::Relaxed);
        if learned >= 0 {
            self.edit(|s, _| s.low_note = learned);
            self.status = format!("Low note set to {learned}.");
        }
        let session = self.params.session.read().clone();
        egui::Frame::new().inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            self.header(ui, &session);
            self.voicing_row(ui, &session);
            ui.separator();
            self.grid(ui, &session);
            self.fit_row(ui, &session);
            ui.separator();
            self.midi_row(ui, &session);
            self.footer(ui);
        });
    }
}
