mod blink;
mod editing;
mod element;
mod input_handler;
mod keys;
mod text;

use std::ops::Range;

use gpui::{
    App, BoxShadow, Context, CursorStyle, EventEmitter, FocusHandle, Focusable, IntoElement,
    MouseButton, Pixels, Render, Role, SharedString, Subscription, WeakEntity, Window, div,
    prelude::*, px, relative,
};

use super::{ContextMenu, ControlSize, MenuItem, handle_tab_focus};
use crate::Theme;
use blink::Blink;
use element::{PaintedLine, TextElement};

pub(super) use keys::bind_keys;

/// A user action on a [`TextInput`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextInputEvent {
    /// The user changed the text.
    Change,
    /// The user pressed Enter.
    Submit,
    /// The user pressed Escape.
    Cancel,
}

/// What the user can do with a [`TextInput`]. The two flags are independent, so enabling a
/// read-only field keeps it read-only.
#[derive(Clone, Copy, Default)]
struct Access {
    read_only: bool,
    disabled: bool,
}

#[derive(Clone)]
struct Snapshot {
    text: SharedString,
    selection: Range<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditKind {
    Typing,
    Deleting,
    Other,
}

/// One step of undo and redo. Consecutive typing or deleting counts as one step.
#[derive(Default)]
struct History {
    undo: Option<Snapshot>,
    redo: Option<Snapshot>,
    last_edit: Option<EditKind>,
}

/// A single-line text field. Create it with `cx.new(|cx| TextInput::new(window, cx))` and render
/// the entity.
///
/// The field fills the width of its parent. It sends [`TextInputEvent`]s; the text itself stays
/// in the entity, read it with [`TextInput::text`]. When Tab or Shift-Tab moves the focus into the
/// field, it selects all text.
pub struct TextInput {
    focus_handle: FocusHandle,
    text: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    history: History,
    access: Access,
    size: ControlSize,
    invalid: bool,
    selecting: bool,
    scroll_x: Pixels,
    painted: Option<PaintedLine>,
    blink: Blink,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl TextInput {
    /// Create an empty, editable field.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle().tab_stop(true);
        let subscriptions = [
            cx.on_focus(&focus_handle, window, Self::on_focus),
            cx.on_blur(&focus_handle, window, |this, _, cx| this.stop_blinking(cx)),
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() && this.focus_handle.is_focused(window) {
                    this.start_blinking(window, cx);
                } else {
                    this.stop_blinking(cx);
                }
            }),
        ];
        Self {
            focus_handle,
            text: SharedString::default(),
            placeholder: SharedString::default(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            history: History::default(),
            access: Access::default(),
            size: ControlSize::Regular,
            invalid: false,
            selecting: false,
            scroll_x: px(0.),
            painted: None,
            blink: Blink::default(),
            _subscriptions: subscriptions,
        }
    }

    /// Show this text while the field is empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Let the user select and copy the text, but not change it.
    #[must_use]
    pub fn read_only(mut self) -> Self {
        self.access.read_only = true;
        self
    }

