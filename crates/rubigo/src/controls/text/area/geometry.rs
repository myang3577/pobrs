//! Row shaping, hit testing, selection quads, and IME geometry queries for [`super::TextArea`].

use std::ops::Range;

use gpui::{
    App, Bounds, Context, Font, Hsla, PaintQuad, Pixels, Point, ShapedLine, SharedString, Window,
    fill, point, px,
};

use super::TextArea;
use super::colors::{ColorSpan, runs_for_row};
use super::wrap::{CaretAffinity, DisplayLine, VisualRow, WrapLayout};
use crate::Theme;
use crate::controls::text::offsets::offset_to_utf16;

/// Extra highlight width drawn past the end of a selected line that includes a line break.
const NEWLINE_SELECTION_WIDTH: Pixels = px(6.);

enum HitPosition {
    Row(usize, Pixels),
    AfterEnd,
    None,
}

/// One shaped visible row cached from the most recent paint.
pub(super) struct ShapedRow {
    pub(super) row_ix: usize,
    pub(super) line: ShapedLine,
}

/// Geometry and visible shaped rows from the most recent paint, used for mouse and IME queries.
pub(super) struct PaintedArea {
    pub(super) viewport_bounds: Bounds<Pixels>,
    pub(super) pad_x: Pixels,
    pub(super) pad_y: Pixels,
    pub(super) line_height: Pixels,
    pub(super) font: Font,
    pub(super) font_size: Pixels,
    pub(super) wrap_width: Option<Pixels>,
    pub(super) rows: Vec<ShapedRow>,
}

impl TextArea {
    /// Horizontal offset of `offset` on visual row `row_ix`, relative to the text left edge.
    pub(super) fn x_for_offset(
        &self,
        row_ix: usize,
        offset: usize,
        window: &Window,
        cx: &App,
    ) -> Pixels {
        let Some((row, display, shaped)) = self.shaped_row_parts(row_ix, window, cx) else {
            return px(0.);
        };
        let local_raw = offset.saturating_sub(row.range.start).min(row.range.len());
        shaped.x_for_index(display.raw_to_disp(local_raw))
    }

    /// Byte offset and affinity closest to horizontal offset `target_x` on visual row `row_ix`.
    pub(super) fn offset_for_row_x(
        &self,
        row_ix: usize,
        target_x: Pixels,
        window: &Window,
        cx: &App,
    ) -> (usize, CaretAffinity) {
        let Some((row, display, shaped)) = self.shaped_row_parts(row_ix, window, cx) else {
            return (0, CaretAffinity::Downstream);
        };
        let disp_index = shaped.closest_index_for_x(target_x.max(px(0.)));
        let offset = row.range.start + display.disp_to_raw(disp_index, true);
        let affinity = if !row.is_line_end && offset == row.range.end && target_x >= shaped.width {
            CaretAffinity::Upstream
        } else {
            CaretAffinity::Downstream
        };
        (offset, affinity)
    }

    /// Caret offset and affinity closest to window-space `position`.
    pub(super) fn caret_for_position(
        &mut self,
        position: Point<Pixels>,
        window: &Window,
        cx: &App,
    ) -> (usize, CaretAffinity) {
        self.ensure_wrap_for_query(cx);
        match self.row_and_x_for_position(position) {
            HitPosition::Row(row_ix, rel_x) => self.offset_for_row_x(row_ix, rel_x, window, cx),
            HitPosition::AfterEnd => (self.core.buffer.text().len(), CaretAffinity::Downstream),
            HitPosition::None => (0, CaretAffinity::Downstream),
        }
    }

    /// Offset of the character under window-space `position` (for double/triple-click selection).
    pub(super) fn character_for_position(
        &mut self,
        position: Point<Pixels>,
        window: &Window,
        cx: &App,
    ) -> usize {
        self.ensure_wrap_for_query(cx);
        let HitPosition::Row(row_ix, rel_x) = self.row_and_x_for_position(position) else {
            return self.core.buffer.text().len();
        };
        let Some((row, display, shaped)) = self.shaped_row_parts(row_ix, window, cx) else {
            return 0;
        };
        let disp_index = shaped
            .index_for_x(rel_x.max(px(0.)))
            .unwrap_or(display.text().len());
        row.range.start + display.disp_to_raw(disp_index, false)
    }

