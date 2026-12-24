use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, ElementId, FocusHandle, FontWeight, IntoElement, KeyBinding,
    KeyContext, KeyDownEvent, MouseButton, ParentElement, Role, SharedString, Stateful,
    StyleRefinement, Styled, WeakEntity, Window, actions, deferred, div, prelude::*, px, relative,
};

use crate::controls::{Button, FocusNext, FocusPrevious, style_overlay_surface};
use crate::{Theme, layers};

actions!(
    modal,
    [
        /// Close the active modal dialog.
        Close,
    ]
);

const CONTEXT: &str = "Modal";

pub(in crate::controls) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Close, Some(CONTEXT))]);
}

type CloseListener = Rc<dyn Fn(&mut Window, &mut App)>;
type KeyDownListener = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

struct ModalState {
    focus_handle: FocusHandle,
    previous_focus: Option<FocusHandle>,
}

impl ModalState {
    fn new(
        initial_focus: Option<&FocusHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let previous_focus = window.focused(cx);
        let focus_handle = cx.focus_handle().tab_stop(false);
        window.focus(initial_focus.unwrap_or(&focus_handle), cx);
        let initial_focus = focus_handle.clone();
        window.on_next_frame(move |window, cx| {
            // Focus the first tab stop inside the modal unless the caller focused a specific child.
            if initial_focus.is_focused(window) || !initial_focus.contains_focused(window, cx) {
                focus_within(&initial_focus, true, window, cx);
            }
        });
        let window_handle = window.window_handle();
        cx.on_release(move |state, cx| {
            if let Some(previous) = state.previous_focus.take() {
                // Element state drops during `window.draw`, while the window is checked out;
                // defer focus restoration until the draw finishes and the window is available.
                cx.defer(move |cx| {
                    let _ = window_handle.update(cx, |_, window, cx| {
                        restore_drawn_focus(&previous, window, cx);
                    });
                });
            }
        })
        .detach();
        Self {
            focus_handle,
            previous_focus,
        }
    }

    fn restore_focus(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(previous) = self.previous_focus.take() {
            restore_drawn_focus(&previous, window, cx);
        }
    }
}

/// Focus `previous` if the window still draws it. An element that went away, such as a control of
/// a parent dialog that closed with this one, keeps no key context, so the keys would do nothing;
/// the focus-lost handling of the window picks a drawn element instead.
fn restore_drawn_focus(previous: &FocusHandle, window: &mut Window, cx: &mut App) {
    if previous.is_rendered(window) {
        window.focus(previous, cx);
    }
}

/// Move focus forward (`forward == true`) or backward among tab stops contained in `dialog`.
fn focus_within(dialog: &FocusHandle, forward: bool, window: &mut Window, cx: &mut App) {
    let mut visited: Vec<FocusHandle> = Vec::new();
    let step = |window: &mut Window, cx: &mut App| {
        if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
    };

    loop {
        step(window, cx);
        let Some(current) = window.focused(cx) else {
            window.focus(dialog, cx);
            return;
        };
        if dialog.contains_focused(window, cx) && !dialog.is_focused(window) {
            return;
        }
        if visited.contains(&current) {
            window.focus(dialog, cx);
            return;
        }
        visited.push(current);
    }
}

/// After the current action, move the focus back into `dialog` if it moved out.
fn keep_focus_within(dialog: &FocusHandle, forward: bool, window: &mut Window, cx: &mut App) {
    let dialog = dialog.clone();
    window.defer(cx, move |window, cx| {
        if !dialog.contains_focused(window, cx) {
            focus_within(&dialog, forward, window, cx);
        }
    });
}

/// A modal dialog overlay with a dimmed backdrop, focus trap, title bar, body, and footer actions.
///
/// The backdrop blocks mouse clicks, hover, and scroll events from reaching the window beneath.
/// Pressing Escape closes the dialog unless [`Modal::close_on_escape`] is set to `false`. Focus
/// returns to the element that held focus before the modal opened, if the window still draws it.
#[derive(IntoElement)]
#[must_use]
pub struct Modal {
    id: ElementId,
    title: SharedString,
    children: Vec<AnyElement>,
    footer: Vec<AnyElement>,
    close_button: bool,
    close_on_escape: bool,
    on_close: Option<CloseListener>,
    initial_focus: Option<FocusHandle>,
    key_context: Option<SharedString>,
    on_key_down: Option<KeyDownListener>,
    style: StyleRefinement,
}

