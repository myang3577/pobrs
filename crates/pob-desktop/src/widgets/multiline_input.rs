//! Compact multi-line text field for tree node notes and timeless search lists.

use std::ops::Range;

use gpui::{
    App, ClipboardItem, Context, CursorStyle, ElementId, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, MouseButton, Pixels, Render, Role, ScrollHandle, SharedString,
    Window, div, prelude::*, px, relative,
};
use rubigo::{Scrollbar, Theme};

use super::colors;

/// Event emitted when the text in a [`MultilineInput`] changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultilineInputEvent {
    /// User edited the buffer.
    Change,
}

/// A focusable scrollable multi-line text field supporting keyboard editing, clipboard copy/cut/
/// paste, and programmatic markup wrapping.
pub struct MultilineInput {
    id: ElementId,
    aria_label: SharedString,
    text: String,
    selection: Range<usize>,
    selection_reversed: bool,
    disabled: bool,
    monospace: bool,
    height: Pixels,
    scroll_handle: ScrollHandle,
    focus_handle: FocusHandle,
}

impl EventEmitter<MultilineInputEvent> for MultilineInput {}

impl MultilineInput {
    /// Creates a multi-line field with initial `text`.
    pub fn new(id: impl Into<ElementId>, text: impl Into<String>, cx: &mut Context<Self>) -> Self {
        let text = text.into();
        let end = text.len();
        Self {
            id: id.into(),
            aria_label: SharedString::default(),
            text,
            selection: end..end,
            selection_reversed: false,
            disabled: false,
            monospace: false,
            height: px(180.),
            scroll_handle: ScrollHandle::new(),
            focus_handle: cx.focus_handle().tab_stop(true),
        }
    }

