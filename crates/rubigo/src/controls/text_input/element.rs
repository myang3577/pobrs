//! The text line of a [`TextInput`]: shaping, horizontal scroll, selection, and caret.

use gpui::{
    App, Bounds, ContentMask, Element, ElementId, ElementInputHandler, Entity, GlobalElementId,
    InspectorElementId, LayoutId, PaintQuad, Pixels, ShapedLine, Style, TextAlign, TextRun,
    UnderlineStyle, Window, fill, point, px, relative, size,
};

use super::{Mode, TextInput};
use crate::Theme;

pub(super) struct TextElement {
    input: Entity<TextInput>,
}

impl TextElement {
    pub(super) fn new(input: Entity<TextInput>) -> Self {
        Self { input }
    }
}

pub(super) struct PrepaintState {
    line: ShapedLine,
    scroll_x: Pixels,
    selection: Option<PaintQuad>,
    caret: Option<PaintQuad>,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let theme = Theme::get(cx);
        let input = self.input.read(cx);
        let focused = input.focus_handle.is_focused(window);
        let line = shape(input, theme, window);
        let caret_width = theme.border.width;

        let cursor_x = line.x_for_index(input.cursor_offset());
        let mut scroll_x = input.scroll_x;
        if focused {
            // Keep the caret in view.
            scroll_x = scroll_x
                .max(cursor_x + caret_width - bounds.size.width)
                .min(cursor_x);
        }
        let max_scroll = (line.width + caret_width - bounds.size.width).max(px(0.));
        scroll_x = scroll_x.clamp(px(0.), max_scroll);
        let left = bounds.left() - scroll_x;

        let selection = (focused && !input.selected_range.is_empty()).then(|| {
            let range = &input.selected_range;
            fill(
                Bounds::from_corners(
                    point(left + line.x_for_index(range.start), bounds.top()),
                    point(left + line.x_for_index(range.end), bounds.bottom()),
                ),
                theme.colors.text_selection,
            )
        });
        let caret = (focused && input.selected_range.is_empty() && input.mode != Mode::ReadOnly)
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
            scroll_x,
            selection,
            caret,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let input = self.input.read(cx);
        let focus_handle = input.focus_handle.clone();
        if input.editable() {
            window.handle_input(
                &focus_handle,
                ElementInputHandler::new(bounds, self.input.clone()),
                cx,
            );
        }
        let line_height = window.line_height();
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(selection) = prepaint.selection.take() {
                window.paint_quad(selection);
            }
            let origin = point(bounds.left() - prepaint.scroll_x, bounds.top());
            // Painting fails only when the glyph atlas is full; the next frame retries.
            let _ = prepaint
                .line
                .paint(origin, line_height, TextAlign::Left, None, window, cx);
            if let Some(caret) = prepaint.caret.take() {
                window.paint_quad(caret);
            }
        });

        let line = prepaint.line.clone();
        self.input.update(cx, |input, _| {
            input.last_layout = Some(line);
            input.last_bounds = Some(bounds);
        });
    }
}

/// Shape the text, or the placeholder when the text is empty. Marked IME text is underlined.
fn shape(input: &TextInput, theme: &Theme, window: &Window) -> ShapedLine {
    let style = window.text_style();
    let (text, color) = if input.text.is_empty() {
        (input.placeholder.clone(), theme.colors.text_muted)
    } else {
        (input.text.clone(), style.color)
    };
    let run = TextRun {
        len: text.len(),
        font: style.font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let runs = match &input.marked_range {
        Some(marked) if !input.text.is_empty() => [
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
    let font_size = style.font_size.to_pixels(window.rem_size());
    window
        .text_system()
        .shape_line(text, font_size, &runs, None)
}
