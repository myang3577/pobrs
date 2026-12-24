//! Confirmation and notice modals for deleting socket groups.

use gpui::{
    AnyElement, App, IntoElement, ParentElement, SharedString, Styled, Window, div, prelude::*,
};
use rubigo::{Button, Modal, Theme};

/// Which socket-group delete dialog is currently open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::tabs::skills) enum ConfirmModalKind {
    /// Item-granted group cannot be deleted.
    CannotDeleteGranted,
    /// Confirm deleting a single non-empty group.
    DeleteGroup { index: usize, label: String },
    /// Confirm deleting all socket groups in the active skill set.
    DeleteAll,
}

/// Renders the active socket-group confirmation or notice modal.
pub(in crate::tabs::skills) fn render_confirm_modal(
    kind: &ConfirmModalKind,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
    on_close: impl Fn(&mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> AnyElement {
    let theme = Theme::get(cx);
    let text = |text: SharedString| {
        div()
            .text_size(theme.text.size)
            .text_color(theme.colors.text)
            .child(text)
    };
    let close_button = |id: &'static str, label: &'static str| {
        let on_close = on_close.clone();
        Button::new(id, label).on_click(move |_, window, cx| on_close(window, cx))
    };
    let delete_button = |id: &'static str, selector: &'static str| {
        div().debug_selector(move || selector.to_owned()).child(
            Button::new(id, "Delete")
                .danger()
                .on_click(move |_, window, cx| on_confirm(window, cx)),
        )
    };
    let modal = match kind {
        ConfirmModalKind::CannotDeleteGranted => {
            Modal::new("skills-cannot-delete-modal", "Delete Socket Group")
                .child(text(
                    "This socket group cannot be deleted as it is created by an equipped item."
                        .into(),
                ))
                .footer(close_button("skills-cannot-delete-ok", "OK").primary())
        }
        ConfirmModalKind::DeleteGroup { label, .. } => {
            Modal::new("skills-delete-group-modal", "Delete Socket Group")
                .child(text(
                    format!("Are you sure you want to delete '{label}'?").into(),
                ))
                .footer(delete_button(
                    "skills-delete-group-confirm",
                    "skills-confirm-delete-btn",
                ))
                .footer(close_button("skills-delete-group-cancel", "Cancel"))
        }
        ConfirmModalKind::DeleteAll => Modal::new("skills-delete-all-modal", "Delete All")
            .child(text(
                "Are you sure you want to delete all socket groups in this build?".into(),
            ))
            .footer(delete_button(
                "skills-delete-all-confirm",
                "skills-confirm-delete-all-btn",
            ))
            .footer(close_button("skills-delete-all-cancel", "Cancel")),
    };
    modal.on_close(on_close).into_any_element()
}