    pub(super) fn ime_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        fallback_bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.core.buffer.range_from_utf16(&range_utf16);
        self.ensure_wrap_for_query(cx);
        let wrap = self.wrap.as_ref()?;
        let row_ix = wrap.row_for_offset(range.start, CaretAffinity::Downstream);
        let row = wrap.rows().get(row_ix)?;

        let theme = Theme::get(cx);
        let (viewport, pad_x, pad_y, line_height) = if let Some(painted) = &self.painted {
            (
                painted.viewport_bounds,
                painted.pad_x,
                painted.pad_y,
                painted.line_height,
            )
        } else {
            let (pad_x, pad_y) = self.padding(theme);
            (
                fallback_bounds,
                pad_x,
                pad_y,
                self.resolved_line_height(theme),
            )
        };
        let start_x = self.x_for_offset(row_ix, range.start, window, cx);
        let end_in_row = range.end.min(row.range.end);
        let end_x = self.x_for_offset(row_ix, end_in_row, window, cx);

        let left = viewport.left() + self.scroll_handle.offset().x + pad_x;
        #[expect(
            clippy::cast_precision_loss,
            reason = "Visual row index fits cleanly in f32 for pixel row coordinates."
        )]
        let top =
            viewport.top() + self.scroll_handle.offset().y + pad_y + line_height * row_ix as f32;
        Some(Bounds::from_corners(
            point(left + start_x, top),
            point(left + end_x, top + line_height),
        ))
    }

    pub(super) fn ime_character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let viewport = self.painted.as_ref()?.viewport_bounds;
        if !viewport.contains(&position) {
            return None;
        }
        let (offset, _) = self.caret_for_position(position, window, cx);
        Some(offset_to_utf16(self.core.buffer.text(), offset))
    }

    fn row_and_x_for_position(&self, position: Point<Pixels>) -> HitPosition {
        let (Some(painted), Some(wrap)) = (&self.painted, &self.wrap) else {
            return HitPosition::None;
        };
        if wrap.rows().is_empty() {
            return HitPosition::None;
        }
        let content_top = painted.viewport_bounds.top() + self.scroll_handle.offset().y;
        let rel_y = position.y - (content_top + painted.pad_y);
        let row_ix = if rel_y < px(0.) {
            0
        } else {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "rel_y is checked non-negative and line_height is positive."
            )]
            let index = (rel_y / painted.line_height).floor() as usize;
            if index >= wrap.rows().len() {
                return HitPosition::AfterEnd;
            }
            index
        };
        let content_left = painted.viewport_bounds.left() + self.scroll_handle.offset().x;
        let rel_x = position.x - (content_left + painted.pad_x);
        HitPosition::Row(row_ix, rel_x)
    }

    fn shaped_row_parts<'a>(
        &'a self,
        row_ix: usize,
        window: &Window,
        cx: &App,
    ) -> Option<(&'a VisualRow, DisplayLine<'a>, ShapedLine)> {
        let row = self.wrap.as_ref()?.rows().get(row_ix)?;
        let raw = &self.core.buffer.text()[row.range.clone()];
        let display = DisplayLine::from_raw(raw, row.start_col);
        let shaped = self.shaped_row(row_ix, row, &display, window, cx);
        Some((row, display, shaped))
    }

    fn shaped_row(
        &self,
        row_ix: usize,
        row: &VisualRow,
        display: &DisplayLine<'_>,
        window: &Window,
        cx: &App,
    ) -> ShapedLine {
        if let Some(painted) = &self.painted
            && let Some(cached) = painted.rows.iter().find(|entry| entry.row_ix == row_ix)
            && cached.line.text.as_ref() == display.text()
        {
            return cached.line.clone();
        }
        let theme = Theme::get(cx);
        let (font, font_size) = match &self.painted {
            Some(painted) => (painted.font.clone(), painted.font_size),
            None => (self.resolved_font(theme), self.resolved_text_size(theme)),
        };
        shape_visual_row(
            row,
            display,
            &self.color_spans,
            self.core.buffer.marked_range.as_ref(),
            theme.controls.text_area.text.normal,
            &font,
            font_size,
            theme.border.width,
            window,
        )
    }
}

