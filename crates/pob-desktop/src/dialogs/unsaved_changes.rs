//! Unsaved changes confirmation modal.

use gpui::{App, IntoElement, Window, div, prelude::*, px};
use rubigo::{Button, Modal};

use crate::rail::ToolId;

/// Callback invoked by an unsaved-changes modal action.
pub type ModalCallback = Box<dyn Fn(&mut Window, &mut App)>;

/// A tool document with unsaved changes shown in the unsaved-changes modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirtyDocument {
    /// Tool that owns the document.
    pub tool: ToolId,
    /// Saved name or path of the document, or `None` when unnamed.
    pub name: Option<String>,
}

impl DirtyDocument {
    /// Display name used in prompts (`"Untitled"` when unnamed).
    #[must_use]
    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or("Untitled")
    }
}

/// Callbacks for the unsaved-changes confirmation dialog.
pub struct UnsavedModalActions {
    /// Save every dirty document (opening `Save As` for unnamed ones) and proceed.
    pub on_save: ModalCallback,
    /// Discard all unsaved changes and proceed.
    pub on_discard: ModalCallback,
    /// Cancel the pending action and keep every document open.
    pub on_cancel: ModalCallback,
}

/// Formats the intro line and optional per-document list lines for the unsaved-changes prompt.
#[must_use]
pub fn unsaved_changes_lines(dirty: &[DirtyDocument]) -> (String, Vec<String>) {
    match dirty {
        [] => (
            "\"Untitled\" has unsaved changes. Do you want to save them?".to_owned(),
            Vec::new(),
        ),
        [single] => (
            format!(
                "\"{}\" has unsaved changes. Do you want to save them?",
                single.display_name()
            ),
            Vec::new(),
        ),
        many => {
            let items = many
                .iter()
                .map(|doc| format!("• {}: {}", doc.tool.label(), doc.display_name()))
                .collect();
            (
                "You have unsaved changes in these documents. Do you want to save them?".to_owned(),
                items,
            )
        }
    }
}

/// Renders the confirmation modal asking whether to save or discard unsaved changes.
#[must_use]
pub fn render_unsaved_changes_modal(
    dirty: &[DirtyDocument],
    busy: bool,
    actions: UnsavedModalActions,
) -> impl IntoElement {
    let (message, items) = unsaved_changes_lines(dirty);
    let on_cancel = std::rc::Rc::new(actions.on_cancel);
    let cancel_close = on_cancel.clone();
    let on_save = actions.on_save;
    let on_discard = actions.on_discard;

    Modal::new("unsaved-changes-modal", "Save changes")
        .w(px(460.))
        .on_close(move |window, cx| cancel_close(window, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(div().child(message))
                .when(!items.is_empty(), |col| {
                    col.child(
                        div()
                            .debug_selector(|| "unsaved-dirty-list".to_owned())
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .pl(px(8.))
                            .children(items.into_iter().map(|line| div().child(line))),
                    )
                }),
        )
        .footer(
            Button::new("unsaved-save", "Save")
                .primary()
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

#[cfg(test)]
mod tests {
    use super::{DirtyDocument, unsaved_changes_lines};
    use crate::rail::ToolId;

    #[test]
    fn single_dirty_document_keeps_single_sentence_prompt() {
        let dirty = [DirtyDocument {
            tool: ToolId::Builds,
            name: Some("Cyclone Slayer".to_owned()),
        }];
        let (message, items) = unsaved_changes_lines(&dirty);
        assert_eq!(
            message,
            "\"Cyclone Slayer\" has unsaved changes. Do you want to save them?"
        );
        assert_eq!(items, [] as [String; 0]);
    }

    #[test]
    fn unnamed_single_dirty_document_falls_back_to_untitled() {
        let dirty = [DirtyDocument {
            tool: ToolId::Builds,
            name: None,
        }];
        let (message, items) = unsaved_changes_lines(&dirty);
        assert_eq!(
            message,
            "\"Untitled\" has unsaved changes. Do you want to save them?"
        );
        assert_eq!(items, [] as [String; 0]);
    }

    #[test]
    fn multiple_dirty_documents_list_every_tool_document() {
        let dirty = [
            DirtyDocument {
                tool: ToolId::Builds,
                name: Some("Cyclone Slayer".to_owned()),
            },
            DirtyDocument {
                tool: ToolId::Atlas,
                name: None,
            },
        ];
        let (message, items) = unsaved_changes_lines(&dirty);
        assert_eq!(
            message,
            "You have unsaved changes in these documents. Do you want to save them?"
        );
        assert_eq!(items, ["• Builds: Cyclone Slayer", "• Atlas: Untitled"]);
    }
}
