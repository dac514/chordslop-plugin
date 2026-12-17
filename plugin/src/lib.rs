//! ChordSlop spike: a note effect that turns each incoming note into a major triad.
//!
//! It proves the path before the real port. Notes come in, chords go out to the next device, and
//! a button in the plugin window plays a C major chord through the same output.

pub mod held;

use egui::Vec2;
use held::{Chord, Held, Out, Trigger};
use nice_plug::{
    context::gui::GuiContext,
    editor::dpi::LogicalSize,
    midi::{Channel, Key, VoiceID},
    prelude::*,
};
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, NiceEguiApp, RepaintNotifier, create_egui_editor,
};
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

const WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(360.0, 220.0);
const GUI_TO_AUDIO_CAPACITY: usize = 256;

/// The velocity of chords from the plugin window.
const GUI_VELOCITY: f32 = 0.8;

/// The notes of a major triad on `root`.
pub fn major_triad(root: u8) -> Chord {
    let r = root as i32;
    Chord::from_notes(&[r, r + 4, r + 7])
}

/// A message from the plugin window to the audio thread.
#[derive(Debug, Clone, Copy)]
pub enum GuiMsg {
    PadDown { pad: u8, root: u8 },
    PadUp { pad: u8 },
}

#[derive(Params, Default)]
struct ChordSlopParams {}

/// Note counts shown in the window, so a failed test shows where the notes stopped.
#[derive(Default)]
pub struct Counters {
    /// Note-ons the host sent to the plugin.
    pub notes_in: AtomicU32,
    /// Note-ons the plugin sent to the next device.
    pub notes_out: AtomicU32,
    /// Events the host refused to take.
    pub send_failed: AtomicU32,
}

impl Counters {
    fn bump(counter: &AtomicU32) {
        counter.fetch_add(1, Ordering::Relaxed);
    }
}

pub struct ChordSlop {
    params: Arc<ChordSlopParams>,
    editor_state: Arc<EguiEditorState>,
    repaint_notifier: RepaintNotifier,
    from_gui: rtrb::Consumer<GuiMsg>,
    initial_editor: Option<ChordSlopEditor>,
    held: Box<Held>,
    was_playing: bool,
    counters: Arc<Counters>,
}

impl Default for ChordSlop {
    fn default() -> Self {
        let (to_audio, from_gui) = rtrb::RingBuffer::new(GUI_TO_AUDIO_CAPACITY);
        let counters = Arc::new(Counters::default());
        Self {
            params: Arc::new(ChordSlopParams::default()),
            editor_state: EguiEditorState::from_size(WINDOW_SIZE, 1.0),
            repaint_notifier: RepaintNotifier::new(),
            from_gui,
            initial_editor: Some(ChordSlopEditor {
                gui: None,
                to_audio,
                pad_down: false,
                counters: counters.clone(),
            }),
            held: Box::default(),
            was_playing: false,
            counters,
        }
    }
}

/// Send one output note to the next device.
fn send<P: Plugin>(
    context: &mut impl ProcessContext<P>,
    counters: &Counters,
    timing: u32,
    velocity: f32,
    out: Out,
) {
    let event = match out {
        Out::On { channel, key } => NoteEvent::NoteOn {
            timing,
            voice_id: VoiceID::Wildcard,
            channel: Channel::Number(channel),
            key: Key::Number(key),
            velocity,
        },
        Out::Off { channel, key } => NoteEvent::NoteOff {
            timing,
            voice_id: VoiceID::Wildcard,
            channel: Channel::Number(channel),
            key: Key::Number(key),
            velocity: 0.0,
        },
    };
    match context.try_send_event(event) {
        Ok(()) if matches!(out, Out::On { .. }) => Counters::bump(&counters.notes_out),
        Ok(()) => {}
        Err(_) => Counters::bump(&counters.send_failed),
    }
}

