//! Unsaved changes confirmation modal.

use gpui::{App, IntoElement, Window, div, prelude::*, px};
use pob_core::Game;
use rubigo::{Button, Modal};

use crate::header::game_metadata::game_label;
use crate::rail::ToolId;

/// Callback invoked by an unsaved-changes modal action.
pub type ModalCallback = Box<dyn Fn(&mut Window, &mut App)>;

/// An open document with unsaved changes shown in the unsaved-changes modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirtyDocument {
    /// Game of the document.
    pub game: Game,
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

    /// The game and the kind of the document, for example `PoE 1 atlas tree`.
    #[must_use]
    pub fn kind(&self) -> String {
        let noun = match self.tool {
            ToolId::Builds => "build",
            ToolId::Atlas => "atlas tree",
            ToolId::Crafting => "item",
        };
        format!("{} {noun}", game_label(self.game))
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
                "The {} \"{}\" has unsaved changes. Do you want to save them?",
                single.kind(),
                single.display_name()
            ),
            Vec::new(),
        ),
        many => {
            let items = many
                .iter()
                .map(|doc| format!("• {}: {}", doc.kind(), doc.display_name()))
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
    use pob_core::Game;

    use super::{DirtyDocument, unsaved_changes_lines};
    use crate::rail::ToolId;

    #[test]
    fn a_single_dirty_document_is_named_in_one_sentence() {
        let mut document = DirtyDocument {
            game: Game::Poe1,
            tool: ToolId::Builds,
            name: Some("Cyclone Slayer".to_owned()),
        };
        assert_eq!(
            unsaved_changes_lines(std::slice::from_ref(&document)),
            (
                "The PoE 1 build \"Cyclone Slayer\" has unsaved changes. Do you want to save them?"
                    .to_owned(),
                Vec::new()
            )
        );

        document.name = None;
        assert_eq!(
            unsaved_changes_lines(&[document]),
            (
                "The PoE 1 build \"Untitled\" has unsaved changes. Do you want to save them?"
                    .to_owned(),
                Vec::new()
            )
        );
    }

    #[test]
    fn multiple_dirty_documents_list_the_game_and_name_of_each() {
        let dirty = [
            DirtyDocument {
                game: Game::Poe1,
                tool: ToolId::Builds,
                name: Some("Cyclone Slayer".to_owned()),
            },
            DirtyDocument {
                game: Game::Poe2,
                tool: ToolId::Atlas,
                name: None,
            },
        ];
        let (message, items) = unsaved_changes_lines(&dirty);
        assert_eq!(
            message,
            "You have unsaved changes in these documents. Do you want to save them?"
        );
        assert_eq!(
            items,
            [
                "• PoE 1 build: Cyclone Slayer",
                "• PoE 2 atlas tree: Untitled"
            ]
        );
    }
}
