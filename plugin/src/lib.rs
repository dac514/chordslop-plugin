//! ChordSlop as a CLAP note effect: pads in, voiced chords out to the next device.
//!
//! The session (pads, key, mode, preset, MIDI mapping) is saved with the project. The voicing is
//! a host parameter, so it can be automated. The window edits the session and builds a
//! [`ChordTable`] for the audio thread, which only looks chords up.

mod editor;
pub mod engine;
pub mod held;

use chordslop_core::session::Session;
use chordslop_core::voicing::Style;
use engine::{ChordTable, Engine};
use held::Out;
use nice_plug::params::persist::PersistentField;
use nice_plug::{
    editor::dpi::LogicalSize,
    midi::{Channel, Key, VoiceID},
    prelude::*,
};
use nice_plug_egui::{EguiEditor, EguiEditorState, EguiNiceSettings, RepaintNotifier};
use std::sync::{
    Arc, Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard,
    atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering},
};

const WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(560.0, 520.0);
const GUI_TO_AUDIO_CAPACITY: usize = 256;

/// The velocity of chords from the plugin window.
const GUI_VELOCITY: f32 = 0.8;

/// The voicing styles as a host parameter.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoicingParam {
    #[id = "close"]
    Close,
    #[id = "open"]
    Open,
    #[id = "wide"]
    Wide,
}

impl From<VoicingParam> for Style {
    fn from(v: VoicingParam) -> Self {
        match v {
            VoicingParam::Close => Style::Close,
            VoicingParam::Open => Style::Open,
            VoicingParam::Wide => Style::Wide,
        }
    }
}

impl From<Style> for VoicingParam {
    fn from(s: Style) -> Self {
        match s {
            Style::Close => VoicingParam::Close,
            Style::Open => VoicingParam::Open,
            Style::Wide => VoicingParam::Wide,
        }
    }
}

#[derive(Params)]
pub struct ChordSlopParams {
    #[id = "voicing"]
    pub voicing: EnumParam<VoicingParam>,
    /// Saved with the project.
    #[persist = "session"]
    pub session: SessionField,
}

impl ChordSlopParams {
    fn new(shared: Arc<Shared>) -> Self {
        Self {
            voicing: EnumParam::new("Voicing", VoicingParam::Open),
            session: SessionField { session: RwLock::new(Session::default()), shared },
        }
    }
}

/// The saved session. Loading it (a project, or a host preset) repairs it and hands its chords to
/// the audio thread at once, because the host may load state while the plugin is active.
pub struct SessionField {
    session: RwLock<Session>,
    shared: Arc<Shared>,
}

impl SessionField {
    pub fn read(&self) -> RwLockReadGuard<'_, Session> {
        self.session.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn write(&self) -> RwLockWriteGuard<'_, Session> {
        self.session.write().unwrap_or_else(|e| e.into_inner())
    }
}

impl<'a> PersistentField<'a, Session> for SessionField {
    fn set(&self, mut new_value: Session) {
        new_value.normalize();
        self.shared.publish(&new_value);
        *self.write() = new_value;
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&Session) -> R,
    {
        f(&self.read())
    }
}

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

fn bump(counter: &AtomicU32) {
    counter.fetch_add(1, Ordering::Relaxed);
}

/// State shared by the window and the audio thread.
pub struct Shared {
    table_in: Mutex<triple_buffer::Input<ChordTable>>,
    /// The window asked to learn the low note from the next incoming note.
    pub learn_armed: AtomicBool,
    /// The note learned by the audio thread, or -1.
    pub learned: AtomicI32,
    /// One bit per sounding pad.
    pub active: AtomicU32,
    pub counters: Counters,
}

impl Shared {
    /// Build the chord table for a session and hand it to the audio thread. Never call it from
    /// the audio thread: it allocates.
    pub fn publish(&self, session: &Session) {
        let table = ChordTable::new(session);
        if let Ok(mut input) = self.table_in.lock() {
            input.write(table);
        }
    }
}

/// A message from the plugin window to the audio thread.
#[derive(Debug, Clone, Copy)]
pub enum GuiMsg {
    PadDown(u8),
    PadUp(u8),
}

pub struct ChordSlop {
    params: Arc<ChordSlopParams>,
    shared: Arc<Shared>,
    table: triple_buffer::Output<ChordTable>,
    editor_state: Arc<EguiEditorState>,
    repaint_notifier: RepaintNotifier,
    from_gui: rtrb::Consumer<GuiMsg>,
    initial_editor: Option<editor::ChordSlopEditor>,
    engine: Engine,
    was_playing: bool,
    /// The note that was learned: its note-off is not passed on.
    swallow: Option<(u8, u8)>,
}

