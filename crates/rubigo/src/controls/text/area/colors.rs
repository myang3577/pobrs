//! Per-run foreground colour spans and `TextRun` assembly for visible rows of a text area.

use std::ops::Range;

use gpui::{Font, Hsla, Pixels, TextRun, UnderlineStyle};

use super::wrap::DisplayLine;
use crate::controls::text::offsets::clamp_char_boundary;

/// A coloured byte range in a [`super::TextArea`].
#[derive(Clone, Debug, PartialEq)]
pub struct ColorSpan {
    /// UTF-8 byte range in the text.
    pub range: Range<usize>,
    /// Foreground colour applied to this range.
    pub color: Hsla,
}

impl ColorSpan {
    /// Create a colour span covering `range`.
    #[must_use]
    pub const fn new(range: Range<usize>, color: Hsla) -> Self {
        Self { range, color }
    }
}

/// Sort, clamp to valid UTF-8 boundaries, and remove empty or overlapping spans.
pub(super) fn normalize_spans(text: &str, mut spans: Vec<ColorSpan>) -> Vec<ColorSpan> {
    spans.sort_by_key(|span| (span.range.start, span.range.end));
    let mut normalized: Vec<ColorSpan> = Vec::with_capacity(spans.len());
    let mut cursor = 0;
    for span in spans {
        let start = clamp_char_boundary(text, span.range.start).max(cursor);
        let end = clamp_char_boundary(text, span.range.end);
        if start < end {
            if let Some(last) = normalized.last_mut()
                && last.range.end == start
                && last.color == span.color
            {
                last.range.end = end;
            } else {
                normalized.push(ColorSpan {
                    range: start..end,
                    color: span.color,
                });
            }
            cursor = end;
        }
    }
    normalized
}

/// Shift existing colour spans after an edit replaces `removed` with `inserted_len` bytes,
/// keeping them valid until the caller replaces them.
pub(super) fn adjust_spans_for_edit(
    spans: &mut Vec<ColorSpan>,
    removed: Range<usize>,
    inserted_len: usize,
) {
    if spans.is_empty() {
        return;
    }
    let delta = inserted_len.cast_signed() - removed.len().cast_signed();
    let adjusted = spans
        .drain(..)
        .filter_map(|span| adjust_one_span(span, &removed, inserted_len, delta))
        .collect();
    *spans = adjusted;
}

fn adjust_one_span(
    span: ColorSpan,
    removed: &Range<usize>,
    inserted_len: usize,
    delta: isize,
) -> Option<ColorSpan> {
    let shift = |pos: usize| pos.saturating_add_signed(delta);
    let next = if span.range.end <= removed.start {
        span.range
    } else if span.range.start >= removed.end {
        shift(span.range.start)..shift(span.range.end)
    } else if span.range.start < removed.start && span.range.end > removed.end {
        span.range.start..shift(span.range.end)
    } else if span.range.start < removed.start {
        span.range.start..removed.start
    } else if span.range.end > removed.end {
        removed.start + inserted_len..shift(span.range.end)
    } else {
        return None;
    };
    (next.start < next.end).then_some(ColorSpan::new(next, span.color))
}

/// Build GPUI [`TextRun`]s covering one visual row in display coordinates, combining `spans`
/// and an optional IME `marked_range` underline.
pub(super) fn runs_for_row(
    row_range: &Range<usize>,
    display: &DisplayLine<'_>,
    spans: &[ColorSpan],
    marked_range: Option<&Range<usize>>,
    default_color: Hsla,
    font: &Font,
    underline_thickness: Pixels,
) -> Vec<TextRun> {
    let disp_len = display.text().len();
    if disp_len == 0 {
        return vec![plain_run(0, font.clone(), default_color, None)];
    }

    let color_runs = collect_color_runs(row_range, display, spans, default_color);
    let marked_disp = marked_range.and_then(|marked| {
        let start = marked.start.max(row_range.start);
        let end = marked.end.min(row_range.end);
        (start < end).then(|| {
            display.raw_to_disp(start - row_range.start)..display.raw_to_disp(end - row_range.start)
        })
    });

    let mut runs = Vec::with_capacity(color_runs.len() + 2);
    for (range, color) in color_runs {
        if let Some(marked) = &marked_disp {
            push_split_marked(&mut runs, range, marked, color, font, underline_thickness);
        } else {
            runs.push(plain_run(range.len(), font.clone(), color, None));
        }
    }
    runs
}

