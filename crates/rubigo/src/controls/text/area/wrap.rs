//! Soft-wrap layout, visual row indexing, and tab expansion for [`super::TextArea`].
//!
//! Wrapping uses GPUI's character-width [`gpui::LineWrapper`] so even 50k-character buffers wrap
//! without shaping off-screen lines. Single-line edits splice only the touched logical line(s).
//! Without a wrap width, each logical line is one row and the layout keeps the row widths.

use std::{borrow::Cow, ops::Range, sync::Arc};

use gpui::{Font, IndentAdjustment, LineFragment, LineWrapper, Pixels, TextSystem, px};

use super::measure::LineMeasure;

/// Tab stop interval in space columns.
const TAB_WIDTH: usize = 4;

/// Which side of a soft-wrap boundary the caret visually sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum CaretAffinity {
    /// Sit at the start of the wrapped continuation row (the default).
    #[default]
    Downstream,
    /// Sit at the end of the preceding wrapped row (for `End` or clicks past a wrapped row).
    Upstream,
}

/// One visual row produced by soft-wrapping a logical line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct VisualRow {
    /// Zero-based logical line index.
    pub(super) line: usize,
    /// UTF-8 byte range in the full text buffer (excluding `\n`).
    pub(super) range: Range<usize>,
    /// Visual column offset at the start of this row (for consistent tab stops after wrapping).
    pub(super) start_col: usize,
    /// True if this is the last visual row of its logical line.
    pub(super) is_line_end: bool,
}

#[derive(Clone, Copy, Debug)]
struct TabSpan {
    raw_offset: usize,
    disp_start: usize,
    spaces: usize,
}

/// A row's text with `\t` expanded to spaces, plus exact raw <-> display byte mappings.
pub(super) struct DisplayLine<'a> {
    text: Cow<'a, str>,
    tabs: Vec<TabSpan>,
}

impl<'a> DisplayLine<'a> {
    /// Build a display string for `raw` starting at visual column `start_col`.
    pub(super) fn from_raw(raw: &'a str, start_col: usize) -> Self {
        if !raw.contains('\t') {
            return Self {
                text: Cow::Borrowed(raw),
                tabs: Vec::new(),
            };
        }
        let mut expanded = String::with_capacity(raw.len() + 8);
        let mut tabs = Vec::new();
        let mut col = start_col;
        for (raw_offset, ch) in raw.char_indices() {
            if ch == '\t' {
                let spaces = TAB_WIDTH - (col % TAB_WIDTH);
                let disp_start = expanded.len();
                for _ in 0..spaces {
                    expanded.push(' ');
                }
                tabs.push(TabSpan {
                    raw_offset,
                    disp_start,
                    spaces,
                });
                col += spaces;
            } else {
                expanded.push(ch);
                col += 1;
            }
        }
        Self {
            text: Cow::Owned(expanded),
            tabs,
        }
    }

    pub(super) fn text(&self) -> &str {
        &self.text
    }

    pub(super) fn raw_to_disp(&self, raw_offset: usize) -> usize {
        if self.tabs.is_empty() {
            return raw_offset;
        }
        let mut extra = 0;
        for tab in &self.tabs {
            if tab.raw_offset < raw_offset {
                extra += tab.spaces - 1;
            } else {
                break;
            }
        }
        raw_offset + extra
    }

    pub(super) fn disp_to_raw(&self, disp_offset: usize, closest: bool) -> usize {
        if self.tabs.is_empty() {
            return disp_offset;
        }
        let mut extra = 0;
        for tab in &self.tabs {
            let tab_end = tab.disp_start + tab.spaces;
            if disp_offset < tab.disp_start {
                break;
            }
            if disp_offset < tab_end {
                if closest && (disp_offset - tab.disp_start) * 2 >= tab.spaces {
                    return tab.raw_offset + 1;
                }
                return tab.raw_offset;
            }
            extra += tab.spaces - 1;
        }
        disp_offset.saturating_sub(extra)
    }

    fn col_at_disp(&self, start_col: usize, disp_offset: usize) -> usize {
        start_col
            + self.text[..disp_offset.min(self.text.len())]
                .chars()
                .count()
    }
}

#[derive(Clone, Debug, PartialEq)]
struct WrapKey {
    revision: u64,
    font: Font,
    font_size: Pixels,
    wrap_width_bits: Option<u32>,
}

