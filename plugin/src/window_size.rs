//! The editor that the host sees: the egui editor with one change, the size it reports.
//!
//! On Linux the host asks for the size of the window before the window opens. nice-plug-egui
//! does not know the scale of the desktop then, so it reports the size at a scale of 1. When the
//! window opens, baseview takes the scale from `Xft.dpi` and draws the window larger than that.
//! The host keeps the smaller size and cuts the window off. So on Linux this editor reads
//! `Xft.dpi` as baseview does, and reports the size that baseview will draw. The same fix is in
//! the Control Tower plugin.

use crate::editor::ChordSlopEditor;
use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::{LogicalSize, NativeSize};
use nice_plug::editor::{HostMethods, SpawnedEditor};
use nice_plug::prelude::*;
use nice_plug_egui::EguiEditor;
use std::error::Error;

/// The egui editor, with the size that the window will really have.
pub struct ChordSlopWindow {
    inner: EguiEditor<ChordSlopEditor>,
    size: LogicalSize<f32>,
}

impl ChordSlopWindow {
    pub fn new(inner: EguiEditor<ChordSlopEditor>, size: LogicalSize<f32>) -> Self {
        Self { inner, size }
    }
}

impl Editor for ChordSlopWindow {
    type Handle = <EguiEditor<ChordSlopEditor> as Editor>::Handle;

    fn spawn(
        &self,
        parent: Option<ParentWindowHandle>,
        wait_for_parent: bool,
        fallback_scale_factor: Option<f64>,
        gui_context: GuiContext,
        host: Option<HostMethods>,
    ) -> Result<SpawnedEditor<Self::Handle>, Box<dyn Error>> {
        self.inner.spawn(parent, wait_for_parent, fallback_scale_factor, gui_context, host)
    }

    fn size(&self) -> NativeSize<u32> {
        match xft_dpi() {
            Some(dpi) => native_size(self.size, dpi),
            None => self.inner.size(),
        }
    }

    fn resize_hint(&self) -> ResizeHint {
        self.inner.resize_hint()
    }

    fn track_info_updated(&self, info: TrackInfo) {
        self.inner.track_info_updated(info)
    }

    unsafe fn assume_standalone_in_process(&self) {
        // Safety: the caller keeps the rules of `Editor::assume_standalone_in_process`, which are
        // the same for the inner editor.
        unsafe { self.inner.assume_standalone_in_process() }
    }
}

/// The size of the window in native pixels, at the scale that baseview takes from `Xft.dpi`.
fn native_size(size: LogicalSize<f32>, dpi: u32) -> NativeSize<u32> {
    NativeSize::from_size(size.into(), dpi as f64 / 96.0)
}

/// The `Xft.dpi` of the X resources, read as baseview reads it. `None` when it is not set, when
/// there is no X server or on another system.
#[cfg(target_os = "linux")]
fn xft_dpi() -> Option<u32> {
    let (conn, _) = x11rb::connect(None).ok()?;
    let resources = x11rb::resource_manager::new_from_default(&conn).ok()?;
    resources.get_value::<u32>("Xft.dpi", "").ok().flatten()
}

#[cfg(not(target_os = "linux"))]
fn xft_dpi() -> Option<u32> {
    None
}

// macOS counts the size of a window in logical pixels, so the scale does not change it there.
#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;
    use crate::view::{HEIGHT, WIDTH};

    fn size(dpi: u32) -> (u32, u32) {
        let size = native_size(LogicalSize::new(WIDTH, HEIGHT), dpi);
        (size.width, size.height)
    }

    #[test]
    fn the_size_follows_the_scale_of_the_desktop() {
        assert_eq!(size(96), (1016, 585));
        assert_eq!(size(120), (1270, 731));
        assert_eq!(size(192), (2032, 1170));
    }
}
