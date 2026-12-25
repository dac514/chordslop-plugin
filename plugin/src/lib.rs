//! ChordSlop as a CLAP note effect: pads in, voiced chords out to the next device.
//!
//! The session (pads, key, mode, preset, MIDI mapping) is saved with the project. The voicing is
//! a host parameter, so it can be automated. The window edits the session and builds a
//! [`ChordTable`] for the audio thread, which only looks chords up.

mod editor;
pub mod engine;
pub mod held;
mod sync;
pub mod view;
mod window_size;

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
use nice_plug_egui::{EguiEditorState, EguiNiceSettings, RepaintNotifier};
use std::sync::{
    Arc, Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard,
    atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering},
};

const WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(view::WIDTH, view::HEIGHT);
const GUI_TO_AUDIO_CAPACITY: usize = 256;

/// The velocity of a chord: between the fixed level and the velocity played, by the sensitivity.
/// A sensitivity of 1 passes the velocity played, 0 gives the fixed level. All values are 0 to 1.
pub fn chord_velocity(played: f32, fixed: f32, sensitivity: f32) -> f32 {
    (fixed + (played - fixed) * sensitivity).clamp(1.0 / 127.0, 1.0)
}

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

/// The key as a host parameter.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyParam {
    #[id = "c"]
    C,
    #[id = "c#"]
    #[name = "C# / Db"]
    Cs,
    #[id = "d"]
    D,
    #[id = "d#"]
    #[name = "D# / Eb"]
    Ds,
    #[id = "e"]
    E,
    #[id = "f"]
    F,
    #[id = "f#"]
    #[name = "F# / Gb"]
    Fs,
    #[id = "g"]
    G,
    #[id = "g#"]
    #[name = "G# / Ab"]
    Gs,
    #[id = "a"]
    A,
    #[id = "a#"]
    #[name = "A# / Bb"]
    As,
    #[id = "b"]
    B,
}

impl KeyParam {
    const ALL: [KeyParam; 12] = [
        KeyParam::C,
        KeyParam::Cs,
        KeyParam::D,
        KeyParam::Ds,
        KeyParam::E,
        KeyParam::F,
        KeyParam::Fs,
        KeyParam::G,
        KeyParam::Gs,
        KeyParam::A,
        KeyParam::As,
        KeyParam::B,
    ];

    /// The key with a pitch class (0 is C).
    pub fn from_index(pc: i32) -> Self {
        Self::ALL[pc.rem_euclid(12) as usize]
    }
}

/// The mode as a host parameter. `ModeParam as usize + 1` is the core's mode number.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeParam {
    #[id = "ionian"]
    #[name = "Ionian (major)"]
    Ionian,
    #[id = "dorian"]
    Dorian,
    #[id = "phrygian"]
    Phrygian,
    #[id = "lydian"]
    Lydian,
    #[id = "mixolydian"]
    Mixolydian,
    #[id = "aeolian"]
    #[name = "Aeolian (minor)"]
    Aeolian,
    #[id = "locrian"]
    Locrian,
}

impl ModeParam {
    const ALL: [ModeParam; 7] = [
        ModeParam::Ionian,
        ModeParam::Dorian,
        ModeParam::Phrygian,
        ModeParam::Lydian,
        ModeParam::Mixolydian,
        ModeParam::Aeolian,
        ModeParam::Locrian,
    ];

    /// The mode with the core's number (1 is Ionian).
    pub fn from_index(mode: usize) -> Self {
        Self::ALL[mode.clamp(1, 7) - 1]
    }
}

#[derive(Params)]
pub struct ChordSlopParams {
    #[id = "voicing"]
    pub voicing: EnumParam<VoicingParam>,
    #[id = "key"]
    pub key: EnumParam<KeyParam>,
    #[id = "mode"]
    pub mode: EnumParam<ModeParam>,
    /// A factory preset, by its place in the preset menu.
    #[id = "preset"]
    pub preset: IntParam,
    #[id = "transpose"]
    pub transpose: BoolParam,
    /// The velocity of window clicks, and the level that the sensitivity pulls towards.
    #[id = "velocity"]
    pub velocity: IntParam,
    /// 100%: chords play at the velocity played. 0%: at the Velocity level.
    #[id = "sensitivity"]
    pub sensitivity: FloatParam,
    /// Saved with the project.
    #[persist = "session"]
    pub session: SessionField,
}

