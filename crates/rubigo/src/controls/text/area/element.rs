//! Visible-row layout, selection/caret quad assembly, and painting for [`super::TextArea`].

use std::ops::Range;

use gpui::{
    App, AvailableSpace, Bounds, Entity, Font, IntoElement, LayoutId, PaintQuad, Pixels, Point,
    ScrollHandle, ShapedLine, Style, TextAlign, Window, fill, point, px, size,
};

use super::TextArea;
use super::geometry::{
    PaintedArea, ShapedRow, selection_quad_for_row, shape_placeholder, shape_visual_row,
    visible_row_range,
};
use super::wrap::DisplayLine;
use crate::Theme;
use crate::controls::text::surface::{TextSurface, TextSurfaceElement, register_input_and_drag};

pub(super) fn text_area_element(area: Entity<TextArea>) -> impl IntoElement {
    TextSurfaceElement::new(AreaSurface { area })
}

struct AreaSurface {
    area: Entity<TextArea>,
}

struct PrepaintState {
    painted_rows: Vec<(usize, ShapedLine)>,
    placeholder_rows: Vec<ShapedLine>,
    selections: Vec<PaintQuad>,
    caret: Option<PaintQuad>,
    content_origin: Point<Pixels>,
    viewport_bounds: Bounds<Pixels>,
    pad_x: Pixels,
    pad_y: Pixels,
    line_height: Pixels,
    font: Font,
    font_size: Pixels,
    wrap_width: Pixels,
}

impl TextSurface for AreaSurface {
    type Prepaint = PrepaintState;

    fn request_layout(&mut self, window: &mut Window, _: &mut App) -> LayoutId {
        let area = self.area.clone();
        window.request_measured_layout(
            Style::default(),
            move |known_dimensions, available_space, _, cx| {
                measure_area(&area, known_dimensions.width, available_space.width, cx)
            },
        )
    }

