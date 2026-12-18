//! Single-line text shaping, horizontal scroll, hit testing, selection, and caret painting.

use std::ops::Range;

use gpui::{
    App, Bounds, ContentMask, Context, Entity, Font, Hsla, IntoElement, LayoutId, PaintQuad,
    Pixels, Point, ShapedLine, SharedString, Style, TextAlign, TextRun, UnderlineStyle, Window,
    fill, point, px, relative, size,
};

use super::TextInput;
use crate::Theme;
use crate::controls::text::offsets::offset_to_utf16;
use crate::controls::text::surface::{TextSurface, TextSurfaceElement, register_input_and_drag};

/// The line of the last paint, kept for mouse and IME position queries.
pub(super) struct PaintedLine {
    pub(super) line: ShapedLine,
    pub(super) bounds: Bounds<Pixels>,
    font: Font,
    font_size: Pixels,
}

pub(super) fn text_input_element(input: Entity<TextInput>) -> impl IntoElement {
    TextSurfaceElement::new(InputSurface { input })
}

impl TextInput {
    /// The shaped current text and the bounds of the last paint.
    pub(super) fn current_line(&self, window: &Window) -> Option<(ShapedLine, Bounds<Pixels>)> {
        let painted = self.painted.as_ref()?;
        let text = self.core.buffer.text();
        let line = if painted.line.text == *text {
            painted.line.clone()
        } else {
            let run = text_run(text.len(), painted.font.clone(), window.text_style().color);
            window
                .text_system()
                .shape_line(text.clone(), painted.font_size, &[run], None)
        };
        Some((line, painted.bounds))
    }

    pub(super) fn caret_for_position(&self, position: Point<Pixels>, window: &Window) -> usize {
        self.current_line(window).map_or(0, |(line, bounds)| {
            line.closest_index_for_x(position.x - bounds.left() + self.scroll_x)
        })
    }

    pub(super) fn character_for_position(&self, position: Point<Pixels>, window: &Window) -> usize {
        self.current_line(window).map_or(0, |(line, bounds)| {
            line.index_for_x(position.x - bounds.left() + self.scroll_x)
                .unwrap_or(self.core.buffer.text().len())
        })
    }

    pub(super) fn ime_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (line, _) = self.current_line(window)?;
        let range = self.core.buffer.range_from_utf16(&range_utf16);
        let left = bounds.left() - self.scroll_x;
        Some(Bounds::from_corners(
            point(left + line.x_for_index(range.start), bounds.top()),
            point(left + line.x_for_index(range.end), bounds.bottom()),
        ))
    }

    pub(super) fn ime_character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let (_, bounds) = self.current_line(window)?;
        bounds.contains(&position).then(|| {
            offset_to_utf16(
                self.core.buffer.text(),
                self.caret_for_position(position, window),
            )
        })
    }
}

struct InputSurface {
    input: Entity<TextInput>,
}

struct PrepaintState {
    line: ShapedLine,
    font: Font,
    font_size: Pixels,
    scroll_x: Pixels,
    selection: Option<PaintQuad>,
    caret: Option<PaintQuad>,
}

impl TextSurface for InputSurface {
    type Prepaint = PrepaintState;

    fn request_layout(&mut self, window: &mut Window, cx: &mut App) -> LayoutId {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        window.request_layout(style, [], cx)
    }

    fn prepaint(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::Prepaint {
        let theme = Theme::get(cx);
        let input = self.input.read(cx);
        let focused = input.core.focus_handle.is_focused(window);
        let font = window.text_style().font();
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let line = shape(input, theme, font.clone(), font_size, window);
        let caret_width = theme.border.width;

        let cursor_x = line.x_for_index(input.core.buffer.cursor_offset());
        let mut scroll_x = input.scroll_x;
        if focused {
            scroll_x = scroll_x
                .max(cursor_x + caret_width - bounds.size.width)
                .min(cursor_x);
        }
        let max_scroll = (line.width + caret_width - bounds.size.width).max(px(0.));
        scroll_x = scroll_x.clamp(px(0.), max_scroll);
        let left = bounds.left() - scroll_x;

        let selection = (focused && !input.core.buffer.selected_range.is_empty()).then(|| {
            let range = &input.core.buffer.selected_range;
            fill(
                Bounds::from_corners(
                    point(left + line.x_for_index(range.start), bounds.top()),
                    point(left + line.x_for_index(range.end), bounds.bottom()),
                ),
                theme.colors.text_selection,
            )
        });
        let caret = (focused
            && window.is_window_active()
            && input.core.blink.visible
            && input.core.buffer.selected_range.is_empty()
            && !input.core.access.read_only)
            .then(|| {
                fill(
                    Bounds::new(
                        point(left + cursor_x, bounds.top()),
                        size(caret_width, bounds.size.height),
                    ),
                    theme.colors.text,
                )
            });

        self.input.update(cx, |input, _| input.scroll_x = scroll_x);
        PrepaintState {
            line,
            font,
            font_size,
            scroll_x,
            selection,
            caret,
        }
    }

    fn paint(
        &mut self,
        bounds: Bounds<Pixels>,
        prepaint: &mut Self::Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        register_input_and_drag(&self.input, bounds, TextInput::drag_to, window, cx);
        let line_height = window.line_height();
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(selection) = prepaint.selection.take() {
                window.paint_quad(selection);
            }
            let origin = point(bounds.left() - prepaint.scroll_x, bounds.top());
            let _ = prepaint
                .line
                .paint(origin, line_height, TextAlign::Left, None, window, cx);
            if let Some(caret) = prepaint.caret.take() {
                window.paint_quad(caret);
            }
        });

        let painted = PaintedLine {
            line: prepaint.line.clone(),
            bounds,
            font: prepaint.font.clone(),
            font_size: prepaint.font_size,
        };
        self.input
            .update(cx, |input, _| input.painted = Some(painted));
    }
}

fn text_run(len: usize, font: Font, color: Hsla) -> TextRun {
    TextRun {
        len,
        font,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

fn shape(
    input: &TextInput,
    theme: &Theme,
    font: Font,
    font_size: Pixels,
    window: &Window,
) -> ShapedLine {
    let raw = input.core.buffer.text();
    let (text, color): (SharedString, _) = if raw.is_empty() {
        (input.placeholder.clone(), theme.colors.text_muted)
    } else {
        (raw.clone(), window.text_style().color)
    };
    let run = text_run(text.len(), font, color);
    let runs = match &input.core.buffer.marked_range {
        Some(marked) if !raw.is_empty() => [
            TextRun {
                len: marked.start,
                ..run.clone()
            },
            TextRun {
                len: marked.len(),
                underline: Some(UnderlineStyle {
                    color: Some(color),
                    thickness: theme.border.width,
                    wavy: false,
                }),
                ..run.clone()
            },
            TextRun {
                len: text.len() - marked.end,
                ..run
            },
        ]
        .into_iter()
        .filter(|run| run.len > 0)
        .collect(),
        _ => vec![run],
    };
    window
        .text_system()
        .shape_line(text, font_size, &runs, None)
}
