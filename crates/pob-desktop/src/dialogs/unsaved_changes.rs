//! Unsaved changes confirmation modal.

use gpui::{App, IntoElement, Window, div, prelude::*, px};
use rubigo::{Button, Modal};

/// Callback invoked by an unsaved-changes modal action.
pub type ModalCallback = Box<dyn Fn(&mut Window, &mut App)>;

/// Callbacks for the unsaved-changes confirmation dialog.
pub struct UnsavedModalActions {
    /// Save the active build (opening `Saved builds` when unnamed) and proceed.
    pub on_save: ModalCallback,
    /// Discard unsaved changes and proceed.
    pub on_discard: ModalCallback,
    /// Cancel the pending action and keep the build open.
    pub on_cancel: ModalCallback,
}

/// Renders the confirmation modal asking whether to save or discard unsaved changes.
#[must_use]
pub fn render_unsaved_changes_modal(
    active_build_name: Option<&str>,
    busy: bool,
    actions: UnsavedModalActions,
) -> impl IntoElement {
    let label = active_build_name.unwrap_or("Untitled");
    let message = format!("\"{label}\" has unsaved changes. Do you want to save them?");
    let on_cancel = std::rc::Rc::new(actions.on_cancel);
    let cancel_close = on_cancel.clone();
    let on_save = actions.on_save;
    let on_discard = actions.on_discard;

    Modal::new("unsaved-changes-modal", "Save changes")
        .w(px(460.))
        .on_close(move |window, cx| cancel_close(window, cx))
        .child(div().child(message))
        .footer(
            Button::new("unsaved-save", "Save")
                .disabled(busy)
                .on_click(move |_, window, cx| on_save(window, cx)),
        )
        .footer(
            Button::new("unsaved-discard", "Don't Save")
                .danger()
                .disabled(busy)
                .on_click(move |_, window, cx| on_discard(window, cx)),
        )
        .footer(
            Button::new("unsaved-cancel", "Cancel")
                .on_click(move |_, window, cx| on_cancel(window, cx)),
        )
}
