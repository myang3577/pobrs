use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, Context, CursorStyle, EventEmitter, FocusHandle, Focusable,
    IntoElement, MouseButton, MouseDownEvent, Pixels, Render, Role, SharedString, Window, div,
    prelude::*, px,
};

use super::keys::{self, Confirm, Dismiss, First, Last, Next, Previous};
use crate::Theme;
use crate::controls::{FocusNext, FocusPrevious, list::next_enabled_row, style_overlay_surface};

type SelectCallback = Box<dyn Fn(&mut Window, &mut App)>;

/// One entry in a [`super::Menu`] or [`super::ContextMenu`].
#[must_use]
pub enum MenuItem {
    /// A selectable action row.
    Action(MenuAction),
    /// A horizontal hairline separator between groups of items.
    Separator,
}

/// Configuration of a clickable action row inside a menu.
pub struct MenuAction {
    label: SharedString,
    shortcut: Option<SharedString>,
    disabled: bool,
    danger: bool,
    on_select: SelectCallback,
}

impl MenuItem {
    /// Create an enabled action item that runs `on_select` when activated.
    pub fn action(
        label: impl Into<SharedString>,
        on_select: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self::Action(MenuAction {
            label: label.into(),
            shortcut: None,
            disabled: false,
            danger: false,
            on_select: Box::new(on_select),
        })
    }

    /// Create a horizontal separator line between menu groups.
    pub fn separator() -> Self {
        Self::Separator
    }

    /// Show a keyboard shortcut hint right-aligned on an action item.
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        if let Self::Action(action) = &mut self {
            action.shortcut = Some(shortcut.into());
        }
        self
    }

    /// Disable an action item so it cannot be hovered, focused, or activated.
    pub fn disabled(mut self, disabled: bool) -> Self {
        if let Self::Action(action) = &mut self {
            action.disabled = disabled;
        }
        self
    }

    /// Style an action item with the theme's destructive text color.
    pub fn danger(mut self) -> Self {
        if let Self::Action(action) = &mut self {
            action.danger = true;
        }
        self
    }

    fn is_disabled(&self) -> bool {
        match self {
            Self::Action(action) => action.disabled,
            Self::Separator => true,
        }
    }
}

/// Lifecycle notification emitted by a [`MenuPopup`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuPopupEvent {
    Dismiss,
}

/// Keyboard-navigable popup menu shared by [`super::Menu`] and [`super::ContextMenu`].
pub(super) struct MenuPopup {
    focus_handle: FocusHandle,
    items: Vec<MenuItem>,
    highlighted: Option<usize>,
    previous_focus: Option<FocusHandle>,
    ignore_outside_in: Option<Rc<Cell<Bounds<Pixels>>>>,
}

impl EventEmitter<MenuPopupEvent> for MenuPopup {}

impl MenuPopup {
    pub(super) fn new(
        items: Vec<MenuItem>,
        previous_focus: Option<FocusHandle>,
        highlight_first: bool,
        ignore_outside_in: Option<Rc<Cell<Bounds<Pixels>>>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let highlighted = if highlight_first {
            items.iter().position(|item| !item.is_disabled())
        } else {
            None
        };
        Self {
            focus_handle: cx.focus_handle(),
            items,
            highlighted,
            previous_focus,
            ignore_outside_in,
        }
    }

