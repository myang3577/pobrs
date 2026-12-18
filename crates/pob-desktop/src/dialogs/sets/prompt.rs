//! Naming and delete confirmation prompt modals for set managers.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement, Styled, Subscription, Window,
    div, px,
};
use rubigo::{Button, Modal, TextInput, Theme};

use super::list::render_inline_error;
use crate::dialogs::form_helpers::{InputCallbacks, clamped_name_input, labeled_field};

/// Pending set prompt displayed in place of the set manager modal.
pub(crate) enum SetPrompt<A> {
    Name {
        title: String,
        label: String,
        input: Entity<TextInput>,
        action: A,
        error: Option<String>,
        busy: bool,
        _subscription: Subscription,
    },
    Delete {
        title: String,
        question: String,
        detail: Option<String>,
        action: A,
        error: Option<String>,
        busy: bool,
    },
}

impl<A: Clone + 'static> SetPrompt<A> {
    /// Creates a naming prompt initialized to `initial_value`.
    pub(crate) fn name<V: 'static>(
        title: String,
        label: String,
        initial_value: String,
        action: A,
        callbacks: InputCallbacks<V>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let (input, subscription) = clamped_name_input(initial_value, callbacks, window, cx);
        Self::Name {
            title,
            label,
            input,
            action,
            error: None,
            busy: false,
            _subscription: subscription,
        }
    }

    /// Creates a delete confirmation prompt.
    pub(crate) const fn delete(
        title: String,
        question: String,
        detail: Option<String>,
        action: A,
    ) -> Self {
        Self::Delete {
            title,
            question,
            detail,
            action,
            error: None,
            busy: false,
        }
    }

    pub(crate) fn set_busy(&mut self, next: bool) {
        match self {
            Self::Name { busy, .. } | Self::Delete { busy, .. } => *busy = next,
        }
    }

    pub(crate) fn set_error(&mut self, message: Option<String>) {
        match self {
            Self::Name { error, .. } | Self::Delete { error, .. } => *error = message,
        }
    }

    pub(crate) const fn is_busy(&self) -> bool {
        match self {
            Self::Name { busy, .. } | Self::Delete { busy, .. } => *busy,
        }
    }

    pub(crate) fn trimmed_name(&self, cx: &App) -> Option<String> {
        match self {
            Self::Name { input, .. } => {
                let trimmed = input.read(cx).text().trim().to_owned();
                (!trimmed.is_empty()).then_some(trimmed)
            }
            Self::Delete { .. } => None,
        }
    }

    pub(crate) fn action(&self) -> A {
        match self {
            Self::Name { action, .. } | Self::Delete { action, .. } => action.clone(),
        }
    }

    pub(crate) fn input_entity(&self) -> Option<Entity<TextInput>> {
        match self {
            Self::Name { input, .. } => Some(input.clone()),
            Self::Delete { .. } => None,
        }
    }

    /// Renders this prompt as a modal dialog.
    pub(crate) fn render(
        &self,
        id: &'static str,
        on_submit: impl Fn(&mut Window, &mut App) + 'static,
        on_cancel: impl Fn(&mut Window, &mut App) + 'static,
        cx: &App,
    ) -> AnyElement {
        let on_cancel = Rc::new(on_cancel);
        let close_cancel = Rc::clone(&on_cancel);
        let (title, error, busy, submit_id, submit_label, submit_disabled) = match self {
            Self::Name {
                title,
                input,
                error,
                busy,
                ..
            } => {
                let empty = input.read(cx).text().trim().is_empty();
                (
                    title.clone(),
                    error.as_deref(),
                    *busy,
                    "set-prompt-save",
                    "Save",
                    *busy || empty,
                )
            }
            Self::Delete {
                title, error, busy, ..
            } => (
                title.clone(),
                error.as_deref(),
                *busy,
                "set-prompt-delete",
                "Delete",
                *busy,
            ),
        };

        let mut modal = Modal::new(id, title)
            .close_button(false)
            .w(px(460.))
            .on_close(move |window, cx| close_cancel(window, cx));

        modal = match self {
            Self::Name { label, input, .. } => {
                modal.child(labeled_field(label.clone(), input.clone(), cx))
            }
            Self::Delete {
                question, detail, ..
            } => {
                let theme = Theme::get(cx);
                let mut m = modal.child(div().child(question.clone()));
                if let Some(text) = detail {
                    m = m.child(
                        div()
                            .text_size(theme.text.compact)
                            .text_color(theme.colors.text_muted)
                            .child(text.clone()),
                    );
                }
                m
            }
        };

        if let Some(err) = error {
            modal = modal.child(render_inline_error(err, cx));
        }

        modal
            .footer(
                Button::new(submit_id, submit_label)
                    .disabled(submit_disabled)
                    .on_click(move |_, window, cx| on_submit(window, cx)),
            )
            .footer(
                Button::new("set-prompt-cancel", "Cancel")
                    .disabled(busy)
                    .on_click(move |_, window, cx| on_cancel(window, cx)),
            )
            .into_any_element()
    }
}