impl WrapKey {
    fn new(revision: u64, font: Font, font_size: Pixels, wrap_width: Option<Pixels>) -> Self {
        Self {
            revision,
            font,
            font_size,
            wrap_width_bits: wrap_width_bits(wrap_width),
        }
    }
}

fn wrap_width_bits(wrap_width: Option<Pixels>) -> Option<u32> {
    wrap_width.map(|width| f32::from(width).to_bits())
}

/// Row widths of a layout that does not wrap.
struct RowWidths {
    measure: LineMeasure,
    widths: Vec<Pixels>,
    max: Pixels,
}

impl RowWidths {
    fn measure_rows(&mut self, text: &str, rows: &[VisualRow], ts: &TextSystem) -> Vec<Pixels> {
        rows.iter()
            .map(|row| self.measure.line_width(&text[row.range.clone()], ts))
            .collect()
    }

    fn update_max(&mut self) {
        self.max = self.widths.iter().copied().fold(px(0.), Pixels::max);
    }
}

/// Cached visual rows for a text buffer at one font, size, and wrap width. A layout without a
/// wrap width has one row per logical line.
pub(super) struct WrapLayout {
    key: WrapKey,
    rows: Vec<VisualRow>,
    row_widths: Option<RowWidths>,
}

impl WrapLayout {
    /// Build a complete layout for `text`. `None` for `wrap_width` turns wrapping off.
    pub(super) fn build(
        text: &str,
        revision: u64,
        font: Font,
        font_size: Pixels,
        wrap_width: Option<Pixels>,
        text_system: &Arc<TextSystem>,
    ) -> Self {
        let mut wrapper = text_system.line_wrapper(font.clone(), font_size);
        let mut rows = Vec::with_capacity(text.len() / 64 + 1);
        wrap_region(text, 0, 0, wrap_width, &mut wrapper, &mut rows);
        let row_widths = wrap_width.is_none().then(|| {
            let mut row_widths = RowWidths {
                measure: LineMeasure::new(&font, font_size, text_system),
                widths: Vec::new(),
                max: px(0.),
            };
            row_widths.widths = row_widths.measure_rows(text, &rows, text_system);
            row_widths.update_max();
            row_widths
        });
        Self {
            key: WrapKey::new(revision, font, font_size, wrap_width),
            rows,
            row_widths,
        }
    }

    pub(super) fn matches(
        &self,
        revision: u64,
        font: &Font,
        font_size: Pixels,
        wrap_width: Option<Pixels>,
    ) -> bool {
        self.key.revision == revision
            && self.key.font == *font
            && self.key.font_size == font_size
            && self.key.wrap_width_bits == wrap_width_bits(wrap_width)
    }

    pub(super) fn rows(&self) -> &[VisualRow] {
        &self.rows
    }

    pub(super) fn wrap_width(&self) -> Option<Pixels> {
        self.key
            .wrap_width_bits
            .map(|bits| px(f32::from_bits(bits)))
    }

    /// Width of the widest row of a layout that does not wrap. `None` when the layout wraps.
    pub(super) fn content_width(&self) -> Option<Pixels> {
        self.row_widths.as_ref().map(|row_widths| row_widths.max)
    }