    pub(super) fn restore_focus(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(previous) = self.previous_focus.take() {
            window.focus(&previous, cx);
        }
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.restore_focus(window, cx);
        cx.emit(MenuPopupEvent::Dismiss);
    }

    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.items.get(index).is_none_or(MenuItem::is_disabled) {
            return;
        }
        // Restore focus before running the callback so the callback sees the original focus or
        // can move focus to a new target (such as a dialog).
        self.restore_focus(window, cx);
        if let Some(MenuItem::Action(action)) = self.items.get(index) {
            (action.on_select)(window, cx);
        }
        cx.emit(MenuPopupEvent::Dismiss);
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let items = &self.items;
        if let Some(next) = next_enabled_row(items.len(), self.highlighted, delta, |ix| {
            items[ix].is_disabled()
        }) {
            self.highlighted = Some(next);
            cx.notify();
        }
    }

    fn on_previous(&mut self, _: &Previous, _: &mut Window, cx: &mut Context<Self>) {
        self.step(-1, cx);
    }

    fn on_next(&mut self, _: &Next, _: &mut Window, cx: &mut Context<Self>) {
        self.step(1, cx);
    }

    fn on_first(&mut self, _: &First, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(first) = self.items.iter().position(|item| !item.is_disabled()) {
            self.highlighted = Some(first);
            cx.notify();
        }
    }

    fn on_last(&mut self, _: &Last, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(last) = self.items.iter().rposition(|item| !item.is_disabled()) {
            self.highlighted = Some(last);
            cx.notify();
        }
    }

    fn on_confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.highlighted {
            self.activate(index, window, cx);
        }
    }

    fn on_dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(window, cx);
    }

    fn on_dismiss_and_focus_next(
        &mut self,
        _: &FocusNext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss(window, cx);
        window.dispatch_action(Box::new(FocusNext), cx);
    }

    fn on_dismiss_and_focus_previous(
        &mut self,
        _: &FocusPrevious,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss(window, cx);
        window.dispatch_action(Box::new(FocusPrevious), cx);
    }
}

impl Focusable for MenuPopup {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl MenuPopup {
    fn render_item(&self, ix: usize, item: &MenuItem, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let MenuItem::Action(action) = item else {
            return div()
                .h(theme.border.width)
                .w_full()
                .my(theme.space.xs)
                .bg(theme.colors.hairline)
                .into_any_element();
        };

        let colors = theme.controls.menu;
        let text_palette = if action.danger {
            theme.controls.danger_text
        } else {
            colors.text
        };
        let mut row = div()
            .id(("menu-item", ix))
            .role(Role::MenuItem)
            .aria_label(action.label.clone())
            .flex()
            .items_center()
            .justify_between()
            .gap(theme.space.xl)
            .h(theme.space.row_height)
            .px(theme.space.md)
            .whitespace_nowrap()
            .child(action.label.clone());

        if let Some(shortcut) = &action.shortcut {
            row = row.child(
                div()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child(shortcut.clone()),
            );
        }

        if action.disabled {
            return row
                .bg(colors.bg.disabled)
                .text_color(text_palette.disabled)
                .opacity(theme.controls.disabled_opacity)
                .cursor(CursorStyle::OperationNotAllowed)
                .into_any_element();
        }

        let highlighted = self.highlighted == Some(ix);
        row.cursor_pointer()
            .bg(if highlighted {
                colors.bg.selected
            } else {
                colors.bg.normal
            })
            .text_color(if highlighted {
                text_palette.selected
            } else {
                text_palette.normal
            })
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.highlighted != Some(ix) {
                    this.highlighted = Some(ix);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.activate(ix, window, cx);
                }),
            )
            .into_any_element()
    }
}

impl Render for MenuPopup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items: Vec<AnyElement> = (0..self.items.len())
            .map(|ix| self.render_item(ix, &self.items[ix], cx))
            .collect();
        let theme = Theme::get(cx);

        style_overlay_surface(
            div()
                .id("menu-popup")
                .role(Role::Menu)
                .key_context(keys::CONTEXT)
                .track_focus(&self.focus_handle)
                .occlude()
                .flex()
                .flex_col()
                .min_w(px(160.))
                .py(theme.space.xs),
            theme,
        )
        .on_action(cx.listener(Self::on_previous))
        .on_action(cx.listener(Self::on_next))
        .on_action(cx.listener(Self::on_first))
        .on_action(cx.listener(Self::on_last))
        .on_action(cx.listener(Self::on_confirm))
        .on_action(cx.listener(Self::on_dismiss))
        .on_action(cx.listener(Self::on_dismiss_and_focus_next))
        .on_action(cx.listener(Self::on_dismiss_and_focus_previous))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, window, cx| {
            if let Some(trigger) = &this.ignore_outside_in
                && trigger.get().contains(&event.position)
            {
                return;
            }
            this.dismiss(window, cx);
        }))
        .children(items)
    }
}
