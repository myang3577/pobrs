//! Shared form field, input, row selection, and modal chrome helpers used across desktop dialogs.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, AppContext, Bounds, Context, Div, Entity, FocusHandle, Focusable, IntoElement,
    ParentElement, Pixels, ScrollHandle, SharedString, Stateful, Styled, Subscription, Window,
    canvas, div, prelude::*, px, white,
};
use rubigo::{Button, Modal, TextInput, TextInputEvent, Theme};

use crate::widgets::sets::{MAX_NAME_CHARS, clamp_max_chars};

/// The focus and the scroll position of a dialog list.
pub(crate) struct ListHandles {
    pub(crate) focus: FocusHandle,
    /// Scrolls the row that the keys select into view.
    pub(crate) scroll: ScrollHandle,
}

impl ListHandles {
    pub(crate) fn new<V: 'static>(cx: &mut Context<V>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
        }
    }
}

/// Renders a vertical field wrapper (`muted label` above `control`).
pub(crate) fn labeled_field(
    label: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child(label.into()),
        )
        .child(control)
}

type InputHandler<V> = Box<dyn Fn(&mut V, &mut Window, &mut Context<V>)>;

/// Submit and cancel handlers for a single-line dialog [`TextInput`].
pub(crate) struct InputCallbacks<V> {
    submit: InputHandler<V>,
    cancel: InputHandler<V>,
}

impl<V> InputCallbacks<V> {
    pub(crate) fn new(
        submit: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
        cancel: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    ) -> Self {
        Self {
            submit: Box::new(submit),
            cancel: Box::new(cancel),
        }
    }
}

/// Creates a single-line text input initialized to `initial` (selected), optionally clamped to
/// [`MAX_NAME_CHARS`], with `Submit` and `Cancel` handlers wired.
pub(crate) fn dialog_text_input<V: 'static>(
    initial: String,
    clamp_limit: Option<usize>,
    focus_now: bool,
    callbacks: InputCallbacks<V>,
    window: &mut Window,
    cx: &mut Context<V>,
) -> (Entity<TextInput>, Subscription) {
    let input = cx.new(|cx| {
        let mut field = TextInput::new(window, cx);
        if !initial.is_empty() {
            field.set_text(initial, cx);
            field.select_all_text(cx);
        }
        field
    });
    if focus_now {
        let focus = input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    }
    let subscription =
        cx.subscribe_in(
            &input,
            window,
            move |view, field, event, window, cx| match *event {
                TextInputEvent::Change => {
                    if let Some(limit) = clamp_limit
                        && let Some(short) = clamp_max_chars(field.read(cx).text(), limit)
                    {
                        field.update(cx, |input, cx| input.set_text(short, cx));
                    }
                    cx.notify();
                }
                TextInputEvent::Submit => (callbacks.submit)(view, window, cx),
                TextInputEvent::Cancel => (callbacks.cancel)(view, window, cx),
            },
        );
    (input, subscription)
}

/// Convenience wrapper for 100-character name inputs (sets and loadouts).
pub(crate) fn clamped_name_input<V: 'static>(
    initial: String,
    callbacks: InputCallbacks<V>,
    window: &mut Window,
    cx: &mut Context<V>,
) -> (Entity<TextInput>, Subscription) {
    dialog_text_input(initial, Some(MAX_NAME_CHARS), false, callbacks, window, cx)
}

/// Records the painted window bounds of a selected list row so `Shift+F10` / Menu key can anchor
/// its context menu at that row.
pub(crate) fn track_selected_bounds(
    el: Stateful<Div>,
    selected_bounds: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
) -> Stateful<Div> {
    el.when_some(selected_bounds, |el, probe| {
        el.child(
            canvas(
                move |bounds, _, _| probe.set(Some(bounds)),
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0(),
        )
    })
}

/// Applies selected vs hovered row colors and the selected state to a listbox option
/// element.
pub(crate) fn style_selectable_row(
    el: Stateful<Div>,
    is_selected: bool,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    el.aria_selected(is_selected)
        .when(is_selected, |el| {
            el.bg(theme.colors.selection_fill).text_color(white())
        })
        .when(!is_selected, |el| {
            el.text_color(theme.colors.text)
                .hover(|style| style.bg(theme.controls.button.bg.hover))
        })
}

/// Builds a frameless-header (`close_button(false)`) modal with an Escape close callback.
pub(crate) fn dialog_modal_no_close<V: 'static>(
    id: &'static str,
    title: impl Into<SharedString>,
    width_px: f32,
    on_close: impl Fn(&mut V, &mut Context<V>) + 'static,
    cx: &Context<V>,
) -> Modal {
    let close_v = cx.entity().downgrade();
    Modal::new(id, title)
        .close_button(false)
        .w(px(width_px))
        .on_close(move |_, cx| {
            let _ = close_v.update(cx, |v, cx| on_close(v, cx));
        })
}

/// Creates a `Done` footer button invoking `on_close`.
pub(crate) fn done_button<V: 'static>(
    id: &'static str,
    on_close: impl Fn(&mut V, &mut Context<V>) + 'static,
    cx: &Context<V>,
) -> Button {
    let close_v = cx.entity().downgrade();
    Button::new(id, "Done").primary().on_click(move |_, _, cx| {
        let _ = close_v.update(cx, |v, cx| on_close(v, cx));
    })
}
