//! Toasts: short messages in a stack at the bottom left of the window that raised them, each with a
//! Dismiss button.

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, ElementId, FontWeight, Global, IntoElement, Role, SharedString,
    StyleRefinement, Window, WindowId, div, ease_out_quint, prelude::*, px, relative,
};

use crate::Theme;
use crate::controls::Button;

/// The fade-in time of a new toast.
const SHOW_DURATION: Duration = Duration::from_millis(250);

/// The ID of a shown toast.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToastId(u64);

type ToastActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// An action button shown on a toast, such as `View`. Clicking it runs the callback and hides the
/// toast.
#[derive(Clone)]
pub struct ToastAction {
    label: SharedString,
    on_click: ToastActionHandler,
}

impl ToastAction {
    /// Creates a toast action button with `label` that runs `on_click` when activated.
    pub fn new(
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            on_click: Rc::new(on_click),
        }
    }
}

/// A shown toast and the window that shows it.
struct Toast {
    id: ToastId,
    window: WindowId,
    message: SharedString,
    action: Option<ToastAction>,
}

/// The shown toasts of all windows, oldest first. [`crate::init`] sets this global and removes
/// the toasts of a window when it closes; a view that shows a [`ToastStack`] observes it.
#[derive(Default)]
pub struct Toasts {
    shown: Vec<Toast>,
    next_id: u64,
}

impl Global for Toasts {}

impl Toasts {
    /// Shows a toast in the window `window`. The first line of `message` is its title, and the
    /// other lines its body.
    pub fn add(window: WindowId, message: impl Into<SharedString>, cx: &mut App) -> ToastId {
        Self::push(window, message.into(), None, cx)
    }

    /// Shows a toast in `window` with an `action` button (such as `View`) that hides the toast
    /// when activated.
    pub fn add_with_action(
        window: WindowId,
        message: impl Into<SharedString>,
        action: ToastAction,
        cx: &mut App,
    ) -> ToastId {
        Self::push(window, message.into(), Some(action), cx)
    }

    fn push(
        window: WindowId,
        message: SharedString,
        action: Option<ToastAction>,
        cx: &mut App,
    ) -> ToastId {
        cx.update_global(|toasts: &mut Self, _| {
            toasts.next_id += 1;
            let id = ToastId(toasts.next_id);
            toasts.shown.push(Toast {
                id,
                window,
                message,
                action,
            });
            id
        })
    }

    /// Hides the toast `id`. An ID that is not shown does nothing.
    pub fn remove(id: ToastId, cx: &mut App) {
        Self::remove_where(|toast| toast.id == id, cx);
    }

    /// Hides the toasts of the window `window`, which closed.
    pub(crate) fn remove_window(window: WindowId, cx: &mut App) {
        Self::remove_where(|toast| toast.window == window, cx);
    }

    /// Hides the matching toasts. It notifies observers only when a toast hides.
    fn remove_where(matches: impl Fn(&Toast) -> bool, cx: &mut App) {
        if !cx.global::<Self>().shown.iter().any(&matches) {
            return;
        }
        cx.update_global(|toasts: &mut Self, _| toasts.shown.retain(|toast| !matches(toast)));
    }

    /// The messages of the shown toasts of the window `window`, oldest first.
    #[must_use]
    pub fn messages(window: WindowId, cx: &App) -> Vec<SharedString> {
        cx.global::<Self>()
            .shown
            .iter()
            .filter(|toast| toast.window == window)
            .map(|toast| toast.message.clone())
            .collect()
    }
}

/// The shown [`Toasts`] of its window, at the bottom left of the parent, the oldest at the bottom.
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let window = window.window_handle().window_id();
        let cards: Vec<_> = cx
            .global::<Toasts>()
            .shown
            .iter()
            .filter(|toast| toast.window == window)
            .map(|toast| toast_card(toast.id, &toast.message, toast.action.as_ref(), theme))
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

fn toast_card(
    id: ToastId,
    message: &SharedString,
    action: Option<&ToastAction>,
    theme: &Theme,
) -> impl IntoElement {
    let (title, body) = message
        .split_once('\n')
        .map_or((message.as_ref(), ""), |(title, body)| (title, body));
    let card = div()
        .id(("toast", id.0))
        .debug_selector(move || format!("toast-{}", id.0))
        .role(Role::Status)
        .aria_label(SharedString::from(title.to_owned()))
        .bg(theme.colors.surface)
        .border_t(theme.border.width)
        .border_r(theme.border.width)
        .border_color(theme.colors.border_strong);

    let card = if let Some(action) = action
        && body.is_empty()
    {
        compact_action_toast_card(card, id, title, action, theme)
    } else {
        standard_toast_card(card, id, title, body, action, theme)
    };

    card.with_animation(
        ("toast-show", id.0),
        Animation::new(SHOW_DURATION).with_easing(ease_out_quint()),
        Styled::opacity,
    )
}

fn compact_action_toast_card(
    card: gpui::Stateful<gpui::Div>,
    id: ToastId,
    title: &str,
    action: &ToastAction,
    theme: &Theme,
) -> gpui::Stateful<gpui::Div> {
    let on_click = Rc::clone(&action.on_click);
    let action_id = SharedString::from(format!("toast-action-{}", id.0));
    let dismiss_id = SharedString::from(format!("toast-dismiss-{}", id.0));
    card.flex()
        .items_center()
        .gap(theme.space.xs)
        .px(theme.space.md)
        .py(theme.space.sm)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(theme.text.compact)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_owned()),
        )
        .child(
            div()
                .flex_none()
                .text_color(theme.colors.text_muted)
                .child("·"),
        )
        .child(
            Button::new(action_id, action.label.clone())
                .compact()
                .flex_none()
                .px(px(6.))
                .text_size(theme.text.compact)
                .text_color(theme.colors.accent)
                .on_click(move |_, window, cx| {
                    Toasts::remove(id, cx);
                    on_click(window, cx);
                }),
        )
        .child(
            Button::new(dismiss_id, "×")
                .aria_label("Dismiss")
                .compact()
                .flex_none()
                .px(px(4.))
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .on_click(move |_, _, cx| Toasts::remove(id, cx)),
        )
}

fn standard_toast_card(
    card: gpui::Stateful<gpui::Div>,
    id: ToastId,
    title: &str,
    body: &str,
    action: Option<&ToastAction>,
    theme: &Theme,
) -> gpui::Stateful<gpui::Div> {
    let action_button = action.map(|action| {
        let on_click = Rc::clone(&action.on_click);
        let action_id = SharedString::from(format!("toast-action-{}", id.0));
        Button::new(action_id, action.label.clone()).on_click(move |_, window, cx| {
            Toasts::remove(id, cx);
            on_click(window, cx);
        })
    });
    card.flex()
        .flex_col()
        .items_start()
        .gap(theme.space.xs)
        .p(theme.space.md)
        .child(
            div()
                .text_size(theme.text.toast_title)
                .font_weight(FontWeight::BOLD)
                .child(title.to_owned()),
        )
        .when(!body.is_empty(), |card| card.child(body.to_owned()))
        .child(
            div()
                .flex()
                .items_center()
                .gap(theme.space.xs)
                .child(
                    Button::new(("toast-dismiss", id.0), "Dismiss")
                        .on_click(move |_, _, cx| Toasts::remove(id, cx)),
                )
                .children(action_button),
        )
}