/// Visible range of visual rows intersecting the scroll viewport.
pub(super) fn visible_row_range(
    scroll_y: Pixels,
    viewport_height: Pixels,
    pad_y: Pixels,
    line_height: Pixels,
    total_rows: usize,
) -> Range<usize> {
    if total_rows == 0 || line_height <= px(0.) {
        return 0..0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Visible row bounds are clamped non-negative before casting to usize."
    )]
    let first = ((scroll_y - pad_y).max(px(0.)) / line_height).floor() as usize;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Visible row bounds are clamped non-negative before casting to usize."
    )]
    let last = (((scroll_y + viewport_height - pad_y).max(px(0.)) / line_height).ceil() as usize)
        .min(total_rows);
    first.min(total_rows)..last.max(first.min(total_rows))
}

/// Shape one visual row using its display text, colour spans, and optional IME mark.
#[expect(
    clippy::too_many_arguments,
    reason = "Shaping one visual row needs row bounds, display mapping, colour spans, IME mark, and font style."
)]
pub(super) fn shape_visual_row(
    row: &VisualRow,
    display: &DisplayLine<'_>,
    spans: &[ColorSpan],
    marked_range: Option<&Range<usize>>,
    default_color: Hsla,
    font: &Font,
    font_size: Pixels,
    underline_thickness: Pixels,
    window: &Window,
) -> ShapedLine {
    let runs = runs_for_row(
        &row.range,
        display,
        spans,
        marked_range,
        default_color,
        font,
        underline_thickness,
    );
    window
        .text_system()
        .shape_line(SharedString::new(display.text()), font_size, &runs, None)
}

/// Shape wrapped placeholder rows when the buffer is empty.
pub(super) fn shape_placeholder(
    placeholder: &SharedString,
    wrap_width: Option<Pixels>,
    font: &Font,
    font_size: Pixels,
    color: Hsla,
    window: &Window,
    cx: &App,
) -> Vec<ShapedLine> {
    let text_system = cx.text_system();
    let wrap = WrapLayout::build(
        placeholder,
        0,
        font.clone(),
        font_size,
        wrap_width,
        text_system,
    );
    wrap.rows()
        .iter()
        .map(|row| {
            let slice = &placeholder[row.range.clone()];
            let run = gpui::TextRun {
                len: slice.len(),
                font: font.clone(),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(SharedString::new(slice), font_size, &[run], None)
        })
        .collect()
}

/// Compute the selection highlight quad covering `selected` on one visual row, if any.
#[expect(
    clippy::too_many_arguments,
    reason = "Selection quad calculation needs row bounds, display mapping, shaped metrics, selection range, and paint geometry."
)]
pub(super) fn selection_quad_for_row(
    row: &VisualRow,
    display: &DisplayLine<'_>,
    shaped: &ShapedLine,
    selected: &Range<usize>,
    text_left: Pixels,
    row_y: Pixels,
    line_height: Pixels,
    color: Hsla,
) -> Option<PaintQuad> {
    let starts_in_or_before = selected.start < row.range.end
        || (row.is_line_end && selected.start == row.range.end && selected.end > row.range.end);
    if !starts_in_or_before || selected.end <= row.range.start {
        return None;
    }

    let start_x = if selected.start <= row.range.start {
        px(0.)
    } else {
        let local = (selected.start - row.range.start).min(row.range.len());
        shaped.x_for_index(display.raw_to_disp(local))
    };

    let end_x = if selected.end > row.range.end {
        if row.is_line_end {
            shaped.width + NEWLINE_SELECTION_WIDTH
        } else {
            shaped.width
        }
    } else {
        let local = (selected.end - row.range.start).min(row.range.len());
        shaped.x_for_index(display.raw_to_disp(local))
    };

    (end_x > start_x).then(|| {
        fill(
            Bounds::from_corners(
                point(text_left + start_x, row_y),
                point(text_left + end_x, row_y + line_height),
            ),
            color,
        )
    })
}
