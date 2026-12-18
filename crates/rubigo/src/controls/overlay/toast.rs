//! Toasts: short messages in a stack at the bottom left of the window, each with a Dismiss button.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, ElementId, FontWeight, Global, IntoElement, Role, SharedString,
    StyleRefinement, Window, div, ease_out_quint, prelude::*, relative,
};

use crate::Theme;
use crate::controls::Button;

/// The fade-in time of a new toast.
const SHOW_DURATION: Duration = Duration::from_millis(250);

/// The ID of a shown toast.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToastId(u64);

/// The shown toasts, oldest first. [`crate::init`] sets this global; a view that shows a
/// [`ToastStack`] observes it.
#[derive(Default)]
pub struct Toasts {
    shown: Vec<(ToastId, SharedString)>,
    next_id: u64,
}

impl Global for Toasts {}

impl Toasts {
    /// Shows a toast. The first line of `message` is its title, and the other lines its body.
    pub fn add(message: impl Into<SharedString>, cx: &mut App) -> ToastId {
        let message = message.into();
        cx.update_global(|toasts: &mut Self, _| {
            toasts.next_id += 1;
            let id = ToastId(toasts.next_id);
            toasts.shown.push((id, message));
            id
        })
    }

    /// Hides the toast `id`. An ID that is not shown does nothing.
    pub fn remove(id: ToastId, cx: &mut App) {
        if !cx
            .global::<Self>()
            .shown
            .iter()
            .any(|(shown, _)| *shown == id)
        {
            return;
        }
        cx.update_global(|toasts: &mut Self, _| toasts.shown.retain(|(shown, _)| *shown != id));
    }

    /// The messages of the shown toasts, oldest first.
    #[must_use]
    pub fn messages(cx: &App) -> Vec<SharedString> {
        cx.global::<Self>()
            .shown
            .iter()
            .map(|(_, message)| message.clone())
            .collect()
    }
}

/// The shown [`Toasts`], at the bottom left of the parent, the oldest at the bottom.
#[derive(IntoElement)]
#[must_use]
pub struct ToastStack {
    id: ElementId,
    style: StyleRefinement,
}

impl ToastStack {
    /// Create the stack. Set its width with [`Styled`].
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for ToastStack {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ToastStack {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let cards: Vec<_> = cx
            .global::<Toasts>()
            .shown
            .iter()
            .map(|(id, message)| toast_card(*id, message, theme))
            .collect();
        let mut stack = div()
            .id(self.id)
            .absolute()
            .left_0()
            .bottom(theme.space.md)
            .flex()
            .flex_col_reverse()
            .gap(theme.space.xs)
            .font_family(theme.text.family.clone())
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .text_color(theme.colors.text)
            .children(cards);
        stack.style().refine(&self.style);
        stack
    }
}

fn toast_card(id: ToastId, message: &SharedString, theme: &Theme) -> impl IntoElement {
    let (title, body) = message
        .split_once('\n')
        .map_or((message.as_ref(), ""), |(title, body)| (title, body));
    div()
        .id(("toast", id.0))
        .debug_selector(move || format!("toast-{}", id.0))
        .role(Role::Status)
        .aria_label(SharedString::from(title.to_owned()))
        .flex()
        .flex_col()
        .items_start()
        .gap(theme.space.xs)
        .p(theme.space.md)
        .bg(theme.colors.surface)
        .border_t(theme.border.width)
        .border_r(theme.border.width)
        .border_color(theme.colors.border_strong)
        .child(
            div()
                .text_size(theme.text.toast_title)
                .font_weight(FontWeight::BOLD)
                .child(title.to_owned()),
        )
        .when(!body.is_empty(), |card| card.child(body.to_owned()))
        .child(
            Button::new(("toast-dismiss", id.0), "Dismiss")
                .on_click(move |_, _, cx| Toasts::remove(id, cx)),
        )
        .with_animation(
            ("toast-show", id.0),
            Animation::new(SHOW_DURATION).with_easing(ease_out_quint()),
            Styled::opacity,
        )
}