impl Modal {
    /// Create a modal dialog with a title bar and default Close button.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            children: Vec::new(),
            footer: Vec::new(),
            close_button: true,
            close_on_escape: true,
            on_close: None,
            initial_focus: None,
            key_context: None,
            on_key_down: None,
            style: StyleRefinement::default(),
        }
    }

    /// Show or hide the Close button in the title bar. Defaults to `true`.
    pub fn close_button(mut self, show: bool) -> Self {
        self.close_button = show;
        self
    }

    /// Set whether pressing Escape invokes the close handler. Defaults to `true`.
    pub fn close_on_escape(mut self, enabled: bool) -> Self {
        self.close_on_escape = enabled;
        self
    }

    /// Focus `handle`, an element inside the dialog, when the dialog opens instead of its first
    /// tab stop. The dialog still returns focus to the element that held it before.
    pub fn initial_focus(mut self, handle: FocusHandle) -> Self {
        self.initial_focus = Some(handle);
        self
    }

    /// Add the key context `context` to the whole dialog, title bar included, so that key bindings
    /// can tell this dialog from others.
    pub fn key_context(mut self, context: impl Into<SharedString>) -> Self {
        self.key_context = Some(context.into());
        self
    }

    /// Callback run for a key that is pressed anywhere in the dialog, title bar included.
    pub fn on_key_down(
        mut self,
        listener: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_key_down = Some(Box::new(listener));
        self
    }

    /// Callback run when the user activates Close or presses Escape.
    pub fn on_close(mut self, listener: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(listener));
        self
    }

    /// Append a control (typically a [`Button`]) to the right-aligned footer bar.
    pub fn footer(mut self, element: impl IntoElement) -> Self {
        self.footer.push(element.into_any_element());
        self
    }

    /// Append several controls to the right-aligned footer bar.
    pub fn footer_children(mut self, elements: impl IntoIterator<Item = AnyElement>) -> Self {
        self.footer.extend(elements);
        self
    }

    fn render_header(
        id: &ElementId,
        title: SharedString,
        show_close: bool,
        on_close: Option<CloseListener>,
        state: WeakEntity<ModalState>,
        theme: &Theme,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(theme.space.md)
            .child(
                div()
                    .font_family(theme.text.heading_family.clone())
                    .text_size(theme.text.title)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text)
                    .child(title),
            )
            .when(show_close, |el| {
                let mut btn = Button::new(ElementId::Name(format!("{id}-close").into()), "Close");
                if let Some(on_close) = on_close {
                    btn = btn.on_click(move |_, window, cx| {
                        let _ = state.update(cx, |s, cx| s.restore_focus(window, cx));
                        on_close(window, cx);
                    });
                }
                el.child(btn)
            })
    }

    fn render_dialog(
        self,
        focus_handle: &FocusHandle,
        weak_state: WeakEntity<ModalState>,
        theme: &Theme,
    ) -> Stateful<Div> {
        let next_focus = focus_handle.clone();
        let prev_focus = focus_handle.clone();
        let next_check = focus_handle.clone();
        let prev_check = focus_handle.clone();
        let header = Self::render_header(
            &self.id,
            self.title.clone(),
            self.close_button,
            self.on_close.clone(),
            weak_state.clone(),
            theme,
        );
        let close_on_escape = self.close_on_escape;
        let close_escape = self.on_close;
        let mut key_context = KeyContext::default();
        key_context.add(CONTEXT);
        if let Some(context) = self.key_context {
            key_context.add(context);
        }

        let mut dialog = style_overlay_surface(
            div()
                .id(self.id.clone())
                .role(Role::Dialog)
                .aria_label(self.title)
                .key_context(key_context)
                .track_focus(focus_handle)
                .flex()
                .flex_col()
                .gap(theme.space.md)
                .w(px(520.))
                .max_w(relative(0.92))
                .max_h(relative(0.9))
                .p(theme.space.xl)
                .text_color(theme.colors.text),
            theme,
        )
        // Controls in the dialog (and open popovers) move the focus on Tab themselves, so the trap
        // only corrects the focus after the move. A control that does not handle Tab leaves the
        // action to the dialog.
        .capture_action(move |_: &FocusNext, window, cx| {
            keep_focus_within(&next_check, true, window, cx);
        })
        .capture_action(move |_: &FocusPrevious, window, cx| {
            keep_focus_within(&prev_check, false, window, cx);
        })
        .on_action(move |_: &FocusNext, window, cx| {
            focus_within(&next_focus, true, window, cx);
        })
        .on_action(move |_: &FocusPrevious, window, cx| {
            focus_within(&prev_focus, false, window, cx);
        })
        .on_action(move |_: &Close, window, cx| {
            if close_on_escape && let Some(on_close) = &close_escape {
                let _ = weak_state.update(cx, |s, cx| s.restore_focus(window, cx));
                on_close(window, cx);
            }
        })
        .when_some(self.on_key_down, |el, listener| {
            el.on_key_down(move |event, window, cx| listener(event, window, cx))
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .child(header)
        .child(
            div()
                .id(ElementId::Name(format!("{}-body", self.id).into()))
                .flex()
                .flex_col()
                .gap(theme.space.md)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(self.children),
        )
        .when(!self.footer.is_empty(), |el| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(theme.space.md)
                    .children(self.footer),
            )
        });
        dialog.style().refine(&self.style);
        dialog
    }
}

impl ParentElement for Modal {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Modal {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Modal {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let initial_focus = self.initial_focus.take();
        let state = window.use_keyed_state(
            ElementId::Name(format!("{}-modal-state", self.id).into()),
            cx,
            |window, cx| ModalState::new(initial_focus.as_ref(), window, cx),
        );
        let focus_handle = state.read(cx).focus_handle.clone();
        let backdrop_id = ElementId::Name(format!("{}-backdrop", self.id).into());
        let theme = Theme::get(cx);
        let dialog = self.render_dialog(&focus_handle, state.downgrade(), theme);

        let backdrop = div()
            .id(backdrop_id)
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.colors.backdrop)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(dialog);

        deferred(backdrop).with_priority(layers::MODAL)
    }
}
