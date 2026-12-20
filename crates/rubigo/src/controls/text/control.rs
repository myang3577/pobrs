//! Shared [`TextCore`] state and [`TextControl`] behavior for text input and text area controls.

use std::{borrow::Cow, ops::Range};

use gpui::{
    App, ClipboardItem, Context, Div, FocusHandle, Stateful, Subscription, WeakEntity, Window,
    prelude::*,
};

use super::blink::Blink;
use super::buffer::{Access, TextBuffer};
use super::history::EditKind;
use super::keys::{
    Backspace, Copy, Cut, Delete, DeleteToParagraphEnd, DeleteWordLeft, DeleteWordRight, Left,
    Paste, Redo, Right, SelectAll, SelectLeft, SelectRight, SelectWordLeft, SelectWordRight,
    ShowCharacterPalette, Undo, WordLeft, WordRight,
};
use super::offsets::{next_boundary, next_word_end, previous_boundary, previous_word_start};
use super::primary;
use crate::IconName;
use crate::controls::MenuItem;

/// Shared state owned by both [`super::TextInput`] and [`super::TextArea`].
pub(super) struct TextCore {
    pub(super) focus_handle: FocusHandle,
    pub(super) buffer: TextBuffer,
    pub(super) access: Access,
    pub(super) selecting: bool,
    pub(super) blink: Blink,
    _subscriptions: [Subscription; 3],
}

impl TextCore {
    pub(super) fn new<T: TextControl>(window: &mut Window, cx: &mut Context<T>) -> Self {
        let focus_handle = cx.focus_handle().tab_stop(true);
        let subscriptions = [
            cx.on_focus(&focus_handle, window, |this, window, cx| {
                this.on_focus_gained(window, cx);
                if window.is_window_active() {
                    this.start_blinking(window, cx);
                }
            }),
            cx.on_blur(&focus_handle, window, |this, _, cx| this.stop_blinking(cx)),
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() && this.core().focus_handle.is_focused(window) {
                    this.start_blinking(window, cx);
                } else {
                    this.stop_blinking(cx);
                }
            }),
        ];
        Self {
            focus_handle,
            buffer: TextBuffer::default(),
            access: Access::default(),
            selecting: false,
            blink: Blink::default(),
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn editable(&self) -> bool {
        self.access.editable()
    }
}

/// Common interface implemented by [`super::TextInput`] and [`super::TextArea`].
pub(super) trait TextControl: Sized + 'static {
    fn core(&self) -> &TextCore;
    fn core_mut(&mut self) -> &mut TextCore;
    /// The text that an edit inserts in place of `replaced` when the user enters `text`.
    fn normalize_input<'a>(&self, text: &'a str, replaced: Range<usize>) -> Cow<'a, str>;
    fn on_focus_gained(&mut self, window: &mut Window, cx: &mut Context<Self>);
    fn on_selection_updated(&mut self, window: &mut Window, cx: &mut Context<Self>);
    /// Called after an edit, undo, or redo replaced `applied.0` with `applied.1` bytes.
    fn on_text_updated(
        &mut self,
        applied: (Range<usize>, usize),
        window: &mut Window,
        cx: &mut Context<Self>,
    );

    /// Lets the control handle Undo (`redo` false) or Redo itself. Returns `false` to apply the
    /// buffer history.
    fn take_history_step(&mut self, _redo: bool, _cx: &mut Context<Self>) -> bool {
        false
    }

    /// Whether Undo and Redo can act, for the context menu.
    fn history_steps(&self) -> (bool, bool) {
        self.core().buffer.history_steps()
    }

    fn start_blinking(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.core_mut()
            .blink
            .start(window, cx, |this| &mut this.core_mut().blink);
    }

    fn stop_blinking(&mut self, cx: &mut Context<Self>) {
        self.core_mut().blink.stop(cx);
    }

    fn pause_blinking(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.core_mut()
            .blink
            .pause(window, cx, |this| &mut this.core_mut().blink);
    }
}

