//! Keep the session in step with the host parameters Key, Mode, Preset and Transpose pads.
//!
//! The session holds the truth (the pads depend on it). A parameter value is a request: when it
//! differs from the last value seen, the change is applied to the session with the same rules as
//! the window (a key change moves the pads, a mode change rebuilds an unedited preset). The
//! plugin cannot set its own parameters without its window, so a preset that switches the mode
//! leaves the Mode parameter behind until the window opens and [`reconcile`] catches it up.

use crate::{ChordSlopParams, KeyParam, ModeParam, Shared};
use chordslop_core::presets::{self, user::UserPresets};
use chordslop_core::session::Session;
use std::sync::atomic::{AtomicI32, Ordering};

/// The last parameter values applied to the session.
#[derive(Default)]
pub struct Seen {
    key: AtomicI32,
    mode: AtomicI32,
    preset: AtomicI32,
    transpose: AtomicI32,
}

/// The current request of each parameter.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Values {
    key: i32,
    mode: i32,
    preset: i32,
    transpose: i32,
}

fn values(p: &ChordSlopParams) -> Values {
    Values {
        key: p.key.value() as i32,
        mode: p.mode.value() as i32 + 1,
        preset: p.preset.value(),
        transpose: p.transpose.value() as i32,
    }
}

fn seen(s: &Seen) -> Values {
    Values {
        key: s.key.load(Ordering::Relaxed),
        mode: s.mode.load(Ordering::Relaxed),
        preset: s.preset.load(Ordering::Relaxed),
        transpose: s.transpose.load(Ordering::Relaxed),
    }
}

fn store(s: &Seen, v: Values) {
    s.key.store(v.key, Ordering::Relaxed);
    s.mode.store(v.mode, Ordering::Relaxed);
    s.preset.store(v.preset, Ordering::Relaxed);
    s.transpose.store(v.transpose, Ordering::Relaxed);
}

/// Has a parameter changed since it was last applied? Realtime-safe: it only reads and stores
/// atomics. Right after saved state loads, the restored values are taken as applied.
pub fn changed(params: &ChordSlopParams, shared: &Shared) -> bool {
    if shared.state_loaded.swap(false, Ordering::Relaxed) {
        mark_seen(params, shared);
        return false;
    }
    values(params) != seen(&shared.seen)
}

/// Take the current parameter values as applied, without changing the session (a loaded
/// project: its session already holds what the parameters show).
pub fn mark_seen(params: &ChordSlopParams, shared: &Shared) {
    store(&shared.seen, values(params));
}

/// Apply the parameters that changed to the session, and hand the new chords to the audio thread.
/// It allocates: never call it on the audio thread.
pub fn apply(params: &ChordSlopParams, shared: &Shared, user: &UserPresets) {
    let mut session = params.session.write();
    let now = values(params);
    let was = seen(&shared.seen);
    if now == was {
        return;
    }
    let origin =
        |s: &Session| s.preset_name.as_deref().and_then(|n| presets::user::resolve(n, user));
    if now.preset != was.preset
        && let Some(p) = presets::FACTORY.get(now.preset as usize)
    {
        session.load_preset(p);
    }
    if now.key != was.key {
        let o = origin(&session);
        session.set_key(now.key, o.as_ref());
    }
    if now.mode != was.mode {
        let o = origin(&session);
        session.change_mode(now.mode as usize, o.as_ref());
    }
    if now.transpose != was.transpose {
        session.transpose_pads = now.transpose != 0;
    }
    store(&shared.seen, now);
    shared.publish(&session);
}

/// What the window must set so the parameters show the session again.
pub struct Catchup {
    pub key: Option<KeyParam>,
    pub mode: Option<ModeParam>,
    pub transpose: Option<bool>,
    pub preset: Option<i32>,
}

/// Compare the parameters with the session. The window sets the ones returned through its
/// parameter setter and then calls [`mark_seen`], so the change is not applied twice.
pub fn reconcile(params: &ChordSlopParams, session: &Session) -> Catchup {
    let key = KeyParam::from_index(session.key);
    let mode = ModeParam::from_index(session.mode);
    let preset = session
        .preset_name
        .as_deref()
        .and_then(|n| presets::FACTORY.iter().position(|p| p.name == n))
        .map(|i| i as i32);
    Catchup {
        key: (params.key.value() != key).then_some(key),
        mode: (params.mode.value() != mode).then_some(mode),
        transpose: (params.transpose.value() != session.transpose_pads)
            .then_some(session.transpose_pads),
        preset: preset.filter(|i| *i != params.preset.value()),
    }
}