    /// Incrementally re-wrap only the logical line(s) affected by replacing `old_range` with
    /// `inserted_len` bytes, shifting all subsequent rows in O(rows).
    pub(super) fn apply_edit(
        &mut self,
        new_text: &str,
        new_revision: u64,
        old_range: Range<usize>,
        inserted_len: usize,
        text_system: &Arc<TextSystem>,
    ) {
        if self.rows.is_empty() {
            *self = Self::build(
                new_text,
                new_revision,
                self.key.font.clone(),
                self.key.font_size,
                self.wrap_width(),
                text_system,
            );
            return;
        }

        let start_row = self.row_for_offset(old_range.start, CaretAffinity::Downstream);
        let end_row = self.row_for_offset(old_range.end, CaretAffinity::Downstream);
        let start_line = self.rows[start_row].line;
        let end_line = self.rows[end_row].line;

        let mut first_row_ix = start_row;
        while first_row_ix > 0 && self.rows[first_row_ix - 1].line == start_line {
            first_row_ix -= 1;
        }
        let mut last_row_ix = end_row;
        while last_row_ix + 1 < self.rows.len() && self.rows[last_row_ix + 1].line == end_line {
            last_row_ix += 1;
        }

        let region_start = self.rows[first_row_ix].range.start;
        let old_region_end = self.rows[last_row_ix].range.end;
        let byte_delta = inserted_len.cast_signed() - old_range.len().cast_signed();
        let new_region_end = old_region_end
            .saturating_add_signed(byte_delta)
            .min(new_text.len());

        let mut replacement = Vec::new();
        {
            let mut wrapper = text_system.line_wrapper(self.key.font.clone(), self.key.font_size);
            wrap_region(
                &new_text[region_start..new_region_end],
                region_start,
                start_line,
                self.wrap_width(),
                &mut wrapper,
                &mut replacement,
            );
        }

        if let Some(row_widths) = &mut self.row_widths {
            let widths = row_widths.measure_rows(new_text, &replacement, text_system);
            row_widths.widths.splice(first_row_ix..=last_row_ix, widths);
            row_widths.update_max();
        }

        let new_last_line = replacement.last().map_or(start_line, |row| row.line);
        let old_lines = end_line - start_line + 1;
        let new_lines = new_last_line - start_line + 1;
        let line_delta = new_lines.cast_signed() - old_lines.cast_signed();

        for row in &mut self.rows[last_row_ix + 1..] {
            row.line = row.line.saturating_add_signed(line_delta);
            row.range.start = row.range.start.saturating_add_signed(byte_delta);
            row.range.end = row.range.end.saturating_add_signed(byte_delta);
        }
        self.rows.splice(first_row_ix..=last_row_ix, replacement);
        self.key.revision = new_revision;
    }

    /// Find the visual row index containing byte `offset`, respecting soft-wrap `affinity`.
    pub(super) fn row_for_offset(&self, offset: usize, affinity: CaretAffinity) -> usize {
        if self.rows.is_empty() {
            return 0;
        }
        let next = self.rows.partition_point(|row| row.range.start <= offset);
        let row_ix = next.saturating_sub(1);
        if affinity == CaretAffinity::Upstream
            && row_ix > 0
            && self.rows[row_ix].range.start == offset
            && !self.rows[row_ix - 1].is_line_end
        {
            return row_ix - 1;
        }
        row_ix
    }
}

fn wrap_region(
    region: &str,
    byte_base: usize,
    first_line: usize,
    wrap_width: Option<Pixels>,
    wrapper: &mut LineWrapper,
    out: &mut Vec<VisualRow>,
) {
    let mut byte_start = byte_base;
    for (offset_line, line_text) in region.split('\n').enumerate() {
        let line_ix = first_line + offset_line;
        wrap_logical_line(line_text, byte_start, line_ix, wrap_width, wrapper, out);
        byte_start += line_text.len() + 1;
    }
}