/// Attach all shared navigation, selection, clipboard, blur-on-outside-click, and edit handlers.
pub(super) fn attach_shared_handlers<T: TextControl>(
    element: Stateful<Div>,
    focused: bool,
    editable: bool,
    cx: &mut Context<T>,
) -> Stateful<Div> {
    let mut el = element
        .on_action(cx.listener(|this: &mut T, _: &Left, window, cx| move_left(this, window, cx)))
        .on_action(cx.listener(|this: &mut T, _: &Right, window, cx| move_right(this, window, cx)))
        .on_action(
            cx.listener(|this: &mut T, _: &WordLeft, window, cx| move_word_left(this, window, cx)),
        )
        .on_action(cx.listener(|this: &mut T, _: &WordRight, window, cx| {
            move_word_right(this, window, cx);
        }))
        .on_action(cx.listener(|this: &mut T, _: &SelectLeft, window, cx| {
            select_left(this, window, cx);
        }))
        .on_action(cx.listener(|this: &mut T, _: &SelectRight, window, cx| {
            select_right(this, window, cx);
        }))
        .on_action(cx.listener(|this: &mut T, _: &SelectWordLeft, window, cx| {
            select_word_left(this, window, cx);
        }))
        .on_action(
            cx.listener(|this: &mut T, _: &SelectWordRight, window, cx| {
                select_word_right(this, window, cx);
            }),
        )
        .on_action(
            cx.listener(|this: &mut T, _: &SelectAll, window, cx| select_all(this, window, cx)),
        )
        .on_action(cx.listener(|this: &mut T, _: &Copy, _, cx| copy(this, cx)))
        .when(focused, |el| {
            el.on_mouse_down_out(cx.listener(|this: &mut T, _, window, cx| {
                if this.core().focus_handle.is_focused(window) {
                    window.blur(cx);
                }
            }))
        });

    if editable {
        el = el
            .on_action(
                cx.listener(|this: &mut T, _: &Backspace, window, cx| backspace(this, window, cx)),
            )
            .on_action(cx.listener(|this: &mut T, _: &Delete, window, cx| delete(this, window, cx)))
            .on_action(cx.listener(|this: &mut T, _: &DeleteWordLeft, window, cx| {
                delete_word_left(this, window, cx);
            }))
            .on_action(
                cx.listener(|this: &mut T, _: &DeleteWordRight, window, cx| {
                    delete_word_right(this, window, cx);
                }),
            )
            .on_action(
                cx.listener(|this: &mut T, _: &DeleteToParagraphEnd, window, cx| {
                    delete_to_paragraph_end(this, window, cx);
                }),
            )
            .on_action(cx.listener(|this: &mut T, _: &Cut, window, cx| cut(this, window, cx)))
            .on_action(cx.listener(|this: &mut T, _: &Paste, window, cx| paste(this, window, cx)))
            .on_action(cx.listener(|this: &mut T, _: &Undo, window, cx| undo(this, window, cx)))
            .on_action(cx.listener(|this: &mut T, _: &Redo, window, cx| redo(this, window, cx)))
            .on_action(|_: &ShowCharacterPalette, window, _| window.show_character_palette());
    }
    el
}