fn collect_color_runs(
    row_range: &Range<usize>,
    display: &DisplayLine<'_>,
    spans: &[ColorSpan],
    default_color: Hsla,
) -> Vec<(Range<usize>, Hsla)> {
    let disp_len = display.text().len();
    let first = spans.partition_point(|span| span.range.end <= row_range.start);
    let mut out = Vec::new();
    let mut disp_cursor = 0;

    for span in &spans[first..] {
        if span.range.start >= row_range.end {
            break;
        }
        let raw_start = span.range.start.max(row_range.start) - row_range.start;
        let raw_end = span.range.end.min(row_range.end) - row_range.start;
        let disp_start = display.raw_to_disp(raw_start);
        let disp_end = display.raw_to_disp(raw_end);
        if disp_start > disp_cursor {
            out.push((disp_cursor..disp_start, default_color));
        }
        if disp_end > disp_start {
            out.push((disp_start..disp_end, span.color));
            disp_cursor = disp_end;
        }
    }
    if disp_cursor < disp_len {
        out.push((disp_cursor..disp_len, default_color));
    }
    out
}

fn push_split_marked(
    runs: &mut Vec<TextRun>,
    range: Range<usize>,
    marked: &Range<usize>,
    color: Hsla,
    font: &Font,
    thickness: Pixels,
) {
    let overlap_start = range.start.max(marked.start);
    let overlap_end = range.end.min(marked.end);
    if overlap_start >= overlap_end {
        runs.push(plain_run(range.len(), font.clone(), color, None));
        return;
    }
    if overlap_start > range.start {
        runs.push(plain_run(
            overlap_start - range.start,
            font.clone(),
            color,
            None,
        ));
    }
    runs.push(plain_run(
        overlap_end - overlap_start,
        font.clone(),
        color,
        Some(UnderlineStyle {
            color: Some(color),
            thickness,
            wavy: false,
        }),
    ));
    if range.end > overlap_end {
        runs.push(plain_run(
            range.end - overlap_end,
            font.clone(),
            color,
            None,
        ));
    }
}

fn plain_run(len: usize, font: Font, color: Hsla, underline: Option<UnderlineStyle>) -> TextRun {
    TextRun {
        len,
        font,
        color,
        background_color: None,
        underline,
        strikethrough: None,
    }
}

#[cfg(test)]
mod tests {
    use gpui::{font, px, rgb};

    use super::*;

    #[test]
    fn normalizes_sorts_merges_and_drops_overlap() {
        let red: Hsla = rgb(0xff_00_00).into();
        let blue: Hsla = rgb(0x00_00_ff).into();
        let spans = normalize_spans(
            "abcdef",
            vec![
                ColorSpan::new(3..6, blue),
                ColorSpan::new(0..2, red),
                ColorSpan::new(2..4, red),
            ],
        );
        assert_eq!(
            spans,
            vec![ColorSpan::new(0..4, red), ColorSpan::new(4..6, blue)]
        );
    }

    #[test]
    fn runs_for_row_splits_around_spans_and_ime_mark() {
        let default: Hsla = rgb(0xff_ff_ff).into();
        let accent: Hsla = rgb(0xff_aa_00).into();
        let spans = vec![ColorSpan::new(2..5, accent)];
        let display = DisplayLine::from_raw("abcdef", 0);
        let runs = runs_for_row(
            &(0..6),
            &display,
            &spans,
            Some(&(1..4)),
            default,
            &font("Geist"),
            px(1.),
        );
        let summary: Vec<(usize, Hsla, bool)> = runs
            .into_iter()
            .map(|run| (run.len, run.color, run.underline.is_some()))
            .collect();
        assert_eq!(
            summary,
            vec![
                (1, default, false),
                (1, default, true),
                (2, accent, true),
                (1, accent, false),
                (1, default, false),
            ]
        );
    }

    #[test]
    fn adjust_spans_shifts_and_trims_around_edit() {
        let red: Hsla = rgb(0xff_00_00).into();
        let blue: Hsla = rgb(0x00_00_ff).into();
        let mut spans = vec![ColorSpan::new(0..3, red), ColorSpan::new(6..10, blue)];
        adjust_spans_for_edit(&mut spans, 3..5, 4);
        assert_eq!(
            spans,
            vec![ColorSpan::new(0..3, red), ColorSpan::new(8..12, blue)]
        );
    }
}