    /// Accessible label.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self
    }

    /// Fixed height of the scrolling text box.
    #[must_use]
    pub const fn height(mut self, height: Pixels) -> Self {
        self.height = height;
        self
    }

    /// Use monospace font for list entries.
    #[must_use]
    pub const fn monospace(mut self, monospace: bool) -> Self {
        self.monospace = monospace;
        self
    }

    /// Current buffer text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Current selected byte range.
    #[must_use]
    pub fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    /// Replaces the text without emitting [`MultilineInputEvent::Change`].
    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        let text = text.into();
        if self.text == text {
            return;
        }
        let end = text.len();
        self.text = text;
        self.selection = end..end;
        self.selection_reversed = false;
        cx.notify();
    }

    /// Enables or disables editing.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled == disabled {
            return;
        }
        self.disabled = disabled;
        self.focus_handle = self.focus_handle.clone().tab_stop(!disabled);
        cx.notify();
    }

    /// Sets the selection byte range (clamped to char boundaries).
    pub fn set_selection(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        let start = clamp_boundary(&self.text, range.start);
        let end = clamp_boundary(&self.text, range.end.max(start));
        self.selection = start..end;
        self.selection_reversed = false;
        cx.notify();
    }

    /// Wraps the selected text in `{open_tag}{{{selected}}}`. When no text is selected, places
    /// the caret inside the braces; otherwise places the caret after the closing brace.
    pub fn insert_markup(&mut self, open_tag: &str, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let start = clamp_boundary(&self.text, self.selection.start);
        let end = clamp_boundary(&self.text, self.selection.end);
        let selected = self.text[start..end].to_owned();
        let wrapped = format!("{open_tag}{{{selected}}}");
        let caret = if selected.is_empty() {
            start + open_tag.len() + 1
        } else {
            start + wrapped.len()
        };
        self.text.replace_range(start..end, &wrapped);
        self.selection = caret..caret;
        self.selection_reversed = false;
        cx.emit(MultilineInputEvent::Change);
        cx.notify();
    }

    fn cursor(&self) -> usize {
        if self.selection_reversed {
            self.selection.start
        } else {
            self.selection.end
        }
    }

    fn move_cursor(&mut self, next: usize, extend: bool) {
        let next = clamp_boundary(&self.text, next);
        if !extend {
            self.selection = next..next;
            self.selection_reversed = false;
            return;
        }
        let anchor = if self.selection_reversed {
            self.selection.end
        } else {
            self.selection.start
        };
        if next < anchor {
            self.selection = next..anchor;
            self.selection_reversed = true;
        } else {
            self.selection = anchor..next;
            self.selection_reversed = false;
        }
    }

    fn replace_selection(&mut self, insert: &str, cx: &mut Context<Self>) {
        let start = clamp_boundary(&self.text, self.selection.start);
        let end = clamp_boundary(&self.text, self.selection.end);
        self.text.replace_range(start..end, insert);
        let caret = start + insert.len();
        self.selection = caret..caret;
        self.selection_reversed = false;
        cx.emit(MultilineInputEvent::Change);
        cx.notify();
    }

    fn backspace(&mut self, cx: &mut Context<Self>) {
        if !self.selection.is_empty() {
            self.replace_selection("", cx);
            return;
        }
        let pos = self.cursor();
        if pos == 0 {
            return;
        }
        let prev = prev_char(&self.text, pos);
        self.text.replace_range(prev..pos, "");
        self.selection = prev..prev;
        self.selection_reversed = false;
        cx.emit(MultilineInputEvent::Change);
        cx.notify();
    }

    fn delete(&mut self, cx: &mut Context<Self>) {
        if !self.selection.is_empty() {
            self.replace_selection("", cx);
            return;
        }
        let pos = self.cursor();
        if pos >= self.text.len() {
            return;
        }
        let next = next_char(&self.text, pos);
        self.text.replace_range(pos..next, "");
        self.selection = pos..pos;
        self.selection_reversed = false;
        cx.emit(MultilineInputEvent::Change);
        cx.notify();
    }

    fn handle_shortcut(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        match key {
            "a" => {
                self.selection = 0..self.text.len();
                self.selection_reversed = false;
                cx.notify();
                true
            }
            "c" => {
                if !self.selection.is_empty() {
                    let copied = self.text[self.selection.clone()].to_owned();
                    cx.write_to_clipboard(ClipboardItem::new_string(copied));
                }
                true
            }
            "x" => {
                if !self.selection.is_empty() {
                    let copied = self.text[self.selection.clone()].to_owned();
                    cx.write_to_clipboard(ClipboardItem::new_string(copied));
                    self.replace_selection("", cx);
                }
                true
            }
            "v" => {
                if let Some(pasted) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.replace_selection(&pasted.replace("\r\n", "\n"), cx);
                }
                true
            }
            _ => false,
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let mods = event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();
        let primary = if cfg!(target_os = "macos") {
            mods.platform || mods.control
        } else {
            mods.control
        };
        if primary && !mods.alt && self.handle_shortcut(key, cx) {
            cx.stop_propagation();
            return;
        }
        if mods.control || mods.platform || mods.alt {
            return;
        }
        match key {
            "backspace" => {
                cx.stop_propagation();
                self.backspace(cx);
            }
            "delete" => {
                cx.stop_propagation();
                self.delete(cx);
            }
            "enter" => {
                cx.stop_propagation();
                self.replace_selection("\n", cx);
            }
            "left" => {
                cx.stop_propagation();
                let next = prev_char(&self.text, self.cursor());
                self.move_cursor(next, mods.shift);
                cx.notify();
            }
            "right" => {
                cx.stop_propagation();
                let next = next_char(&self.text, self.cursor());
                self.move_cursor(next, mods.shift);
                cx.notify();
            }
            "up" => {
                cx.stop_propagation();
                let next = move_vertical(&self.text, self.cursor(), -1);
                self.move_cursor(next, mods.shift);
                cx.notify();
            }
            "down" => {
                cx.stop_propagation();
                let next = move_vertical(&self.text, self.cursor(), 1);
                self.move_cursor(next, mods.shift);
                cx.notify();
            }
            "home" => {
                cx.stop_propagation();
                let start = line_start(&self.text, self.cursor());
                self.move_cursor(start, mods.shift);
                cx.notify();
            }
            "end" => {
                cx.stop_propagation();
                let end = line_end(&self.text, self.cursor());
                self.move_cursor(end, mods.shift);
                cx.notify();
            }
            _ => {
                if let Some(ch) = event.keystroke.key_char.as_deref()
                    && !ch.is_empty()
                    && ch.chars().all(|c| !c.is_control() || c == '\t')
                {
                    cx.stop_propagation();
                    self.replace_selection(ch, cx);
                }
            }
        }
    }
}