impl Plugin for ChordSlop {
    const NAME: &'static str = "ChordSlop";
    const VENDOR: &'static str = "dac514";
    const URL: &'static str = "https://github.com/dac514/chordslop-plugin";
    const EMAIL: &'static str = "dac.chartrand@gmail.com";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[];
    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type Editor = EguiEditor<ChordSlopEditor>;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        create_egui_editor(
            self.editor_state.clone(),
            self.repaint_notifier.clone(),
            EguiNiceSettings::new(),
            self.initial_editor.take()?,
        )
    }

    fn process(
        &mut self,
        _buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let counters = &*self.counters;
        let in_before = counters.notes_in.load(Ordering::Relaxed);
        let out_before = counters.notes_out.load(Ordering::Relaxed);

        // When the transport stops, stop the chords that clips started. This goes first, so its
        // note-offs at timing 0 come before this buffer's events. Window pads keep playing while
        // their button is down.
        let playing = context.transport().playing;
        if self.was_playing && !playing {
            for ch in 0..16 {
                self.held.release_channel(ch, |o| send(context, counters, 0, 0.0, o));
            }
        }
        self.was_playing = playing;

        // Window pads play at the start of the buffer.
        while let Ok(msg) = self.from_gui.pop() {
            match msg {
                GuiMsg::PadDown { pad, root } => {
                    self.held.press(Trigger::Gui { pad }, 0, major_triad(root), |o| {
                        send(context, counters, 0, GUI_VELOCITY, o)
                    });
                }
                GuiMsg::PadUp { pad } => {
                    self.held.release(Trigger::Gui { pad }, |o| send(context, counters, 0, 0.0, o));
                }
            }
        }

        while let Some(event) = context.next_event() {
            match event {
                NoteEvent::NoteOn { timing, channel, key: Key::Number(key), velocity, .. } => {
                    Counters::bump(&counters.notes_in);
                    let ch = channel.number().unwrap_or(0);
                    self.held.press(
                        Trigger::Note { channel: ch, key },
                        ch,
                        major_triad(key),
                        |o| send(context, counters, timing, velocity, o),
                    );
                }
                NoteEvent::NoteOff { timing, channel, key, .. }
                | NoteEvent::Choke { timing, channel, key, .. } => match (channel.number(), key) {
                    (Some(ch), Key::Number(key)) => {
                        self.held.release(Trigger::Note { channel: ch, key }, |o| {
                            send(context, counters, timing, 0.0, o)
                        });
                    }
                    (Some(ch), Key::Wildcard) => {
                        self.held.release_channel(ch, |o| send(context, counters, timing, 0.0, o));
                    }
                    (None, _) => {
                        for ch in 0..16 {
                            self.held
                                .release_channel(ch, |o| send(context, counters, timing, 0.0, o));
                        }
                    }
                },
                // Everything else (CCs, pitch bend, pressure) goes on unchanged.
                other => {
                    if context.try_send_event(other).is_err() {
                        Counters::bump(&counters.send_failed);
                    }
                }
            }
        }

        if counters.notes_in.load(Ordering::Relaxed) != in_before
            || counters.notes_out.load(Ordering::Relaxed) != out_before
        {
            self.repaint_notifier.request_repaint();
        }

        // A note effect has no audio input, so it is never "quiet". KeepAlive stops the host from
        // suspending the plugin, which would leave window pads unheard.
        ProcessStatus::KeepAlive
    }

    fn reset(&mut self) {
        // The host has stopped every note. Forget them, or a later chord that shares a note
        // would send no note-on for it.
        *self.held = Held::default();
    }
}

/// The plugin window.
pub struct ChordSlopEditor {
    gui: Option<GuiContext>,
    to_audio: rtrb::Producer<GuiMsg>,
    pad_down: bool,
    counters: Arc<Counters>,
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
        if self.pad_down {
            let _ = self.to_audio.push(GuiMsg::PadUp { pad: 0 });
            self.pad_down = false;
        }
        self.gui = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut nice_plug_egui::Frame) {
        ui.vertical_centered(|ui| {
            ui.add_space(12.0);
            ui.heading("ChordSlop spike");
            ui.label("Each incoming note plays a major triad.");
            ui.add_space(12.0);
            let button = egui::Button::new("Hold: C major").min_size(Vec2::new(160.0, 48.0));
            let down = ui.add(button).is_pointer_button_down_on();
            if down != self.pad_down {
                let msg = if down {
                    GuiMsg::PadDown { pad: 0, root: 60 }
                } else {
                    GuiMsg::PadUp { pad: 0 }
                };
                if self.to_audio.push(msg).is_ok() {
                    self.pad_down = down;
                }
            }
            ui.add_space(12.0);
            let c = &self.counters;
            ui.label(format!(
                "Notes in: {}   Notes out: {}   Refused: {}",
                c.notes_in.load(Ordering::Relaxed),
                c.notes_out.load(Ordering::Relaxed),
                c.send_failed.load(Ordering::Relaxed),
            ));
        });
    }
}

impl ClapPlugin for ChordSlop {
    const CLAP_ID: &'static str = "com.dac514.chordslop";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Chord pads as a note effect");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::NoteEffect, ClapFeature::Utility];
}

nice_export_clap!(ChordSlop);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triad_is_major() {
        assert_eq!(major_triad(60).notes(), &[60, 64, 67]);
        assert_eq!(major_triad(125).notes(), &[125]);
    }
}
