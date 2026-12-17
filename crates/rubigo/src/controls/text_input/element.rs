//! The text line of a [`TextInput`]: shaping, horizontal scroll, selection, and caret.

use gpui::{
    App, Bounds, ContentMask, DispatchPhase, Element, ElementId, ElementInputHandler, Entity, Font,
    GlobalElementId, Hsla, InspectorElementId, LayoutId, MouseButton, MouseMoveEvent, PaintQuad,
    Pixels, ShapedLine, SharedString, Style, TextAlign, TextRun, UnderlineStyle, Window, fill,
    point, px, relative, size,
};

use super::TextInput;
use crate::Theme;

/// The line of the last paint, kept for mouse and IME position queries.
pub(super) struct PaintedLine {
    pub(super) line: ShapedLine,
    pub(super) bounds: Bounds<Pixels>,
    font: Font,
    font_size: Pixels,
}

impl TextInput {
    /// The shaped current text and the bounds of the last paint. The text can change between
    /// two paints, for example during IME composition; then the text is shaped again.
    pub(super) fn current_line(&self, window: &Window) -> Option<(ShapedLine, Bounds<Pixels>)> {
        let painted = self.painted.as_ref()?;
        let line = if painted.line.text == self.text {
            painted.line.clone()
        } else {
            let run = text_run(
                self.text.len(),
                painted.font.clone(),
                window.text_style().color,
            );
            window
                .text_system()
                .shape_line(self.text.clone(), painted.font_size, &[run], None)
        };
        Some((line, painted.bounds))
    }
}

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
    font: Font,
    font_size: Pixels,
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
        let font = window.text_style().font();
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let line = shape(input, theme, font.clone(), font_size, window);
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
        let caret = (focused
            && window.is_window_active()
            && input.blink.visible
            && input.selected_range.is_empty()
            && !input.access.read_only)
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
        if input.selecting {
            // A drag selection follows the pointer outside the field, which scrolls the text.
            let entity = self.input.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    entity.update(cx, |input, cx| {
                        if event.pressed_button == Some(MouseButton::Left) {
                            input.drag_to(event.position, window, cx);
                        } else {
                            input.selecting = false;
                        }
                    });
                }
            });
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

/// Shape the text, or the placeholder when the text is empty. Marked IME text is underlined.
fn shape(
    input: &TextInput,
    theme: &Theme,
    font: Font,
    font_size: Pixels,
    window: &Window,
) -> ShapedLine {
    let (text, color): (SharedString, _) = if input.text.is_empty() {
        (input.placeholder.clone(), theme.colors.text_muted)
    } else {
        (input.text.clone(), window.text_style().color)
    };
    let run = text_run(text.len(), font, color);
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
    window
        .text_system()
        .shape_line(text, font_size, &runs, None)
}