/// Build the standard Undo / Redo / Cut / Copy / Paste / Select All context menu for any
/// [`TextControl`].
pub(super) fn shared_context_menu<T: TextControl>(
    entity: &WeakEntity<T>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<MenuItem> {
    let Some(strong) = entity.upgrade() else {
        return Vec::new();
    };
    let (focus_handle, editable, has_selection, has_text, (can_undo, can_redo)) = {
        let control = strong.read(cx);
        let core = control.core();
        (
            core.focus_handle.clone(),
            core.editable(),
            !core.buffer.selected_range.is_empty(),
            !core.buffer.text().is_empty(),
            control.history_steps(),
        )
    };
    window.focus(&focus_handle, cx);
    let has_clipboard = cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .is_some();
    let [
        undo_key,
        redo_key,
        cut_key,
        copy_key,
        paste_key,
        select_all_key,
    ] = if cfg!(target_os = "macos") {
        ["⌘Z", "⇧⌘Z", "⌘X", "⌘C", "⌘V", "⌘A"]
    } else {
        ["Ctrl+Z", "Ctrl+Y", "Ctrl+X", "Ctrl+C", "Ctrl+V", "Ctrl+A"]
    };
    let undo_entity = entity.clone();
    let redo_entity = entity.clone();
    let cut_entity = entity.clone();
    let copy_entity = entity.clone();
    let paste_entity = entity.clone();
    let select_all_entity = entity.clone();
    vec![
        MenuItem::action("Undo", move |window, cx| {
            let _ = undo_entity.update(cx, |this, cx| undo(this, window, cx));
        })
        .icon(IconName::Undo2)
        .shortcut(undo_key)
        .disabled(!editable || !can_undo),
        MenuItem::action("Redo", move |window, cx| {
            let _ = redo_entity.update(cx, |this, cx| redo(this, window, cx));
        })
        .icon(IconName::Redo2)
        .shortcut(redo_key)
        .disabled(!editable || !can_redo),
        MenuItem::separator(),
        MenuItem::action("Cut", move |window, cx| {
            let _ = cut_entity.update(cx, |this, cx| cut(this, window, cx));
        })
        .icon(IconName::Scissors)
        .shortcut(cut_key)
        .disabled(!editable || !has_selection),
        MenuItem::action("Copy", move |_, cx| {
            let _ = copy_entity.update(cx, |this, cx| copy(this, cx));
        })
        .icon(IconName::Copy)
        .shortcut(copy_key)
        .disabled(!has_selection),
        MenuItem::action("Paste", move |window, cx| {
            let _ = paste_entity.update(cx, |this, cx| paste(this, window, cx));
        })
        .icon(IconName::ClipboardPaste)
        .shortcut(paste_key)
        .disabled(!editable || !has_clipboard),
        MenuItem::separator(),
        MenuItem::action("Select All", move |window, cx| {
            let _ = select_all_entity.update(cx, |this, cx| select_all(this, window, cx));
        })
        .icon(IconName::TextSelect)
        .shortcut(select_all_key)
        .disabled(!has_text),
    ]
}

pub(super) fn stop_selecting<T: TextControl>(
    this: &mut T,
    _: &gpui::MouseUpEvent,
    _: &mut Window,
    _: &mut Context<T>,
) {
    this.core_mut().selecting = false;
}

pub(super) fn move_to<T: TextControl>(
    this: &mut T,
    offset: usize,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    select_range(this, offset..offset, window, cx);
}

pub(super) fn select_range<T: TextControl>(
    this: &mut T,
    range: Range<usize>,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    this.core_mut().buffer.select_range(range);
    notify_selection(this, window, cx);
}

pub(super) fn select_to<T: TextControl>(
    this: &mut T,
    offset: usize,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    this.core_mut().buffer.select_to(offset);
    notify_selection(this, window, cx);
}

pub(super) fn notify_selection<T: TextControl>(
    this: &mut T,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    window.notify_text_selection_changed(&this.core().focus_handle);
    let buffer = &this.core().buffer;
    if primary::SUPPORTED && !buffer.selected_range.is_empty() {
        primary::write(&buffer.text()[buffer.selected_range.clone()], cx);
    }
    this.pause_blinking(window, cx);
    this.on_selection_updated(window, cx);
    cx.notify();
}

pub(super) fn edit<T: TextControl>(
    this: &mut T,
    range: Range<usize>,
    new_text: &str,
    kind: EditKind,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    let at = cx.background_executor().now();
    let applied = this.core_mut().buffer.edit(range, new_text, kind, at);
    notify_text(this, (applied, new_text.len()), window, cx);
}

pub(super) fn delete_to<T: TextControl>(
    this: &mut T,
    offset: usize,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    let buffer = &this.core().buffer;
    let range = if buffer.selected_range.is_empty() {
        let cursor = buffer.cursor_offset();
        cursor.min(offset)..cursor.max(offset)
    } else {
        buffer.selected_range.clone()
    };
    if range.is_empty() {
        window.play_system_bell();
        return;
    }
    edit(this, range, "", EditKind::Deleting, window, cx);
}

fn notify_text<T: TextControl>(
    this: &mut T,
    applied: (Range<usize>, usize),
    window: &mut Window,
    cx: &mut Context<T>,
) {
    window.notify_text_input_changed(&this.core().focus_handle);
    this.pause_blinking(window, cx);
    this.on_text_updated(applied, window, cx);
    cx.notify();
}

fn move_left<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let offset = if buffer.selected_range.is_empty() {
        previous_boundary(buffer.text(), buffer.cursor_offset())
    } else {
        buffer.selected_range.start
    };
    move_to(this, offset, window, cx);
}

