//! Confirmation and notice modals for deleting socket groups.

use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, prelude::*};
use rubigo::{Button, Modal, Theme};

/// Which socket-group delete dialog is currently open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ConfirmModalKind {
    /// Item-granted group cannot be deleted.
    CannotDeleteGranted,
    /// Confirm deleting a single non-empty group.
    DeleteGroup { index: usize, label: String },
    /// Confirm deleting all socket groups in the active skill set.
    DeleteAll,
}

/// Renders the active socket-group confirmation or notice modal.
pub(super) fn render_confirm_modal(
    kind: &ConfirmModalKind,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
    on_close: impl Fn(&mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> AnyElement {
    let theme = Theme::get(cx);
    let close_x = on_close.clone();
    let close_btn = on_close;

    match kind {
        ConfirmModalKind::CannotDeleteGranted => Modal::new(
            "skills-cannot-delete-modal",
            "Delete Socket Group",
        )
        .on_close(move |window, cx| close_x(window, cx))
        .child(
            div()
                .text_size(theme.text.size)
                .text_color(theme.colors.text)
                .child("This socket group cannot be deleted as it is created by an equipped item."),
        )
        .footer(
            Button::new("skills-cannot-delete-ok", "OK")
                .primary()
                .on_click(move |_, window, cx| close_btn(window, cx)),
        )
        .into_any_element(),

        ConfirmModalKind::DeleteGroup { label, .. } => {
            Modal::new("skills-delete-group-modal", "Delete Socket Group")
                .on_close(move |window, cx| close_x(window, cx))
                .child(
                    div()
                        .text_size(theme.text.size)
                        .text_color(theme.colors.text)
                        .child(format!("Are you sure you want to delete '{label}'?")),
                )
                .footer(
                    div()
                        .debug_selector(|| "skills-confirm-delete-btn".to_owned())
                        .child(
                            Button::new("skills-delete-group-confirm", "Delete")
                                .danger()
                                .on_click(move |_, window, cx| on_confirm(window, cx)),
                        ),
                )
                .footer(
                    Button::new("skills-delete-group-cancel", "Cancel")
                        .on_click(move |_, window, cx| close_btn(window, cx)),
                )
                .into_any_element()
        }

        ConfirmModalKind::DeleteAll => Modal::new("skills-delete-all-modal", "Delete All")
            .on_close(move |window, cx| close_x(window, cx))
            .child(
                div()
                    .text_size(theme.text.size)
                    .text_color(theme.colors.text)
                    .child("Are you sure you want to delete all socket groups in this build?"),
            )
            .footer(
                div()
                    .debug_selector(|| "skills-confirm-delete-all-btn".to_owned())
                    .child(
                        Button::new("skills-delete-all-confirm", "Delete")
                            .danger()
                            .on_click(move |_, window, cx| on_confirm(window, cx)),
                    ),
            )
            .footer(
                Button::new("skills-delete-all-cancel", "Cancel")
                    .on_click(move |_, window, cx| close_btn(window, cx)),
            )
            .into_any_element(),
    }
}