impl ChordSlopParams {
    fn new(shared: Arc<Shared>) -> Self {
        let factory = chordslop_core::presets::FACTORY;
        let default = factory
            .iter()
            .position(|p| p.name == chordslop_core::presets::DEFAULT_NAME)
            .unwrap_or(0) as i32;
        Self {
            voicing: EnumParam::new("Voicing", VoicingParam::Open),
            key: EnumParam::new("Key", KeyParam::C),
            mode: EnumParam::new("Mode", ModeParam::Ionian),
            preset: IntParam::new(
                "Preset",
                default,
                IntRange::Linear { min: 0, max: factory.len() as i32 - 1 },
            )
            .with_value_to_string(Arc::new(|v| {
                chordslop_core::presets::FACTORY
                    .get(v as usize)
                    .map_or_else(|| v.to_string(), |p| p.name.to_string())
            }))
            .with_string_to_value(Arc::new(|text| {
                let text = text.trim();
                chordslop_core::presets::FACTORY
                    .iter()
                    .position(|p| p.name.eq_ignore_ascii_case(text))
                    .map(|i| i as i32)
                    .or_else(|| text.parse().ok())
            })),
            transpose: BoolParam::new("Transpose pads with key", true),
            velocity: IntParam::new("Velocity", 100, IntRange::Linear { min: 1, max: 127 }),
            sensitivity: FloatParam::new(
                "Velocity sensitivity",
                1.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0))
            .with_string_to_value(formatters::s2v_f32_percentage()),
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
        // The host restores the parameters before this field. Their values belong to this session,
        // so they must not be applied to it as changes (a stale Preset parameter would replace a
        // user preset).
        self.shared.state_loaded.store(true, Ordering::Relaxed);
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
    /// The last note-on received: `key << 16 | velocity in << 8 | velocity out`, all 0 to 127,
    /// plus 1 << 24 so that 0 means none yet. The window shows it.
    pub last_note: AtomicU32,
    pub counters: Counters,
    /// The host parameters last applied to the session.
    pub seen: sync::Seen,
    /// A background task to apply them is on its way.
    sync_pending: AtomicBool,
    /// Saved state was just loaded: take the parameters as applied.
    pub state_loaded: AtomicBool,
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

/// Work the audio thread hands to a background thread.
#[derive(Debug, Clone, Copy)]
pub enum Task {
    /// Apply changed host parameters (key, mode, preset, transpose) to the session.
    Sync,
}

/// A message from the plugin window to the audio thread. Every variant is `Copy`, so sending one
/// never allocates.
#[derive(Debug, Clone, Copy)]
pub enum GuiMsg {
    /// A pad pressed in the window.
    PadDown(u8),
    /// A chord that is not a pad (the circle), pressed in a window slot.
    ChordDown(u8, held::Chord),
    /// A window slot let go.
    Up(u8),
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
            last_note: AtomicU32::new(0),
            counters: Counters::default(),
            seen: sync::Seen::default(),
            sync_pending: AtomicBool::new(false),
            state_loaded: AtomicBool::new(false),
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

    type Editor = window_size::ChordSlopWindow;
    type SysExMessage = ();
    type BackgroundTask = Task;

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn task_executor(&mut self) -> TaskExecutor<Self> {
        let params = self.params.clone();
        let shared = self.shared.clone();
        Box::new(move |task| match task {
            Task::Sync => {
                shared.sync_pending.store(false, Ordering::Relaxed);
                sync::apply(&params, &shared, &editor::load_user_presets());
            }
        })
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        let inner = nice_plug_egui::create_egui_editor(
            self.editor_state.clone(),
            self.repaint_notifier.clone(),
            EguiNiceSettings::new(),
            self.initial_editor.take()?,
        )?;
        Some(window_size::ChordSlopWindow::new(inner, WINDOW_SIZE))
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
        drop(session);
        // The saved session already holds what the saved parameters show.
        sync::mark_seen(&self.params, &self.shared);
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
        let fixed = self.params.velocity.value() as f32 / 127.0;
        let sensitivity = self.params.sensitivity.value();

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
                GuiMsg::PadDown(pad) => {
                    engine.gui_down(table, style, pad, |o| send(context, counters, 0, fixed, o))
                }
                GuiMsg::ChordDown(slot, chord) => {
                    engine.gui_chord_down(slot, chord, |o| send(context, counters, 0, fixed, o))
                }
                GuiMsg::Up(slot) => engine.gui_up(slot, |o| send(context, counters, 0, 0.0, o)),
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
                    let out = chord_velocity(velocity, fixed, sensitivity);
                    let to_127 = |v: f32| (v * 127.0).round().clamp(0.0, 127.0) as u32;
                    self.shared.last_note.store(
                        1 << 24 | (key as u32) << 16 | to_127(velocity) << 8 | to_127(out),
                        Ordering::Relaxed,
                    );
                    self.repaint_notifier.request_repaint();
                    let played = engine.note_on(table, style, ch, key, |o| {
                        send(context, counters, timing, out, o)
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

        // Key, mode, preset or transpose changed in the host: apply it off the audio thread.
        if sync::changed(&self.params, &self.shared)
            && !self.shared.sync_pending.swap(true, Ordering::Relaxed)
        {
            context.execute_background(Task::Sync);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn velocity_follows_the_sensitivity() {
        assert_eq!(chord_velocity(0.3, 0.8, 1.0), 0.3, "100% passes the velocity played");
        assert_eq!(chord_velocity(0.3, 0.8, 0.0), 0.8, "0% gives the fixed level");
        assert!((chord_velocity(0.2, 0.8, 0.5) - 0.5).abs() < 1e-6, "50% is half way");
        assert!(chord_velocity(0.0, 0.0, 1.0) > 0.0, "a note-on never has velocity 0");
    }

    #[test]
    fn loading_a_project_keeps_a_user_preset() {
        let plugin = ChordSlop::default();
        let (params, shared) = (&plugin.params, &plugin.shared);
        sync::mark_seen(params, shared);
        // The host restores the parameters first: the Preset parameter still names the last
        // factory preset picked, Gospel / R&B.
        let gospel = chordslop_core::presets::FACTORY
            .iter()
            .position(|p| p.name.starts_with("Gospel"))
            .unwrap() as i32;
        use nice_plug::params::InternalParamMut;
        unsafe { params.preset._internal_set_plain_value(gospel) };
        // Then the session, which came from the user's own preset.
        let mut saved = Session::default();
        saved.set_key(7, None);
        saved.preset_name = Some("DacTest".into());
        saved.dirty = false;
        params.session.set(saved.clone());
        assert!(!sync::changed(params, shared), "restored parameters are not changes");
        sync::apply(params, shared, &Default::default());
        assert_eq!(params.session.read().preset_name.as_deref(), Some("DacTest"));
        assert_eq!(params.session.read().pads, saved.pads);
    }
}