fn move_right<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let offset = if buffer.selected_range.is_empty() {
        next_boundary(buffer.text(), buffer.cursor_offset())
    } else {
        buffer.selected_range.end
    };
    move_to(this, offset, window, cx);
}

fn move_word_left<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let offset = previous_word_start(buffer.text(), buffer.cursor_offset());
    move_to(this, offset, window, cx);
}

fn move_word_right<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let offset = next_word_end(buffer.text(), buffer.cursor_offset());
    move_to(this, offset, window, cx);
}

fn select_left<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let offset = previous_boundary(buffer.text(), buffer.cursor_offset());
    select_to(this, offset, window, cx);
}

fn select_right<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let offset = next_boundary(buffer.text(), buffer.cursor_offset());
    select_to(this, offset, window, cx);
}

fn select_word_left<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let offset = previous_word_start(buffer.text(), buffer.cursor_offset());
    select_to(this, offset, window, cx);
}

fn select_word_right<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let offset = next_word_end(buffer.text(), buffer.cursor_offset());
    select_to(this, offset, window, cx);
}

fn select_all<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let len = this.core().buffer.text().len();
    select_range(this, 0..len, window, cx);
}

fn backspace<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let offset = previous_boundary(buffer.text(), buffer.cursor_offset());
    delete_to(this, offset, window, cx);
}

fn delete<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let offset = next_boundary(buffer.text(), buffer.cursor_offset());
    delete_to(this, offset, window, cx);
}

fn delete_word_left<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let offset = previous_word_start(buffer.text(), buffer.cursor_offset());
    delete_to(this, offset, window, cx);
}

fn delete_word_right<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let offset = next_word_end(buffer.text(), buffer.cursor_offset());
    delete_to(this, offset, window, cx);
}

fn delete_to_paragraph_end<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    let (text, cursor) = (buffer.text(), buffer.cursor_offset());
    let offset = match text[cursor..].find('\n') {
        // At the end of a paragraph, the line break goes.
        Some(0) => cursor + 1,
        Some(len) => cursor + len,
        None => text.len(),
    };
    delete_to(this, offset, window, cx);
}

fn copy<T: TextControl>(this: &mut T, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    if buffer.selected_range.is_empty() {
        cx.propagate();
    } else {
        let selected = buffer.text()[buffer.selected_range.clone()].to_owned();
        cx.write_to_clipboard(ClipboardItem::new_string(selected));
    }
}

fn cut<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    let buffer = &this.core().buffer;
    if !buffer.selected_range.is_empty() {
        let range = buffer.selected_range.clone();
        let selected = buffer.text()[range.clone()].to_owned();
        cx.write_to_clipboard(ClipboardItem::new_string(selected));
        edit(this, range, "", EditKind::Other, window, cx);
    }
}

fn paste<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
        let range = this.core().buffer.selected_range.clone();
        let normalized = this.normalize_input(&text, range.clone()).into_owned();
        edit(this, range, &normalized, EditKind::Other, window, cx);
    }
}

/// Pastes the primary selection at `offset`, as a middle click does in the text fields of Linux.
pub(super) fn paste_primary_at<T: TextControl>(
    this: &mut T,
    offset: usize,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    window.focus(&this.core().focus_handle, cx);
    let Some(text) = primary::read(cx) else {
        return;
    };
    let range = offset..offset;
    let normalized = this.normalize_input(&text, range.clone()).into_owned();
    edit(this, range, &normalized, EditKind::Other, window, cx);
}

fn undo<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    if this.take_history_step(false, cx) {
        return;
    }
    if let Some(applied) = this.core_mut().buffer.undo() {
        notify_text(this, applied, window, cx);
    }
}

fn redo<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    if this.take_history_step(true, cx) {
        return;
    }
    if let Some(applied) = this.core_mut().buffer.redo() {
        notify_text(this, applied, window, cx);
    }
}