fn clamp_boundary(text: &str, offset: usize) -> usize {
    let mut pos = offset.min(text.len());
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

fn prev_char(text: &str, offset: usize) -> usize {
    let pos = clamp_boundary(text, offset);
    text[..pos].char_indices().next_back().map_or(0, |(i, _)| i)
}

fn next_char(text: &str, offset: usize) -> usize {
    let pos = clamp_boundary(text, offset);
    text[pos..]
        .chars()
        .next()
        .map_or(text.len(), |c| pos + c.len_utf8())
}

fn line_start(text: &str, offset: usize) -> usize {
    let pos = clamp_boundary(text, offset);
    text[..pos].rfind('\n').map_or(0, |idx| idx + 1)
}

fn line_end(text: &str, offset: usize) -> usize {
    let pos = clamp_boundary(text, offset);
    text[pos..].find('\n').map_or(text.len(), |idx| pos + idx)
}

fn move_vertical(text: &str, offset: usize, delta: isize) -> usize {
    let pos = clamp_boundary(text, offset);
    let cur_start = line_start(text, pos);
    let col = text[cur_start..pos].chars().count();
    let target_start = if delta < 0 {
        if cur_start == 0 {
            return 0;
        }
        line_start(text, cur_start - 1)
    } else {
        let cur_end = line_end(text, pos);
        if cur_end >= text.len() {
            return text.len();
        }
        cur_end + 1
    };
    let target_end = line_end(text, target_start);
    let line = &text[target_start..target_end];
    line.char_indices()
        .nth(col)
        .map_or(target_end, |(i, _)| target_start + i)
}

impl Focusable for MultilineInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for MultilineInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let focused = self.focus_handle.is_focused(window);
        let font = if self.monospace {
            theme.text.mono_family.clone()
        } else {
            theme.text.family.clone()
        };
        let border = if focused {
            theme.colors.accent_line
        } else {
            colors::border()
        };
        let display = render_lines(&self.text, self.cursor(), focused, theme);
        let scroll_id = ElementId::Name(format!("{}-scroll", self.id).into());
        let bar_id = ElementId::Name(format!("{}-bar", self.id).into());

        let mut outer = div()
            .id(self.id.clone())
            .role(Role::TextInput)
            .when(!self.aria_label.is_empty(), |el| {
                el.aria_label(self.aria_label.clone())
            })
            .flex()
            .w_full()
            .h(self.height)
            .bg(theme.colors.surface)
            .border_1()
            .border_color(border)
            .font_family(font)
            .text_size(theme.text.compact)
            .line_height(relative(1.35))
            .text_color(theme.colors.text);

        if self.disabled {
            outer = outer
                .opacity(theme.controls.disabled_opacity)
                .cursor(CursorStyle::OperationNotAllowed);
        } else {
            outer = outer
                .key_context("TextInput")
                .track_focus(&self.focus_handle)
                .cursor(CursorStyle::IBeam)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        window.focus(&this.focus_handle, cx);
                    }),
                )
                .on_key_down(cx.listener(Self::on_key_down));
        }

        outer
            .child(
                div()
                    .id(scroll_id)
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll_handle)
                    .px(px(6.))
                    .py(px(4.))
                    .children(display),
            )
            .child(Scrollbar::vertical(bar_id, &self.scroll_handle).auto_hide())
    }
}

fn render_lines(text: &str, cursor: usize, focused: bool, theme: &Theme) -> Vec<gpui::AnyElement> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    for raw_line in text.split('\n') {
        let end = offset + raw_line.len();
        let has_caret = focused && cursor >= offset && cursor <= end;
        let line = if has_caret {
            let local = (cursor - offset).min(raw_line.len());
            let before = raw_line[..local].to_owned();
            let after = raw_line[local..].to_owned();
            div()
                .flex()
                .flex_wrap()
                .min_h(px(16.))
                .child(before)
                .child(div().w(px(1.5)).h(px(15.)).bg(theme.colors.accent))
                .child(after)
        } else if raw_line.is_empty() {
            div().min_h(px(16.)).child(" ")
        } else {
            div().min_h(px(16.)).child(raw_line.to_owned())
        };
        out.push(line.into_any_element());
        offset = end + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext, TestAppContext};

    use super::MultilineInput;

    #[gpui::test]
    fn wraps_selected_text_or_empty_caret_with_markup(cx: &mut TestAppContext) {
        let input = cx.new(|cx| MultilineInput::new("note", "hello world", cx));
        input.update(cx, |field, cx| {
            field.set_selection(6..11, cx);
            field.insert_markup("<b>", cx);
        });
        assert_eq!(
            input.read_with(cx, |f, _| f.text().to_owned()),
            "hello <b>{world}"
        );
        assert_eq!(input.read_with(cx, |f, _| f.selection()), 16..16);

        input.update(cx, |field, cx| {
            field.insert_markup("<i>", cx);
        });
        assert_eq!(
            input.read_with(cx, |f, _| f.text().to_owned()),
            "hello <b>{world}<i>{}"
        );
        // Caret sits inside `{}`.
        assert_eq!(input.read_with(cx, |f, _| f.selection()), 20..20);
    }
}