impl Default for ChordSlop {
    fn default() -> Self {
        let (table_in, table) = triple_buffer::triple_buffer(&ChordTable::default());
        let shared = Arc::new(Shared {
            table_in: Mutex::new(table_in),
            learn_armed: AtomicBool::new(false),
            learned: AtomicI32::new(-1),
            active: AtomicU32::new(0),
            counters: Counters::default(),
        });
        let params = Arc::new(ChordSlopParams::new(shared.clone()));
        let (to_audio, from_gui) = rtrb::RingBuffer::new(GUI_TO_AUDIO_CAPACITY);
        Self {
            initial_editor: Some(editor::ChordSlopEditor::new(
                params.clone(),
                shared.clone(),
                to_audio,
            )),
            params,
            shared,
            table,
            editor_state: EguiEditorState::from_size(WINDOW_SIZE, 1.0),
            repaint_notifier: RepaintNotifier::new(),
            from_gui,
            engine: Engine::default(),
            was_playing: false,
            swallow: None,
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
        Ok(()) if matches!(out, Out::On { .. }) => bump(&counters.notes_out),
        Ok(()) => {}
        Err(_) => bump(&counters.send_failed),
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

    type Editor = EguiEditor<editor::ChordSlopEditor>;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        nice_plug_egui::create_egui_editor(
            self.editor_state.clone(),
            self.repaint_notifier.clone(),
            EguiNiceSettings::new(),
            self.initial_editor.take()?,
        )
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        _buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        // Loading state publishes its chords already (see `SessionField`). Do it again here, so
        // the first activation never plays a table built before the session was repaired.
        let mut session = self.params.session.write();
        session.normalize();
        self.shared.publish(&session);
        true
    }

    fn process(
        &mut self,
        _buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let counters = &self.shared.counters;
        let table = self.table.read();
        let style: Style = self.params.voicing.value().into();
        let engine = &mut self.engine;

        // When the transport stops, stop the chords that clips started. This goes first, so its
        // note-offs at timing 0 come before this buffer's events.
        let playing = context.transport().playing;
        if self.was_playing && !playing {
            for ch in 0..16 {
                engine.release_channel(ch, |o| send(context, counters, 0, 0.0, o));
            }
        }
        self.was_playing = playing;

        // Window pads play at the start of the buffer.
        while let Ok(msg) = self.from_gui.pop() {
            match msg {
                GuiMsg::PadDown(pad) => engine
                    .gui_down(table, style, pad, |o| send(context, counters, 0, GUI_VELOCITY, o)),
                GuiMsg::PadUp(pad) => engine.gui_up(pad, |o| send(context, counters, 0, 0.0, o)),
            }
        }

        while let Some(event) = context.next_event() {
            match event {
                NoteEvent::NoteOn { timing, channel, key: Key::Number(key), velocity, .. } => {
                    bump(&counters.notes_in);
                    let ch = channel.number().unwrap_or(0);
                    if self.shared.learn_armed.swap(false, Ordering::Relaxed) {
                        self.shared.learned.store(key as i32, Ordering::Relaxed);
                        self.swallow = Some((ch, key));
                        self.repaint_notifier.request_repaint();
                        continue;
                    }
                    let played = engine.note_on(table, style, ch, key, |o| {
                        send(context, counters, timing, velocity, o)
                    });
                    if !played && context.try_send_event(event).is_err() {
                        bump(&counters.send_failed);
                    }
                }
                NoteEvent::NoteOff { timing, channel, key: Key::Number(key), .. }
                | NoteEvent::Choke { timing, channel, key: Key::Number(key), .. } => {
                    let ch = channel.number().unwrap_or(0);
                    if self.swallow == Some((ch, key)) {
                        self.swallow = None;
                        continue;
                    }
                    let released =
                        engine.note_off(ch, key, |o| send(context, counters, timing, 0.0, o));
                    if !released && context.try_send_event(event).is_err() {
                        bump(&counters.send_failed);
                    }
                }
                NoteEvent::NoteOff { timing, channel, .. }
                | NoteEvent::Choke { timing, channel, .. } => {
                    // A note-off or choke for any key: stop the channel's chords, and pass the
                    // event on.
                    let channels = match channel.number() {
                        Some(ch) => ch..ch + 1,
                        None => 0..16,
                    };
                    for ch in channels {
                        engine.release_channel(ch, |o| send(context, counters, timing, 0.0, o));
                    }
                    if context.try_send_event(event).is_err() {
                        bump(&counters.send_failed);
                    }
                }
                // Everything else (CCs, pitch bend, pressure) goes on unchanged.
                other => {
                    if context.try_send_event(other).is_err() {
                        bump(&counters.send_failed);
                    }
                }
            }
        }

        let mask = engine.active_mask();
        if self.shared.active.swap(mask, Ordering::Relaxed) != mask {
            self.repaint_notifier.request_repaint();
        }

        // A note effect has no audio input, so it is never "quiet". KeepAlive stops the host from
        // suspending the plugin, which would leave window pads unheard.
        ProcessStatus::KeepAlive
    }

    fn reset(&mut self) {
        // The host has stopped every note. Forget them, or a later chord that shares a note
        // would send no note-on for it.
        self.engine.reset();
        self.swallow = None;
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
