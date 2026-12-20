//! Single-line [`TextInput`] control built on the shared [`super::control::TextControl`] layer.

mod element;
mod search;

use std::{borrow::Cow, ops::Range};

use gpui::{
    App, Context, CursorStyle, EventEmitter, FocusHandle, Focusable, Hsla, IntoElement,
    MouseButton, MouseDownEvent, Pixels, Point, Render, Role, SharedString, Window, div,
    prelude::*, px, relative,
};

use super::a11y::accessible_text;
use super::control::{
    TextControl, TextCore, attach_shared_handlers, move_to, notify_selection, paste_primary_at,
    select_range, select_to, shared_context_menu, stop_selecting,
};
use super::field_line::{LineState, field_line};
use super::ime::impl_text_input_handler;
use super::keys::{Cancel, End, Home, INPUT_CONTEXT, SelectToEnd, SelectToHome, Submit};
use super::offsets::{segment_at, single_line};
use super::primary;
use super::replace_text;
use crate::Theme;
use crate::controls::{ContextMenu, ControlSize, TextTooltip, handle_tab_focus};
use element::{PaintedLine, text_input_element};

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

/// A single-line text field. Create it with `cx.new(|cx| TextInput::new(window, cx))` and render
/// the entity.
///
/// The field fills the width of its parent. It sends [`TextInputEvent`]s; the text itself stays
/// in the entity, read it with [`TextInput::text`]. When Tab or Shift-Tab moves the focus into the
/// field, it selects all text.
pub struct TextInput {
    core: TextCore,
    placeholder: SharedString,
    aria_label: SharedString,
    tooltip: Option<SharedString>,
    max_chars: Option<usize>,
    size: ControlSize,
    invalid: bool,
    text_color: Option<Hsla>,
    context_menu: bool,
    select_all_on_click: bool,
    scroll_x: Pixels,
    painted: Option<PaintedLine>,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl TextControl for TextInput {
    fn core(&self) -> &TextCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut TextCore {
        &mut self.core
    }

    fn normalize_input<'a>(&self, text: &'a str, replaced: Range<usize>) -> Cow<'a, str> {
        let line = single_line(text);
        let Some(max) = self.max_chars else {
            return line;
        };
        let current = self.core.buffer.text();
        let kept = current.chars().count() - current[replaced].chars().count();
        let room = max.saturating_sub(kept);
        match line.char_indices().nth(room) {
            Some((end, _)) => Cow::Owned(line[..end].to_owned()),
            None => line,
        }
    }

    fn on_focus_gained(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A native field selects all text when the keyboard moves the focus into it.
        if window.last_input_was_keyboard() {
            let len = self.core.buffer.text().len();
            self.core.buffer.select_range(0..len);
            notify_selection(self, window, cx);
        }
    }

    fn on_selection_updated(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn on_text_updated(
        &mut self,
        _: (Range<usize>, usize),
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(TextInputEvent::Change);
    }
}

impl_text_input_handler!(
    TextInput,
    TextInput::ime_bounds_for_range,
    TextInput::ime_character_index_for_point
);

