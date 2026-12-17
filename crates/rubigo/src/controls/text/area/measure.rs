//! Cheap line width measurement for a [`super::TextArea`] that does not wrap.
//!
//! Widths are the sum of cached per-character widths, so a 50k-character document gets its
//! horizontal scroll range without shaping off-screen lines.

use std::collections::HashMap;

use gpui::{Font, FontId, Pixels, TextSystem, px};

use super::wrap::DisplayLine;

/// Per-character width cache for one font and size.
pub(super) struct LineMeasure {
    font_id: FontId,
    font_size: Pixels,
    ascii: [Option<Pixels>; 128],
    other: HashMap<char, Pixels>,
}

impl LineMeasure {
    pub(super) fn new(font: &Font, font_size: Pixels, text_system: &TextSystem) -> Self {
        Self {
            font_id: text_system.resolve_font(font),
            font_size,
            ascii: [None; 128],
            other: HashMap::new(),
        }
    }

    /// Display width of one logical line, with tabs expanded to their tab stops.
    pub(super) fn line_width(&mut self, line: &str, text_system: &TextSystem) -> Pixels {
        let display = DisplayLine::from_raw(line, 0);
        display
            .text()
            .chars()
            .fold(px(0.), |width, ch| width + self.char_width(ch, text_system))
    }

    fn char_width(&mut self, ch: char, text_system: &TextSystem) -> Pixels {
        let (font_id, font_size) = (self.font_id, self.font_size);
        let measure = || text_system.layout_width(font_id, font_size, ch);
        match usize::try_from(u32::from(ch)) {
            Ok(code) if code < self.ascii.len() => *self.ascii[code].get_or_insert_with(measure),
            _ => *self.other.entry(ch).or_insert_with(measure),
        }
    }
}