    /// Set whether Tab and Shift-Tab can move the focus to the field. It is a Tab stop by default.
    #[must_use]
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.focus_handle = self.focus_handle.tab_stop(tab_stop);
        self
    }

    /// Use compact typography and padding for toolbars and headers.
    #[must_use]
    pub fn compact(mut self) -> Self {
        self.size = ControlSize::Compact;
        self
    }

    /// The current text.
    #[must_use]
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// Replace the text and put the caret at its end. Sends no event and clears the undo step.
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        if text == self.text {
            return;
        }
        self.selected_range = text.len()..text.len();
        self.text = text;
        self.selection_reversed = false;
        self.marked_range = None;
        self.history = History::default();
        cx.notify();
    }

    /// Set whether the field uses compact typography and padding after creation.
    pub fn set_compact(&mut self, compact: bool, cx: &mut Context<Self>) {
        if self.size.set_compact(compact) {
            cx.notify();
        }
    }

    /// Set whether the field accepts input. A disabled field is not focusable. A read-only field
    /// stays read-only when it is enabled again.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.access.disabled = disabled;
        cx.notify();
    }

    /// Show the invalid state of the theme.
    pub fn set_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        if self.invalid != invalid {
            self.invalid = invalid;
            cx.notify();
        }
    }

    /// Whether the field shows the invalid state.
    #[must_use]
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// The selected byte range of the text. The range is empty when only the caret shows.
    #[must_use]
    pub fn selection(&self) -> Range<usize> {
        self.selected_range.clone()
    }

    fn editable(&self) -> bool {
        !self.access.read_only && !self.access.disabled
    }

    fn on_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A native field selects all text when the keyboard moves the focus into it.
        if window.last_input_was_keyboard() {
            self.selected_range = 0..self.text.len();
            self.selection_reversed = false;
            self.selection_changed(window, cx);
        }
        if window.is_window_active() {
            self.start_blinking(window, cx);
        }
    }

    fn context_menu_items(
        entity: &WeakEntity<Self>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<MenuItem> {
        let Some(strong) = entity.upgrade() else {
            return Vec::new();
        };
        let (focus_handle, editable, has_selection, has_text) = {
            let input = strong.read(cx);
            (
                input.focus_handle.clone(),
                input.editable(),
                !input.selected_range.is_empty(),
                !input.text.is_empty(),
            )
        };
        window.focus(&focus_handle, cx);
        let has_clipboard = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .is_some();
        let (cut_key, copy_key, paste_key, select_all_key) = if cfg!(target_os = "macos") {
            ("⌘X", "⌘C", "⌘V", "⌘A")
        } else {
            ("Ctrl+X", "Ctrl+C", "Ctrl+V", "Ctrl+A")
        };
        let cut_entity = entity.clone();
        let copy_entity = entity.clone();
        let paste_entity = entity.clone();
        let select_all_entity = entity.clone();
        vec![
            MenuItem::action("Cut", move |window, cx| {
                let _ = cut_entity.update(cx, |input, cx| input.cut(&keys::Cut, window, cx));
            })
            .shortcut(cut_key)
            .disabled(!editable || !has_selection),
            MenuItem::action("Copy", move |window, cx| {
                let _ = copy_entity.update(cx, |input, cx| input.copy(&keys::Copy, window, cx));
            })
            .shortcut(copy_key)
            .disabled(!has_selection),
            MenuItem::action("Paste", move |window, cx| {
                let _ = paste_entity.update(cx, |input, cx| input.paste(&keys::Paste, window, cx));
            })
            .shortcut(paste_key)
            .disabled(!editable || !has_clipboard),
            MenuItem::separator(),
            MenuItem::action("Select All", move |window, cx| {
                let _ = select_all_entity.update(cx, |input, cx| {
                    input.select_all(&keys::SelectAll, window, cx);
                });
            })
            .shortcut(select_all_key)
            .disabled(!has_text),
        ]
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn line_shadow(&self, theme: &Theme, focused: bool) -> Vec<BoxShadow> {
        let line = theme.controls.input.border;
        let (color, width) = match (self.invalid, focused) {
            (true, false) => {
                return vec![
                    BoxShadow::new(px(0.), px(0.), theme.colors.danger)
                        .spread_radius(theme.border.width)
                        .inset(),
                ];
            }
            (true, true) => (theme.colors.danger, theme.border.selection_width),
            (false, true) => (line.active, theme.border.selection_width),
            (false, false) if self.access.disabled => (line.disabled, theme.border.width),
            (false, false) => (line.normal, theme.border.width),
        };
        vec![BoxShadow::new(px(0.), -width, color).inset()]
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let focused = self.focus_handle.is_focused(window);
        let colors = theme.controls.input;
        let hover_line =
            vec![BoxShadow::new(px(0.), -theme.border.width, colors.border.hover).inset()];
        let (pad_x, pad_y, text_size) = self.size.field_metrics(theme);
        let mut field = div()
            .id("text-input")
            .role(Role::TextInput)
            .when(!self.placeholder.is_empty(), |field| {
                field.aria_label(self.placeholder.clone())
            })
            .w_full()
            .px(pad_x)
            .py(pad_y)
            .bg(colors.bg.normal)
            .font_family(theme.text.family.clone())
            .text_size(text_size)
            .line_height(relative(theme.text.line_height))
            .text_color(colors.text.normal)
            .shadow(self.line_shadow(theme, focused))
            .when(
                !focused && !self.invalid && !self.access.disabled,
                |field| field.hover(|style| style.shadow(hover_line)),
            );

        if self.access.disabled {
            field = field
                .opacity(theme.controls.disabled_opacity)
                .cursor(CursorStyle::OperationNotAllowed);
        } else {
            field = handle_tab_focus(
                field
                    .key_context(keys::CONTEXT)
                    .track_focus(&self.focus_handle)
                    .cursor(CursorStyle::IBeam)
                    .on_action(cx.listener(Self::left))
                    .on_action(cx.listener(Self::right))
                    .on_action(cx.listener(Self::word_left))
                    .on_action(cx.listener(Self::word_right))
                    .on_action(cx.listener(Self::select_left))
                    .on_action(cx.listener(Self::select_right))
                    .on_action(cx.listener(Self::select_word_left))
                    .on_action(cx.listener(Self::select_word_right))
                    .on_action(cx.listener(Self::home))
                    .on_action(cx.listener(Self::end))
                    .on_action(cx.listener(Self::select_to_home))
                    .on_action(cx.listener(Self::select_to_end))
                    .on_action(cx.listener(Self::select_all))
                    .on_action(cx.listener(Self::copy))
                    .on_action(cx.listener(|_, _: &keys::Submit, _, cx| {
                        cx.emit(TextInputEvent::Submit);
                    }))
                    .on_action(cx.listener(|_, _: &keys::Cancel, _, cx| {
                        cx.emit(TextInputEvent::Cancel);
                        // Let a parent such as a dialog close on Escape too.
                        cx.propagate();
                    }))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
                    .when(focused, |field| {
                        // A click outside blurs the field, as on a native input, even where the
                        // target cannot take the focus.
                        field.on_mouse_down_out(cx.listener(|this, _, window, cx| {
                            if this.focus_handle.is_focused(window) {
                                window.blur(cx);
                            }
                        }))
                    }),
            );
        }
        if self.editable() {
            field = field
                .on_action(cx.listener(Self::backspace))
                .on_action(cx.listener(Self::delete))
                .on_action(cx.listener(Self::delete_word_left))
                .on_action(cx.listener(Self::delete_word_right))
                .on_action(cx.listener(Self::cut))
                .on_action(cx.listener(Self::paste))
                .on_action(cx.listener(Self::undo))
                .on_action(cx.listener(Self::redo))
                .on_action(|_: &keys::ShowCharacterPalette, window, _| {
                    window.show_character_palette();
                });
        }

        let entity = cx.weak_entity();
        ContextMenu::new(
            "text-input-context-menu",
            field.child(TextElement::new(cx.entity())),
            move |window, cx| Self::context_menu_items(&entity, window, cx),
        )
        .disabled(self.access.disabled)
        .w_full()
    }
}