impl TextInput {
    /// Create an empty, editable field.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            core: TextCore::new(window, cx),
            placeholder: SharedString::default(),
            aria_label: SharedString::default(),
            tooltip: None,
            max_chars: None,
            size: ControlSize::Regular,
            invalid: false,
            text_color: None,
            context_menu: true,
            select_all_on_click: false,
            scroll_x: px(0.),
            painted: None,
        }
    }

    /// Show this text while the field is empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Name the field for assistive technology. Without a name, the placeholder names the field.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self
    }

    /// Keep the text at most `max` characters long. Typed or pasted text that does not fit is cut.
    #[must_use]
    pub fn max_chars(mut self, max: usize) -> Self {
        self.max_chars = Some(max);
        self
    }

    /// Let the user select and copy the text, but not change it.
    #[must_use]
    pub fn read_only(mut self) -> Self {
        self.core.access.read_only = true;
        self
    }

    /// Select all text when a click puts the focus in the field, for a field whose text the user
    /// copies as a whole, such as a code to share.
    #[must_use]
    pub const fn select_all_on_click(mut self) -> Self {
        self.select_all_on_click = true;
        self
    }

    /// Set whether Tab and Shift-Tab can move the focus to the field. It is a Tab stop by default.
    #[must_use]
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.core.focus_handle = self.core.focus_handle.tab_stop(tab_stop);
        self
    }

    /// Use compact typography and padding for toolbars and headers.
    #[must_use]
    pub fn compact(mut self) -> Self {
        self.size = ControlSize::Compact;
        self
    }

    /// Set whether right-clicking opens the built-in editing context menu. Enabled by default.
    #[must_use]
    pub const fn context_menu(mut self, enabled: bool) -> Self {
        self.context_menu = enabled;
        self
    }

    /// Override the text color of the field, or pass `None` to use the theme default.
    pub fn set_text_color(&mut self, color: Option<Hsla>, cx: &mut Context<Self>) {
        if self.text_color != color {
            self.text_color = color;
            cx.notify();
        }
    }

    /// The current text.
    #[must_use]
    pub fn text(&self) -> &SharedString {
        self.core.buffer.text()
    }

    /// Replace the text and put the caret at its end. Sends no event and clears the undo step.
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        if self.core.buffer.set_text(text.into()) {
            cx.notify();
        }
    }

    /// Show this text while the field is empty.
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        replace_text(&mut self.placeholder, placeholder.into(), cx);
    }

    /// Name the field for assistive technology. Without a name, the placeholder names the field.
    pub fn set_aria_label(&mut self, label: impl Into<SharedString>, cx: &mut Context<Self>) {
        replace_text(&mut self.aria_label, label.into(), cx);
    }

    /// Select all text in the field.
    pub fn select_all_text(&mut self, cx: &mut Context<Self>) {
        let len = self.core.buffer.text().len();
        self.core.buffer.select_range(0..len);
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
        self.core.access.disabled = disabled;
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
        self.core.buffer.selected_range.clone()
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was_focused = self.core.focus_handle.is_focused(window);
        window.focus(&self.core.focus_handle, cx);
        let range = match event.click_count {
            0 | 1 if self.select_all_on_click && !was_focused => 0..self.core.buffer.text().len(),
            0 | 1 => {
                let offset = self.caret_for_position(event.position, window);
                if event.modifiers.shift {
                    select_to(self, offset, window, cx);
                } else {
                    self.core.selecting = true;
                    move_to(self, offset, window, cx);
                }
                return;
            }
            2 => {
                let offset = self.character_for_position(event.position, window);
                segment_at(self.core.buffer.text(), offset)
            }
            _ => 0..self.core.buffer.text().len(),
        };
        select_range(self, range, window, cx);
    }

    fn on_middle_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let offset = self.caret_for_position(event.position, window);
        paste_primary_at(self, offset, window, cx);
    }

    pub(super) fn drag_to(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let offset = self.caret_for_position(position, window);
        select_to(self, offset, window, cx);
    }

    fn line_state(&self, focused: bool) -> LineState {
        LineState::of(self.invalid, focused, self.core.access.disabled)
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.core.focus_handle.clone()
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let focused = self.core.focus_handle.is_focused(window);
        let colors = theme.controls.input;
        let hover_line = field_line(theme, LineState::Hovered);
        let (pad_x, pad_y, text_size) = self.size.field_metrics(theme);
        let label = if self.aria_label.is_empty() {
            self.placeholder.clone()
        } else {
            self.aria_label.clone()
        };
        let mut field = accessible_text(div().id("text-input"), &self.core.buffer)
            .role(Role::TextInput)
            .when(!label.is_empty(), |field| field.aria_label(label))
            .w_full()
            .px(pad_x)
            .py(pad_y)
            .bg(colors.bg.normal)
            .font_family(theme.text.family.clone())
            .text_size(text_size)
            .line_height(relative(theme.text.line_height))
            .text_color(self.text_color.unwrap_or(colors.text.normal))
            .shadow(field_line(theme, self.line_state(focused)))
            .when(
                !focused && !self.invalid && !self.core.access.disabled,
                |field| field.hover(|style| style.shadow(hover_line)),
            );

        if self.core.access.disabled {
            field = field
                .opacity(theme.controls.disabled_opacity)
                .cursor(CursorStyle::OperationNotAllowed);
        } else {
            let interactive = attach_shared_handlers(
                field
                    .key_context(INPUT_CONTEXT)
                    .track_focus(&self.core.focus_handle)
                    .cursor(CursorStyle::IBeam)
                    .on_action(
                        cx.listener(|this, _: &Home, window, cx| move_to(this, 0, window, cx)),
                    )
                    .on_action(cx.listener(|this, _: &End, window, cx| {
                        let len = this.core.buffer.text().len();
                        move_to(this, len, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &SelectToHome, window, cx| {
                        select_to(this, 0, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &SelectToEnd, window, cx| {
                        let len = this.core.buffer.text().len();
                        select_to(this, len, window, cx);
                    }))
                    .on_action(cx.listener(|_, _: &Submit, _, cx| {
                        cx.emit(TextInputEvent::Submit);
                    }))
                    .on_action(cx.listener(|_, _: &Cancel, _, cx| {
                        cx.emit(TextInputEvent::Cancel);
                        cx.propagate();
                    }))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                    .on_mouse_up(MouseButton::Left, cx.listener(stop_selecting))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(stop_selecting))
                    .when(primary::SUPPORTED && self.core.editable(), |field| {
                        field.on_mouse_down(
                            MouseButton::Middle,
                            cx.listener(Self::on_middle_mouse_down),
                        )
                    }),
                focused,
                self.core.editable(),
                cx,
            );
            field = handle_tab_focus(interactive);
        }

        let entity = cx.weak_entity();
        let field = field.when_some(self.tooltip.clone(), |field, text| {
            field.tooltip(move |_, cx| cx.new(|_| TextTooltip(text.clone())).into())
        });
        ContextMenu::new(
            "text-input-context-menu",
            field.child(text_input_element(cx.entity())),
            move |window, cx| shared_context_menu(&entity, window, cx),
        )
        .disabled(self.core.access.disabled || !self.context_menu)
        .w_full()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        AppContext, Context, Entity, Focusable, IntoElement, Render, TestAppContext,
        VisualTestContext, Window, div, prelude::*,
    };

    use super::TextInput;
    use crate::controls::text::blink::BLINK_INTERVAL;

    struct Root {
        input: Entity<TextInput>,
    }

    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(self.input.clone())
        }
    }

    fn open(cx: &mut TestAppContext) -> (Entity<TextInput>, &mut VisualTestContext) {
        assert!(cx.update(crate::init).is_ok());
        let (root, cx) = cx.add_window_view(|window, cx| Root {
            input: cx.new(|cx| TextInput::new(window, cx)),
        });
        let input = root.read_with(cx, |root, _| root.input.clone());
        let handle = input.read_with(cx, Focusable::focus_handle);
        cx.update(|window, cx| {
            window.activate_window();
            window.focus(&handle, cx);
        });
        cx.run_until_parked();
        (input, cx)
    }

    fn visible(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> bool {
        input.read_with(cx, |input, _| input.core.blink.visible)
    }

    #[gpui::test]
    fn max_chars_cuts_typed_and_pasted_text(cx: &mut TestAppContext) {
        let (input, cx) = open(cx);
        input.update(cx, |input, _| input.max_chars = Some(5));

        cx.simulate_input("abcdefg");
        assert_eq!(
            input.read_with(cx, |input, _| input.text().clone()),
            "abcde"
        );
        cx.simulate_keystrokes("left left shift-left");
        cx.write_to_clipboard(gpui::ClipboardItem::new_string("xyz".to_owned()));
        cx.simulate_keystrokes("secondary-v");
        assert_eq!(
            input.read_with(cx, |input, _| input.text().clone()),
            "abxde"
        );
    }

    #[gpui::test]
    fn caret_blinks_and_stays_on_while_typing(cx: &mut TestAppContext) {
        let (input, cx) = open(cx);

        assert!(visible(&input, cx));
        cx.executor().advance_clock(BLINK_INTERVAL);
        assert!(!visible(&input, cx));
        cx.executor().advance_clock(BLINK_INTERVAL);
        assert!(visible(&input, cx));

        cx.executor().advance_clock(BLINK_INTERVAL);
        cx.simulate_input("a");
        assert!(visible(&input, cx));
        cx.executor().advance_clock(BLINK_INTERVAL / 2);
        cx.simulate_input("b");
        cx.executor().advance_clock(BLINK_INTERVAL / 2);
        assert!(visible(&input, cx));
        cx.executor().advance_clock(BLINK_INTERVAL / 2);
        assert!(!visible(&input, cx));
    }

    #[gpui::test]
    fn caret_stops_blinking_in_an_inactive_window(cx: &mut TestAppContext) {
        let (input, cx) = open(cx);

        cx.deactivate_window();
        for _ in 0..3 {
            cx.executor().advance_clock(BLINK_INTERVAL);
            assert!(visible(&input, cx));
        }
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.executor().advance_clock(BLINK_INTERVAL);
        assert!(!visible(&input, cx));
    }
}
