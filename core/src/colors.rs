//! Pad colours. Port of `src/colors.lua`.
//!
//! The UI hands in a base button colour and gets back the palette for the circle levels (see
//! [`crate::circle::Level`]): green for home, blue for next door, the base colour for far.

/// A colour, `[r, g, b]` with 0 to 255 components.
pub type Rgb = [u8; 3];

pub const GREEN: Rgb = [60, 170, 90];
pub const BLUE: Rgb = [70, 135, 215];
pub const AMBER: Rgb = [220, 150, 40];
pub const DEFAULT_BUTTON: Rgb = [70, 70, 70];
pub const MIX: f32 = 0.55;

/// Mix two colours: `t = 0` gives `a`, `t = 1` gives `b`.
pub fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| {
        let v = a[i] as f32 + (b[i] as f32 - a[i] as f32) * t;
        (v + 0.5).floor().clamp(0.0, 255.0) as u8
    })
}

/// The pad palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// The chords of the key.
    pub home: Rgb,
    /// Next door: the chords of the closely related keys.
    pub near: Rgb,
    /// Accent for armed states such as MIDI learn.
    pub learn: Rgb,
    /// `[0, 0, 0]` means "the default button colour".
    pub out: Rgb,
    /// The button colour the palette is built around.
    pub base: Rgb,
}

impl Palette {
    /// Build the palette around a button colour, or [`DEFAULT_BUTTON`].
    pub fn new(button_back: Option<Rgb>) -> Self {
        let base = button_back.unwrap_or(DEFAULT_BUTTON);
        Palette {
            home: blend(base, GREEN, MIX),
            near: blend(base, BLUE, MIX),
            learn: blend(base, AMBER, MIX),
            out: [0, 0, 0],
            base,
        }
    }

    /// A brighter colour for the selected pad.
    pub fn highlight(&self, color: Rgb) -> Rgb {
        let from = if color == [0, 0, 0] { self.base } else { color };
        blend(from, [255, 255, 255], 0.3)
    }

    /// The colour for a circle level. The circle and the pads both use it, so a pad always has
    /// the colour of the circle chord it lights. `None` is an empty pad.
    pub fn for_level(&self, level: Option<crate::circle::Level>) -> Rgb {
        use crate::circle::Level;
        match level {
            Some(Level::Home) => self.home,
            Some(Level::Near) => self.near,
            _ => self.out,
        }
    }
}

#[cfg(test)]
mod tests {
    //! Translated from `tests/colors_test.lua`.
    use super::*;
    use crate::circle::Level;

    #[test]
    fn blends() {
        assert_eq!(blend([0, 0, 0], [255, 255, 255], 0.0), [0, 0, 0]);
        assert_eq!(blend([0, 0, 0], [255, 255, 255], 1.0), [255, 255, 255]);
        assert_eq!(blend([0, 100, 200], [100, 100, 100], 0.5), [50, 100, 150]);
    }

    #[test]
    fn palette() {
        let pal = Palette::new(None);
        assert_eq!(pal.out, [0, 0, 0]);
        assert!(pal.home[1] > pal.home[0] && pal.home[1] > pal.home[2], "home is green");
        assert!(pal.near[2] > pal.near[0] && pal.near[2] > pal.near[1], "near is blue");
        assert!(pal.learn[0] > pal.learn[2], "learn is warm");
        assert_eq!(pal.for_level(Some(Level::Home)), pal.home);
        assert_eq!(pal.for_level(Some(Level::Near)), pal.near);
        assert_eq!(pal.for_level(Some(Level::Far)), [0, 0, 0]);
        assert_eq!(pal.for_level(None), [0, 0, 0]);
        let hl = pal.highlight(pal.home);
        assert!(hl[0] > pal.home[0] && hl[2] > pal.home[2], "highlight brightens");
        assert!(pal.highlight([0, 0, 0])[0] > 0, "highlight of the default uses base");
        assert!(Palette::new(Some([200, 200, 200])).home[0] > pal.home[0]);
    }
}
