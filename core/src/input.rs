//! Controller notes to pads. Port of the MIDI part of `src/input.lua`.
//!
//! The Renoise-only parts are left out: raw MIDI decoding (the plugin framework decodes MIDI),
//! QWERTY pads and the step-editing keys.

pub const PAD_COUNT: usize = 16;
const ROW: i32 = 4;

/// How the 16 chromatic controller notes land on the 4x4 grid. Pads are numbered in reading
/// order, top-left first. Stored as 1 to 3, like the Lua layout index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Layout {
    /// The lowest note is the top-left pad.
    Rows = 1,
    /// The lowest notes are the bottom row, as on a drum machine.
    Bottom = 2,
    /// Two rows per bank, as on an MPK mini: the lower four notes of a bank are its bottom row.
    #[default]
    Banks = 3,
}

impl Layout {
    pub const ALL: [Layout; 3] = [Layout::Rows, Layout::Bottom, Layout::Banks];

    pub fn name(self) -> &'static str {
        match self {
            Layout::Rows => "Rows top to bottom",
            Layout::Bottom => "Rows bottom to top",
            Layout::Banks => "MPK mini banks",
        }
    }

    /// The layout with a Lua index (1 to 3). Anything else gives `Rows`, as in Lua.
    pub fn from_index(index: i32) -> Self {
        match index {
            2 => Layout::Bottom,
            3 => Layout::Banks,
            _ => Layout::Rows,
        }
    }
}

/// Grid pad (1 to 16) for a controller note offset (0 is the base note, up to 15).
pub fn layout_pad(offset: i32, layout: Layout) -> usize {
    let pad = match layout {
        Layout::Bottom => {
            let (row, col) = (offset.div_euclid(ROW), offset.rem_euclid(ROW));
            (3 - row) * ROW + col + 1
        }
        Layout::Banks => {
            let (bank, within) = (offset.div_euclid(2 * ROW), offset.rem_euclid(2 * ROW));
            let flipped = if within < ROW { within + ROW } else { within - ROW };
            bank * 2 * ROW + flipped + 1
        }
        Layout::Rows => offset + 1,
    };
    pad as usize
}

/// The controller note offset that plays a grid pad: the inverse of [`layout_pad`].
pub fn layout_offset(pad: usize, layout: Layout) -> i32 {
    (0..PAD_COUNT as i32).find(|&o| layout_pad(o, layout) == pad).unwrap_or(pad as i32 - 1)
}

/// The pad (1 to 16) for a MIDI note, given the note of pad 1 and the layout.
pub fn midi_pad(note: i32, base: i32, layout: Layout) -> Option<usize> {
    let offset = note - base;
    (0..PAD_COUNT as i32).contains(&offset).then(|| layout_pad(offset, layout))
}

/// The MIDI note that plays a pad, given the base note and the layout.
pub fn pad_note(pad: usize, base: i32, layout: Layout) -> i32 {
    base + layout_offset(pad, layout)
}

#[cfg(test)]
mod tests {
    //! Translated from the MIDI part of `tests/input_test.lua`.
    use super::*;

    #[test]
    fn midi_pad_range() {
        assert_eq!(midi_pad(36, 36, Layout::Rows), Some(1));
        assert_eq!(midi_pad(51, 36, Layout::Rows), Some(16));
        assert_eq!(midi_pad(52, 36, Layout::Rows), None);
        assert_eq!(midi_pad(35, 36, Layout::Rows), None);
    }

    #[test]
    fn layouts_are_one_to_one() {
        for layout in Layout::ALL {
            let mut seen = [false; 17];
            for offset in 0..16 {
                let pad = layout_pad(offset, layout);
                assert!((1..=16).contains(&pad) && !seen[pad], "{layout:?} {offset}");
                seen[pad] = true;
                assert_eq!(layout_offset(pad, layout), offset);
            }
        }
    }

    #[test]
    fn layout_cases() {
        assert_eq!(layout_pad(0, Layout::Rows), 1);
        assert_eq!(layout_pad(0, Layout::Bottom), 13);
        assert_eq!(layout_pad(15, Layout::Bottom), 4);
        assert_eq!(layout_pad(0, Layout::Banks), 5);
        assert_eq!(layout_pad(4, Layout::Banks), 1);
        assert_eq!(layout_pad(8, Layout::Banks), 13);
        assert_eq!(layout_pad(12, Layout::Banks), 9);
        assert_eq!(midi_pad(36, 36, Layout::Banks), Some(5));
        assert_eq!(pad_note(1, 36, Layout::Banks), 40);
        assert_eq!(pad_note(1, 36, Layout::Rows), 36);
        assert_eq!(Layout::from_index(9), Layout::Rows);
    }
}
