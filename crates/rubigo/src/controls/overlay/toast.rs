//! Toasts: short messages in a stack at the bottom right of the window that raised them. Each has a
//! button that hides it.

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, ElementId, FontWeight, Global, IntoElement, Role, SharedString,
    StyleRefinement, Window, WindowId, div, ease_out_quint, prelude::*, relative,
};

use crate::controls::{Button, ProgressBar};
use crate::{IconName, Theme};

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
    /// The progress of the running task that the toast shows, in percent.
    progress: Option<u8>,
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
        Self::push(window, message.into(), None, None, cx)
    }

    /// Shows a toast in `window` with an `action` button (such as `View`) that hides the toast
    /// when activated.
    pub fn add_with_action(
        window: WindowId,
        message: impl Into<SharedString>,
        action: ToastAction,
        cx: &mut App,
    ) -> ToastId {
        Self::push(window, message.into(), Some(action), None, cx)
    }

    /// Shows a toast in `window` with a bar of the progress of a running task, in percent.
    /// [`Self::set_progress`] changes it.
    pub fn add_with_progress(
        window: WindowId,
        message: impl Into<SharedString>,
        percent: u8,
        cx: &mut App,
    ) -> ToastId {
        Self::push(window, message.into(), None, Some(percent), cx)
    }

    /// Changes the message and the progress of the toast `id`. An ID that is not shown does
    /// nothing, so a toast that the user hid stays hidden.
    pub fn set_progress(id: ToastId, message: impl Into<SharedString>, percent: u8, cx: &mut App) {
        let message = message.into();
        let progress = Some(percent);
        let changes = |toast: &Toast| {
            toast.id == id && (toast.message != message || toast.progress != progress)
        };
        let Some(index) = cx.global::<Self>().shown.iter().position(changes) else {
            return;
        };
        cx.update_global(|toasts: &mut Self, _| {
            let toast = &mut toasts.shown[index];
            toast.message = message;
            toast.progress = progress;
        });
    }

    fn push(
        window: WindowId,
        message: SharedString,
        action: Option<ToastAction>,
        progress: Option<u8>,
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
                progress,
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

/// The shown [`Toasts`] of its window, at the bottom right of the parent, the oldest at the bottom.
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
            .map(|toast| toast_card(toast, theme))
            .collect();
        let mut stack = div()
            .id(self.id)
            .absolute()
            .right(theme.space.md)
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

fn toast_card(toast: &Toast, theme: &Theme) -> impl IntoElement + use<> {
    let id = toast.id;
    let action = toast.action.as_ref();
    let (title, body) = toast
        .message
        .split_once('\n')
        .unwrap_or((toast.message.as_ref(), ""));
    let card = div()
        .id(("toast", id.0))
        .debug_selector(move || format!("toast-{}", id.0))
        .role(Role::Status)
        .aria_label(SharedString::from(title.to_owned()))
        .bg(theme.colors.surface)
        .border(theme.border.width)
        .border_color(theme.colors.border_strong)
        .rounded(theme.border.panel_radius);

    let card = if body.is_empty() && toast.progress.is_none() {
        one_line_toast_card(card, id, title, action, theme)
    } else {
        standard_toast_card(card, id, title, body, action, theme).children(toast.progress.map(
            |percent| {
                div().w_full().py(theme.space.xs).child(ProgressBar::new(
                    ("toast-progress", id.0),
                    title.to_owned(),
                    percent,
                ))
            },
        ))
    };

    card.with_animation(
        ("toast-show", id.0),
        Animation::new(SHOW_DURATION).with_easing(ease_out_quint()),
        Styled::opacity,
    )
}

fn one_line_toast_card(
    card: gpui::Stateful<gpui::Div>,
    id: ToastId,
    title: &str,
    action: Option<&ToastAction>,
    theme: &Theme,
) -> gpui::Stateful<gpui::Div> {
    card.flex()
        .items_center()
        .gap(theme.space.xs)
        .px(theme.space.md)
        .py(theme.space.sm)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(theme.text.compact)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_owned()),
        )
        .children(action.map(|action| {
            action_button(id, action)
                .compact()
                .flex_none()
                .text_size(theme.text.compact)
                .text_color(theme.colors.accent)
        }))
        .child(dismiss_button(id))
}

/// The button that hides the toast `id`.
fn dismiss_button(id: ToastId) -> Button {
    Button::new(("toast-dismiss", id.0), "Dismiss")
        .icon_only(IconName::X)
        .compact()
        .flex_none()
        .on_click(move |_, _, cx| Toasts::remove(id, cx))
}

/// The button of `action`, which hides the toast.
fn action_button(id: ToastId, action: &ToastAction) -> Button {
    let on_click = Rc::clone(&action.on_click);
    Button::new(("toast-action", id.0), action.label.clone()).on_click(move |_, window, cx| {
        Toasts::remove(id, cx);
        on_click(window, cx);
    })
}

fn standard_toast_card(
    card: gpui::Stateful<gpui::Div>,
    id: ToastId,
    title: &str,
    body: &str,
    action: Option<&ToastAction>,
    theme: &Theme,
) -> gpui::Stateful<gpui::Div> {
    let heading = div()
        .flex()
        .w_full()
        .items_center()
        .gap(theme.space.xs)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_owned()),
        )
        .child(dismiss_button(id));
    card.flex()
        .flex_col()
        .items_start()
        .gap(theme.space.xs)
        .px(theme.space.md)
        .py(theme.space.sm)
        .child(heading)
        .child(
            div()
                .w_full()
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child(body.to_owned()),
        )
        .children(action.map(|action| {
            div()
                .mt(theme.space.xs)
                .child(action_button(id, action).primary().compact())
        }))
}