fn wrap_logical_line(
    line_text: &str,
    byte_start: usize,
    line_ix: usize,
    wrap_width: Option<Pixels>,
    wrapper: &mut LineWrapper,
    out: &mut Vec<VisualRow>,
) {
    let wrap_width = wrap_width.unwrap_or_default();
    if line_text.is_empty() || wrap_width <= px(0.) {
        out.push(VisualRow {
            line: line_ix,
            range: byte_start..byte_start + line_text.len(),
            start_col: 0,
            is_line_end: true,
        });
        return;
    }

    let display = DisplayLine::from_raw(line_text, 0);
    let fragments = [LineFragment::text(display.text())];
    let mut row_raw_start = 0;
    let mut row_start_col = 0;

    for boundary in wrapper.wrap_line(&fragments, wrap_width, IndentAdjustment::NoIndent) {
        let raw_end = display.disp_to_raw(boundary.ix, false);
        if raw_end <= row_raw_start || raw_end >= line_text.len() {
            continue;
        }
        out.push(VisualRow {
            line: line_ix,
            range: byte_start + row_raw_start..byte_start + raw_end,
            start_col: row_start_col,
            is_line_end: false,
        });
        row_raw_start = raw_end;
        row_start_col = display.col_at_disp(0, display.raw_to_disp(raw_end));
    }

    out.push(VisualRow {
        line: line_ix,
        range: byte_start + row_raw_start..byte_start + line_text.len(),
        start_col: row_start_col,
        is_line_end: true,
    });
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, font, px};

    use super::*;

    fn barlow_14(cx: &mut TestAppContext) -> (Arc<TextSystem>, Font, Pixels) {
        assert!(cx.update(crate::init).is_ok());
        let text_system = cx.update(|cx| cx.text_system().clone());
        (text_system, font("Barlow"), px(14.))
    }

    #[test]
    fn display_line_expands_tabs_and_round_trips_offsets() {
        let line = DisplayLine::from_raw("a\tb\tc", 0);
        assert_eq!(line.text(), "a   b   c");
        assert_eq!(line.raw_to_disp(0), 0);
        assert_eq!(line.raw_to_disp(1), 1);
        assert_eq!(line.raw_to_disp(2), 4);
        assert_eq!(line.raw_to_disp(3), 5);
        assert_eq!(line.raw_to_disp(4), 8);
        assert_eq!(line.disp_to_raw(0, true), 0);
        assert_eq!(line.disp_to_raw(1, true), 1);
        assert_eq!(line.disp_to_raw(3, true), 2);
        assert_eq!(line.disp_to_raw(3, false), 1);
        assert_eq!(line.disp_to_raw(4, true), 2);
    }

    #[gpui::test]
    fn wrap_layout_soft_wraps_and_respects_affinity(cx: &mut TestAppContext) {
        assert!(cx.update(crate::init).is_ok());
        let text_system = cx.update(|cx| cx.text_system().clone());
        let text = "alpha bravo charlie delta echo foxtrot";
        let layout = WrapLayout::build(
            text,
            1,
            font("Barlow"),
            px(14.),
            Some(px(90.)),
            &text_system,
        );

        assert!(layout.rows().len() >= 3);
        let boundary = layout.rows()[0].range.end;
        assert_eq!(layout.rows()[1].range.start, boundary);
        assert_eq!(
            layout.row_for_offset(boundary, CaretAffinity::Downstream),
            1
        );
        assert_eq!(layout.row_for_offset(boundary, CaretAffinity::Upstream), 0);
    }

    #[gpui::test]
    fn incremental_edit_matches_full_rebuild_across_edits(cx: &mut TestAppContext) {
        let (text_system, f, size) = barlow_14(cx);
        let width = Some(px(100.));

        let mut text = "first line wraps across width\nsecond\n\nfourth line here".to_owned();
        let mut rev = 1;
        let mut inc = WrapLayout::build(&text, rev, f.clone(), size, width, &text_system);

        let edits: Vec<(Range<usize>, &str)> = vec![
            (5..5, " inserted words"),
            (0..0, "\n"),
            (10..15, "\nnew\nlines\n"),
            (12..25, ""),
            (text.len()..text.len(), "\ntrailing"),
        ];

        for (raw_range, inserted) in edits {
            let start = raw_range.start.min(text.len());
            let end = raw_range.end.min(text.len());
            let range = start..end;
            text.replace_range(range.clone(), inserted);
            rev += 1;
            inc.apply_edit(&text, rev, range, inserted.len(), &text_system);
            let full = WrapLayout::build(&text, rev, f.clone(), size, width, &text_system);
            assert_eq!(inc.rows(), full.rows());
        }
    }

    #[gpui::test]
    fn unwrapped_layout_keeps_one_row_per_line_and_tracks_widest_line(cx: &mut TestAppContext) {
        let (text_system, f, size) = barlow_14(cx);

        let mut text = "short\n".to_owned() + &"long words ".repeat(40);
        let mut layout = WrapLayout::build(&text, 1, f.clone(), size, None, &text_system);
        assert_eq!(layout.rows().len(), 2);
        let long_width = layout.content_width().unwrap_or_default();
        assert!(long_width > px(1000.));

        // Removing the long line shrinks the content width to the short line.
        let range = 6..text.len();
        text.replace_range(range.clone(), "");
        layout.apply_edit(&text, 2, range, 0, &text_system);
        let full = WrapLayout::build(&text, 2, f, size, None, &text_system);
        assert_eq!(layout.rows(), full.rows());
        assert_eq!(layout.content_width(), full.content_width());
        assert!(layout.content_width().unwrap_or_default() < px(100.));
    }
}