    fn prepaint(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::Prepaint {
        let theme = Theme::get(cx);
        let pad_x = theme.space.md;
        let pad_y = theme.space.md;
        let wrap_width = (bounds.size.width - pad_x * 2.).max(px(0.));

        let (font, font_size, line_height) = {
            let area = self.area.read(cx);
            (
                area.resolved_font(theme),
                area.resolved_text_size(theme),
                area.resolved_line_height(theme),
            )
        };

        self.area.update(cx, |area, cx| {
            area.ensure_wrap(&font, font_size, wrap_width, cx);
        });

        let theme = Theme::get(cx);
        let area = self.area.read(cx);
        let focused = area.core.focus_handle.is_focused(window);
        let scroll_handle = area.scroll_handle.clone();
        let raw_viewport = scroll_handle.bounds();
        let viewport_bounds = if raw_viewport.size.height > px(0.) {
            raw_viewport
        } else {
            bounds
        };

        let (scroll_y, scroll_delta_y) = adjust_scroll_for_caret(
            area,
            &scroll_handle,
            bounds.size.height,
            viewport_bounds.size.height,
            pad_y,
            line_height,
        );
        let content_origin = point(bounds.origin.x, bounds.origin.y + scroll_delta_y);
        let total_rows = area.wrap.as_ref().map_or(0, |wrap| wrap.rows().len());
        let visible_range = visible_row_range(
            scroll_y,
            viewport_bounds.size.height,
            pad_y,
            line_height,
            total_rows,
        );
        let (painted_rows, selections, caret) = prepaint_visible_rows(
            area,
            visible_range,
            focused,
            point(content_origin.x + pad_x, content_origin.y + pad_y),
            line_height,
            &font,
            font_size,
            theme,
            window,
        );
        let placeholder_rows = if area.core.buffer.text().is_empty() && !area.placeholder.is_empty()
        {
            shape_placeholder(
                &area.placeholder,
                wrap_width,
                &font,
                font_size,
                theme.colors.text_muted,
                window,
                cx,
            )
        } else {
            Vec::new()
        };

        self.area.update(cx, |area, _| area.scroll_to_caret = false);

        PrepaintState {
            painted_rows,
            placeholder_rows,
            selections,
            caret,
            content_origin,
            viewport_bounds,
            pad_x,
            pad_y,
            line_height,
            font,
            font_size,
            wrap_width,
        }
    }

    fn paint(
        &mut self,
        _: Bounds<Pixels>,
        prepaint: &mut Self::Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        register_input_and_drag(
            &self.area,
            prepaint.viewport_bounds,
            TextArea::drag_to,
            window,
            cx,
        );
        paint_content(prepaint, window, cx);
        let painted = PaintedArea {
            viewport_bounds: prepaint.viewport_bounds,
            pad_x: prepaint.pad_x,
            pad_y: prepaint.pad_y,
            line_height: prepaint.line_height,
            font: prepaint.font.clone(),
            font_size: prepaint.font_size,
            wrap_width: prepaint.wrap_width,
            rows: prepaint
                .painted_rows
                .iter()
                .map(|(row_ix, line)| ShapedRow {
                    row_ix: *row_ix,
                    line: line.clone(),
                })
                .collect(),
        };
        self.area.update(cx, |area, _| area.painted = Some(painted));
    }
}

fn measure_area(
    area: &Entity<TextArea>,
    known_width: Option<Pixels>,
    available_width: AvailableSpace,
    cx: &mut App,
) -> gpui::Size<Pixels> {
    let theme = Theme::get(cx);
    let pad_x = theme.space.md;
    let pad_y = theme.space.md;
    let width = known_width.unwrap_or(match available_width {
        AvailableSpace::Definite(w) => w,
        AvailableSpace::MinContent | AvailableSpace::MaxContent => px(200.),
    });
    let wrap_width = (width - pad_x * 2.).max(px(0.));
    let (row_count, line_height) = area.update(cx, |area, cx| {
        let theme = Theme::get(cx);
        let font = area.resolved_font(theme);
        let font_size = area.resolved_text_size(theme);
        let line_height = area.resolved_line_height(theme);
        area.ensure_wrap(&font, font_size, wrap_width, cx);
        let rows = area
            .wrap
            .as_ref()
            .map_or(1, |wrap| wrap.rows().len().max(1));
        (rows, line_height)
    });
    #[expect(
        clippy::cast_precision_loss,
        reason = "Row count fits in f32 for document height computation."
    )]
    let height = line_height * row_count as f32 + pad_y * 2.;
    size(width, height)
}

fn paint_content(prepaint: &mut PrepaintState, window: &mut Window, cx: &mut App) {
    let text_left = prepaint.content_origin.x + prepaint.pad_x;
    let text_top = prepaint.content_origin.y + prepaint.pad_y;
    let line_height = prepaint.line_height;

    for quad in prepaint.selections.drain(..) {
        window.paint_quad(quad);
    }

    if prepaint.placeholder_rows.is_empty() {
        for (row_ix, line) in &prepaint.painted_rows {
            #[expect(
                clippy::cast_precision_loss,
                reason = "Row index fits in f32 for painting row origin."
            )]
            let origin = point(text_left, text_top + line_height * *row_ix as f32);
            let _ = line.paint(origin, line_height, TextAlign::Left, None, window, cx);
        }
    } else {
        for (row_ix, line) in prepaint.placeholder_rows.iter().enumerate() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "Placeholder row index fits in f32 for painting row origin."
            )]
            let origin = point(text_left, text_top + line_height * row_ix as f32);
            let _ = line.paint(origin, line_height, TextAlign::Left, None, window, cx);
        }
    }

    if let Some(caret) = prepaint.caret.take() {
        window.paint_quad(caret);
    }
}

