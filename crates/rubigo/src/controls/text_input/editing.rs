//! Caret moves, edits, clipboard, and undo of a [`TextInput`].

use std::ops::Range;

use gpui::{ClipboardItem, Context, MouseDownEvent, MouseUpEvent, Pixels, Point, Window};

use super::keys::{
    Backspace, Copy, Cut, Delete, DeleteWordLeft, DeleteWordRight, End, Home, Left, Paste, Redo,
    Right, SelectAll, SelectLeft, SelectRight, SelectToEnd, SelectToHome, SelectWordLeft,
    SelectWordRight, Undo, WordLeft, WordRight,
};
use super::text::{
    next_boundary, next_word_end, previous_boundary, previous_word_start, segment_at, single_line,
};
use super::{EditKind, Snapshot, TextInput, TextInputEvent};

impl TextInput {
    pub(super) fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        let offset = if self.selected_range.is_empty() {
            previous_boundary(&self.text, self.cursor_offset())
        } else {
            self.selected_range.start
        };
        self.move_to(offset, window, cx);
    }

    pub(super) fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        let offset = if self.selected_range.is_empty() {
            next_boundary(&self.text, self.cursor_offset())
        } else {
            self.selected_range.end
        };
        self.move_to(offset, window, cx);
    }

    pub(super) fn word_left(&mut self, _: &WordLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(
            previous_word_start(&self.text, self.cursor_offset()),
            window,
            cx,
        );
    }

    pub(super) fn word_right(
        &mut self,
        _: &WordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_to(next_word_end(&self.text, self.cursor_offset()), window, cx);
    }

    pub(super) fn select_left(
        &mut self,
        _: &SelectLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(
            previous_boundary(&self.text, self.cursor_offset()),
            window,
            cx,
        );
    }

    pub(super) fn select_right(
        &mut self,
        _: &SelectRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(next_boundary(&self.text, self.cursor_offset()), window, cx);
    }

    pub(super) fn select_word_left(
        &mut self,
        _: &SelectWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(
            previous_word_start(&self.text, self.cursor_offset()),
            window,
            cx,
        );
    }

    pub(super) fn select_word_right(
        &mut self,
        _: &SelectWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(next_word_end(&self.text, self.cursor_offset()), window, cx);
    }

    pub(super) fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    pub(super) fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.text.len(), window, cx);
    }

    pub(super) fn select_to_home(
        &mut self,
        _: &SelectToHome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(0, window, cx);
    }

    pub(super) fn select_to_end(
        &mut self,
        _: &SelectToEnd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.text.len(), window, cx);
    }

    pub(super) fn select_all(
        &mut self,
        _: &SelectAll,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_range(0..self.text.len(), window, cx);
    }

    pub(super) fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.cursor_offset();
        self.delete_to(previous_boundary(&self.text, cursor), window, cx);
    }

    pub(super) fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.cursor_offset();
        self.delete_to(next_boundary(&self.text, cursor), window, cx);
    }

    pub(super) fn delete_word_left(
        &mut self,
        _: &DeleteWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cursor = self.cursor_offset();
        self.delete_to(previous_word_start(&self.text, cursor), window, cx);
    }

    pub(super) fn delete_word_right(
        &mut self,
        _: &DeleteWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cursor = self.cursor_offset();
        self.delete_to(next_word_end(&self.text, cursor), window, cx);
    }

    pub(super) fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            let selected = self.text[self.selected_range.clone()].to_owned();
            cx.write_to_clipboard(ClipboardItem::new_string(selected));
        }
    }

    pub(super) fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            let selected = self.text[self.selected_range.clone()].to_owned();
            cx.write_to_clipboard(ClipboardItem::new_string(selected));
            self.edit(self.selected_range.clone(), "", EditKind::Other, window, cx);
        }
    }

    pub(super) fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let range = self.selected_range.clone();
            self.edit(range, &single_line(&text), EditKind::Other, window, cx);
        }
    }

    pub(super) fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(snapshot) = self.history.undo.take() {
            self.history.redo = Some(self.snapshot());
            self.restore(snapshot, window, cx);
        }
    }

    pub(super) fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(snapshot) = self.history.redo.take() {
            self.history.undo = Some(self.snapshot());
            self.restore(snapshot, window, cx);
        }
    }

    pub(super) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        match event.click_count {
            0 | 1 => {
                let offset = self.caret_for_position(event.position, window);
                if event.modifiers.shift {
                    self.select_to(offset, window, cx);
                } else {
                    self.selecting = true;
                    self.move_to(offset, window, cx);
                }
            }
            2 => {
                let offset = self.character_for_position(event.position, window);
                self.select_range(segment_at(&self.text, offset), window, cx);
            }
            _ => self.select_range(0..self.text.len(), window, cx),
        }
    }

    pub(super) fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    /// Extend the drag selection to `position`, which can be outside the field.
    pub(super) fn drag_to(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let offset = self.caret_for_position(position, window);
        self.select_to(offset, window, cx);
    }

    /// The caret offset closest to `position`.
    pub(super) fn caret_for_position(&self, position: Point<Pixels>, window: &Window) -> usize {
        self.current_line(window).map_or(0, |(line, bounds)| {
            line.closest_index_for_x(position.x - bounds.left() + self.scroll_x)
        })
    }

    /// The offset of the character under `position`, or the text end after the last character.
    fn character_for_position(&self, position: Point<Pixels>, window: &Window) -> usize {
        self.current_line(window).map_or(0, |(line, bounds)| {
            line.index_for_x(position.x - bounds.left() + self.scroll_x)
                .unwrap_or(self.text.len())
        })
    }

    pub(super) fn move_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.select_range(offset..offset, window, cx);
    }

    fn select_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_range = range;
        self.selection_reversed = false;
        self.selection_changed(window, cx);
    }

    fn select_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        self.selection_changed(window, cx);
    }

    pub(super) fn selection_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.history.last_edit = None;
        window.notify_text_selection_changed(&self.focus_handle);
        self.pause_blinking(window, cx);
        cx.notify();
    }

    fn delete_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        let range = if self.selected_range.is_empty() {
            let cursor = self.cursor_offset();
            cursor.min(offset)..cursor.max(offset)
        } else {
            self.selected_range.clone()
        };
        if range.is_empty() {
            window.play_system_bell();
            return;
        }
        self.edit(range, "", EditKind::Deleting, window, cx);
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.clone(),
            selection: self.selected_range.clone(),
        }
    }

    /// Replace `range` with `new_text`, put the caret after it, and record the undo step.
    pub(super) fn edit(
        &mut self,
        range: Range<usize>,
        new_text: &str,
        kind: EditKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if kind == EditKind::Other || self.history.last_edit != Some(kind) {
            self.history.undo = Some(self.snapshot());
        }
        self.history.redo = None;
        self.history.last_edit = Some(kind);
        self.text = format!(
            "{}{new_text}{}",
            &self.text[..range.start],
            &self.text[range.end..]
        )
        .into();
        let caret = range.start + new_text.len();
        self.selected_range = caret..caret;
        self.selection_reversed = false;
        self.marked_range = None;
        self.text_changed(window, cx);
    }

    fn restore(&mut self, snapshot: Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        self.history.last_edit = None;
        self.text = snapshot.text;
        self.selected_range = snapshot.selection;
        self.selection_reversed = false;
        self.marked_range = None;
        self.text_changed(window, cx);
    }

    pub(super) fn text_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.notify_text_input_changed(&self.focus_handle);
        self.pause_blinking(window, cx);
        cx.emit(TextInputEvent::Change);
        cx.notify();
    }
}
