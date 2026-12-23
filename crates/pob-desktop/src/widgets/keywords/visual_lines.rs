//! The lines of a laid-out text where GPUI draws them. GPUI moves each wrapped line of a centered
//! or right-aligned text by its own offset, but the hit test and the positions of `TextLayout`
//! take every line as left-aligned.

use std::iter;
use std::ops::Range;
use std::sync::Arc;

use gpui::{
    Bounds, LineLayout, Pixels, Point, TextAlign, TextLayout, point, px, underline_y_offset,
};

/// One drawn line of a text: a whole line, or a part of a wrapped line.
struct VisualLine {
    /// The bytes of the text on the line.
    range: Range<usize>,
    /// The byte of the text where the unwrapped line of `layout` starts.
    layout_start: usize,
    /// The unwrapped line that holds the line.
    layout: Arc<LineLayout>,
    /// The x in `layout` where the line starts.
    start_x: Pixels,
    /// The width of the line, as GPUI aligns it.
    width: Pixels,
    /// The top left of the line in the window.
    origin: Point<Pixels>,
}

impl VisualLine {
    /// The x in the window of the byte `index` of the text, which must be on the line.
    fn x(&self, index: usize) -> Pixels {
        self.origin.x + self.layout.x_for_index(index - self.layout_start) - self.start_x
    }
}

/// The drawn lines of a text that GPUI laid out and drew with `align`.
pub(super) struct VisualLines {
    lines: Vec<VisualLine>,
    line_height: Pixels,
}

impl VisualLines {
    /// The lines of `layout`, which must be prepainted.
    pub(super) fn new(layout: &TextLayout, align: TextAlign) -> Self {
        let bounds = layout.bounds();
        let line_height = layout.line_height();
        let mut lines = Vec::new();
        let mut top = bounds.top();
        let mut layout_start = 0;
        for wrapped in layout.line_layouts() {
            let unwrapped = &wrapped.unwrapped_layout;
            let wraps = wrapped.wrap_boundaries.iter().map(|boundary| {
                let glyph = &unwrapped.runs[boundary.run_ix].glyphs[boundary.glyph_ix];
                (glyph.index, glyph.position.x)
            });
            let starts = iter::once((0, px(0.))).chain(wraps.clone());
            let ends = wraps.chain(iter::once((unwrapped.len, unwrapped.width)));
            for ((start, start_x), (end, end_x)) in starts.zip(ends) {
                let width = end_x - start_x;
                // As `aligned_origin_x` in GPUI's line painting.
                let left = match align {
                    TextAlign::Left => bounds.left(),
                    TextAlign::Center => bounds.left() + (bounds.size.width - width) / 2.,
                    TextAlign::Right => bounds.right() - width,
                };
                lines.push(VisualLine {
                    range: layout_start + start..layout_start + end,
                    layout_start,
                    layout: Arc::clone(unwrapped),
                    start_x,
                    width,
                    origin: point(left, top),
                });
                top += line_height;
            }
            layout_start += unwrapped.len + 1;
        }
        Self { lines, line_height }
    }

    /// The byte of the character at `position`, if any.
    pub(super) fn index_for_position(&self, position: Point<Pixels>) -> Option<usize> {
        let line = self.lines.iter().find(|line| {
            position.y >= line.origin.y && position.y < line.origin.y + self.line_height
        })?;
        let x = position.x - line.origin.x;
        if x < px(0.) || x >= line.width {
            return None;
        }
        let index = line.layout.index_for_x(line.start_x + x)? + line.layout_start;
        line.range.contains(&index).then_some(index)
    }

    /// The underline of the bytes `range` on each line that holds a part of it: its left end and
    /// its width, at the height where GPUI draws an underline.
    pub(super) fn underlines(
        &self,
        range: &Range<usize>,
    ) -> impl Iterator<Item = (Point<Pixels>, Pixels)> {
        self.lines.iter().filter_map(move |line| {
            let start = range.start.max(line.range.start);
            let end = range.end.min(line.range.end);
            if start >= end {
                return None;
            }
            let left = line.x(start);
            let offset =
                underline_y_offset(self.line_height, line.layout.ascent, line.layout.descent);
            Some((point(left, line.origin.y + offset), line.x(end) - left))
        })
    }

    /// The bounds of the bytes `range` on the line where the range starts.
    pub(super) fn range_bounds(&self, range: &Range<usize>) -> Option<Bounds<Pixels>> {
        let line = self
            .lines
            .iter()
            .find(|line| line.range.contains(&range.start))?;
        let left = line.x(range.start);
        let right = line.x(range.end.min(line.range.end));
        Some(Bounds::from_corners(
            point(left, line.origin.y),
            point(right, line.origin.y + self.line_height),
        ))
    }
}