fn adjust_scroll_for_caret(
    area: &TextArea,
    scroll_handle: &ScrollHandle,
    content_height: Pixels,
    viewport_height: Pixels,
    pad_y: Pixels,
    line_height: Pixels,
) -> (Pixels, Pixels) {
    let old_scroll_y = (-scroll_handle.offset().y).max(px(0.));
    let max_scroll_y = (content_height - viewport_height).max(px(0.));
    let mut scroll_y = old_scroll_y.clamp(px(0.), max_scroll_y);

    if area.scroll_to_caret
        && let Some(wrap) = &area.wrap
    {
        let caret_row = wrap.row_for_offset(area.core.buffer.cursor_offset(), area.affinity);
        #[expect(
            clippy::cast_precision_loss,
            reason = "Caret row index fits in f32 for pixel scroll calculation."
        )]
        let caret_top = pad_y + line_height * caret_row as f32;
        let caret_bottom = caret_top + line_height;
        if caret_top < scroll_y + pad_y {
            scroll_y = (caret_top - pad_y).max(px(0.));
        } else if caret_bottom + pad_y > scroll_y + viewport_height {
            scroll_y = (caret_bottom + pad_y - viewport_height).max(px(0.));
        }
        scroll_y = scroll_y.clamp(px(0.), max_scroll_y);
        if (scroll_y - old_scroll_y).abs() > px(0.01) {
            scroll_handle.set_offset(point(px(0.), -scroll_y));
        }
    }
    (scroll_y, old_scroll_y - scroll_y)
}

#[expect(
    clippy::too_many_arguments,
    reason = "Visible-row prepaint needs area state, row range, layout metrics, font, theme, and window."
)]
fn prepaint_visible_rows(
    area: &TextArea,
    visible_range: Range<usize>,
    focused: bool,
    text_origin: Point<Pixels>,
    line_height: Pixels,
    font: &Font,
    font_size: Pixels,
    theme: &Theme,
    window: &Window,
) -> (Vec<(usize, ShapedLine)>, Vec<PaintQuad>, Option<PaintQuad>) {
    let text = area.core.buffer.text();
    let default_color = theme.controls.text_area.text.normal;
    let caret_width = theme.border.width;
    let mut painted_rows = Vec::with_capacity(visible_range.len());
    let mut selections = Vec::new();
    let mut caret = None;

    let show_selection = focused && !area.core.buffer.selected_range.is_empty();
    let show_caret = focused
        && window.is_window_active()
        && area.core.blink.visible
        && area.core.buffer.selected_range.is_empty()
        && !area.core.access.read_only;

    if let Some(wrap) = &area.wrap {
        let caret_row_ix = show_caret
            .then(|| wrap.row_for_offset(area.core.buffer.cursor_offset(), area.affinity));

        for row_ix in visible_range {
            let row = &wrap.rows()[row_ix];
            let raw = &text[row.range.clone()];
            let display = DisplayLine::from_raw(raw, row.start_col);
            let shaped = shape_visual_row(
                row,
                &display,
                &area.color_spans,
                area.core.buffer.marked_range.as_ref(),
                default_color,
                font,
                font_size,
                theme.border.width,
                window,
            );
            #[expect(
                clippy::cast_precision_loss,
                reason = "Row index fits in f32 for row vertical origin."
            )]
            let row_y = text_origin.y + line_height * row_ix as f32;

            if show_selection
                && let Some(quad) = selection_quad_for_row(
                    row,
                    &display,
                    &shaped,
                    &area.core.buffer.selected_range,
                    text_origin.x,
                    row_y,
                    line_height,
                    theme.colors.text_selection,
                )
            {
                selections.push(quad);
            }

            if caret_row_ix == Some(row_ix) {
                let local_raw = area
                    .core
                    .buffer
                    .cursor_offset()
                    .saturating_sub(row.range.start)
                    .min(raw.len());
                let cursor_x = shaped.x_for_index(display.raw_to_disp(local_raw));
                caret = Some(fill(
                    Bounds::new(
                        point(text_origin.x + cursor_x, row_y),
                        size(caret_width, line_height),
                    ),
                    theme.colors.text,
                ));
            }

            painted_rows.push((row_ix, shaped));
        }
    }

    (painted_rows, selections, caret)
}
