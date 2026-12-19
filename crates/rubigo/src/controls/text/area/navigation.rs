//! Multi-line navigation, paging, visual-line bounds, mouse selection, newline, and tab edits.

use std::ops::Range;

use gpui::{
    App, Context, Div, MouseDownEvent, Pixels, Point, Stateful, Window, point, prelude::*, px,
};

use super::wrap::CaretAffinity;
use super::{EnterKey, TextArea, TextAreaEvent};
use crate::Theme;
use crate::controls::text::control::{
    delete_to, edit, move_to, notify_selection, paste_primary_at, select_range, select_to,
};
use crate::controls::text::history::EditKind;
use crate::controls::text::keys::{
    DeleteToLineStart, DocumentEnd, DocumentStart, Down, End, Home, Newline, PageDown, PageUp,
    SelectDown, SelectPageDown, SelectPageUp, SelectToDocumentEnd, SelectToDocumentStart,
    SelectToEnd, SelectToHome, SelectUp, Submit, Up,
};
use crate::controls::text::offsets::{line_range_at, segment_at};

impl TextArea {
    pub(super) fn attach_area_actions(
        mut el: Stateful<Div>,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        el = el
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::line_start))
            .on_action(cx.listener(Self::line_end))
            .on_action(cx.listener(Self::select_to_line_start))
            .on_action(cx.listener(Self::select_to_line_end))
            .on_action(cx.listener(Self::document_start))
            .on_action(cx.listener(Self::document_end))
            .on_action(cx.listener(Self::select_to_document_start))
            .on_action(cx.listener(Self::select_to_document_end))
            .on_action(cx.listener(Self::page_up))
            .on_action(cx.listener(Self::page_down))
            .on_action(cx.listener(Self::select_page_up))
            .on_action(cx.listener(Self::select_page_down));
        if editable {
            el = el
                .on_action(cx.listener(Self::delete_to_line_start))
                .on_action(cx.listener(Self::newline))
                .on_action(cx.listener(Self::submit));
        }
        el
    }

    pub(super) fn select_area_range(
        &mut self,
        range: Range<usize>,
        affinity: CaretAffinity,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        select_range(self, range, window, cx);
        self.affinity = affinity;
    }

    fn select_area_to(
        &mut self,
        offset: usize,
        affinity: CaretAffinity,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        select_to(self, offset, window, cx);
        self.affinity = affinity;
    }

    fn move_area_to(
        &mut self,
        offset: usize,
        affinity: CaretAffinity,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_area_range(offset..offset, affinity, window, cx);
    }

    fn up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        let anchor = if self.core.buffer.selected_range.is_empty() {
            self.core.buffer.cursor_offset()
        } else {
            self.core.buffer.selected_range.start
        };
        self.move_vertical(-1, anchor, false, window, cx);
    }

    fn down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        let anchor = if self.core.buffer.selected_range.is_empty() {
            self.core.buffer.cursor_offset()
        } else {
            self.core.buffer.selected_range.end
        };
        self.move_vertical(1, anchor, false, window, cx);
    }

    fn select_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.core.buffer.cursor_offset();
        self.move_vertical(-1, cursor, true, window, cx);
    }

    fn select_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.core.buffer.cursor_offset();
        self.move_vertical(1, cursor, true, window, cx);
    }

    fn page_up(&mut self, _: &PageUp, window: &mut Window, cx: &mut Context<Self>) {
        self.move_page(-1, false, window, cx);
    }

    fn page_down(&mut self, _: &PageDown, window: &mut Window, cx: &mut Context<Self>) {
        self.move_page(1, false, window, cx);
    }

    fn select_page_up(&mut self, _: &SelectPageUp, window: &mut Window, cx: &mut Context<Self>) {
        self.move_page(-1, true, window, cx);
    }

    fn select_page_down(
        &mut self,
        _: &SelectPageDown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_page(1, true, window, cx);
    }

    fn move_page(
        &mut self,
        direction: isize,
        extend_selection: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let delta = self.page_row_count(cx) * direction;
        self.scroll_by_rows(delta);
        let cursor = self.core.buffer.cursor_offset();
        self.move_vertical(delta, cursor, extend_selection, window, cx);
    }

    fn line_start(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        let (start, _) = self.current_visual_row_bounds(cx);
        self.move_area_to(start, CaretAffinity::Downstream, window, cx);
    }

    fn line_end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        let (_, (end, affinity)) = self.current_visual_row_bounds(cx);
        self.move_area_to(end, affinity, window, cx);
    }

    fn select_to_line_start(
        &mut self,
        _: &SelectToHome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (start, _) = self.current_visual_row_bounds(cx);
        self.select_area_to(start, CaretAffinity::Downstream, window, cx);
    }

    fn select_to_line_end(&mut self, _: &SelectToEnd, window: &mut Window, cx: &mut Context<Self>) {
        let (_, (end, affinity)) = self.current_visual_row_bounds(cx);
        self.select_area_to(end, affinity, window, cx);
    }

    fn document_start(&mut self, _: &DocumentStart, window: &mut Window, cx: &mut Context<Self>) {
        move_to(self, 0, window, cx);
    }

    fn document_end(&mut self, _: &DocumentEnd, window: &mut Window, cx: &mut Context<Self>) {
        let len = self.core.buffer.text().len();
        move_to(self, len, window, cx);
    }

    fn select_to_document_start(
        &mut self,
        _: &SelectToDocumentStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        select_to(self, 0, window, cx);
    }

    fn select_to_document_end(
        &mut self,
        _: &SelectToDocumentEnd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let len = self.core.buffer.text().len();
        select_to(self, len, window, cx);
    }

    fn delete_to_line_start(
        &mut self,
        _: &DeleteToLineStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (start, _) = self.current_visual_row_bounds(cx);
        delete_to(self, start, window, cx);
    }

    fn newline(&mut self, _: &Newline, window: &mut Window, cx: &mut Context<Self>) {
        let range = self.core.buffer.selected_range.clone();
        edit(self, range, "\n", EditKind::Other, window, cx);
    }

    fn submit(&mut self, _: &Submit, window: &mut Window, cx: &mut Context<Self>) {
        if self.enter_key == EnterKey::Submit {
            cx.emit(TextAreaEvent::Submit);
        } else {
            self.newline(&Newline, window, cx);
        }
    }

    pub(super) fn insert_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let range = self.core.buffer.selected_range.clone();
        edit(self, range, "\t", EditKind::Other, window, cx);
    }

    pub(super) fn on_middle_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (offset, _) = self.caret_for_position(event.position, window, cx);
        paste_primary_at(self, offset, window, cx);
    }

    pub(super) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.core.focus_handle, cx);
        if event.click_count <= 1 {
            let (offset, affinity) = self.caret_for_position(event.position, window, cx);
            if event.modifiers.shift {
                self.select_area_to(offset, affinity, window, cx);
            } else {
                self.core.selecting = true;
                self.move_area_to(offset, affinity, window, cx);
            }
            return;
        }
        let offset = self.character_for_position(event.position, window, cx);
        let range = if event.click_count == 2 {
            segment_at(self.core.buffer.text(), offset)
        } else {
            line_range_at(self.core.buffer.text(), offset)
        };
        self.select_area_range(range, CaretAffinity::Downstream, window, cx);
    }

    pub(super) fn drag_to(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (offset, affinity) = self.caret_for_position(position, window, cx);
        self.select_area_to(offset, affinity, window, cx);
    }

    fn current_visual_row_bounds(&mut self, cx: &App) -> (usize, (usize, CaretAffinity)) {
        self.ensure_wrap_for_query(cx);
        let Some(wrap) = &self.wrap else {
            return (
                0,
                (self.core.buffer.text().len(), CaretAffinity::Downstream),
            );
        };
        let row_ix = wrap.row_for_offset(self.core.buffer.cursor_offset(), self.affinity);
        let Some(row) = wrap.rows().get(row_ix) else {
            return (
                0,
                (self.core.buffer.text().len(), CaretAffinity::Downstream),
            );
        };
        let end_affinity = if row.is_line_end {
            CaretAffinity::Downstream
        } else {
            CaretAffinity::Upstream
        };
        (row.range.start, (row.range.end, end_affinity))
    }

    fn move_vertical(
        &mut self,
        row_delta: isize,
        from_offset: usize,
        extend_selection: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ensure_wrap_for_query(cx);
        let Some((row_ix, row_count)) = self.wrap.as_ref().map(|wrap| {
            (
                wrap.row_for_offset(from_offset, self.affinity),
                wrap.rows().len(),
            )
        }) else {
            return;
        };
        if row_count == 0 {
            return;
        }

        let goal_x = self
            .goal_x
            .unwrap_or_else(|| self.x_for_offset(row_ix, from_offset, window, cx));

        let target_row_signed = row_ix.cast_signed() + row_delta;
        let (target_offset, target_affinity) = if target_row_signed < 0 {
            (0, CaretAffinity::Downstream)
        } else if target_row_signed >= row_count.cast_signed() {
            (self.core.buffer.text().len(), CaretAffinity::Downstream)
        } else {
            self.offset_for_row_x(target_row_signed.cast_unsigned(), goal_x, window, cx)
        };

        if extend_selection {
            self.core.buffer.select_to(target_offset);
        } else {
            self.core.buffer.select_range(target_offset..target_offset);
        }
        notify_selection(self, window, cx);
        // Preserve goal_x and affinity after notify_selection resets them for horizontal moves.
        self.affinity = target_affinity;
        self.goal_x = Some(goal_x);
    }

    fn page_row_count(&self, cx: &App) -> isize {
        let theme = Theme::get(cx);
        let line_height = self
            .painted
            .as_ref()
            .map_or_else(|| self.resolved_line_height(theme), |p| p.line_height);
        let viewport_height = self
            .painted
            .as_ref()
            .map_or(self.scroll_handle.bounds().size.height, |p| {
                p.viewport_bounds.size.height - p.pad_y * 2.
            });
        if viewport_height <= px(0.) || line_height <= px(0.) {
            return 10;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Viewport height divided by line height fits in isize."
        )]
        let rows = (viewport_height / line_height).floor().max(1.) as isize;
        rows
    }

    fn scroll_by_rows(&self, delta_rows: isize) {
        let Some(painted) = &self.painted else {
            return;
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "Row delta fits cleanly in f32 for pixel scroll offsets."
        )]
        let delta_px = painted.line_height * delta_rows as f32;
        let max_scroll = self.scroll_handle.max_offset().y.max(px(0.));
        let current = (-self.scroll_handle.offset().y).clamp(px(0.), max_scroll);
        let next = (current + delta_px).clamp(px(0.), max_scroll);
        self.scroll_handle.set_offset(point(px(0.), -next));
    }
}
