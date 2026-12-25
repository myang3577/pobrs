//! `PoE` 2 node note editor modal ("Add note..." in the node menu) with `BuildPlanner` font and
//! color markup buttons.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Styled, Window, div,
    px,
};
use pob_session::edit::tree_choices::TreeChoice;
use rubigo::{Button, TextArea, Theme};

use super::{GenerationScoped, ModalContext, TargetSlot, cancel_modal_button, closeable_modal};
#[cfg(test)]
pub(crate) use crate::dialogs::planner_note::markup::wrap_selection;
use crate::dialogs::planner_note::markup::{render_color_markup_row, render_font_markup_row};

/// Open note modal target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NodeNoteTarget {
    pub(crate) node_id: u32,
    pub(crate) node_name: String,
    pub(crate) generation: u64,
}

impl GenerationScoped for NodeNoteTarget {
    fn generation(&self) -> u64 {
        self.generation
    }
}

/// State of the `PoE` 2 node note editor modal.
pub(crate) struct NodeNoteState {
    pub(crate) target: TargetSlot<NodeNoteTarget>,
    input: Entity<TextArea>,
}

impl NodeNoteState {
    /// Creates the note modal state and its text area.
    pub(crate) fn new<V: 'static>(window: &mut Window, cx: &mut Context<V>) -> Self {
        let input = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label("Node note")
                .mono()
                .rows(10)
        });
        Self {
            target: TargetSlot::default(),
            input,
        }
    }

    /// Opens the modal for `target`, prefilled with `existing_text`.
    pub(crate) fn open(&mut self, target: NodeNoteTarget, existing_text: &str, cx: &mut App) {
        self.input
            .update(cx, |field, cx| field.set_text(existing_text, cx));
        self.target.open(target);
    }

    #[cfg(test)]
    pub(crate) fn input(&self) -> &Entity<TextArea> {
        &self.input
    }

    /// Renders `Note: {node_name}` modal when open.
    pub(crate) fn render<V: 'static>(
        &self,
        modal: ModalContext<'_, '_, V, Self>,
    ) -> Option<AnyElement> {
        let target = self.target.get()?;
        let node_id = target.node_id;
        let title = format!("Note: {}", target.node_name);
        let theme = Theme::get(modal.cx);
        let access = modal.access;
        let close = |s: &mut Self| s.target.close();
        let save_entity = modal.cx.entity().downgrade();
        let save_input = self.input.clone();
        let save_session = modal.session.clone();

        Some(
            closeable_modal("node-note-modal", title, true, access, close, modal.cx)
                .w(px(640.))
                .child(
                    div()
                        .text_size(theme.text.small)
                        .text_color(theme.colors.text_muted)
                        .child(
                            "Shown in the in-game Build Planner. Leave blank to remove. Use the \
                             buttons to format selected text.",
                        ),
                )
                .child(render_font_markup_row("note-font", &self.input, theme))
                .child(render_color_markup_row("note-color", &self.input, theme))
                .child(self.input.clone())
                .footer(
                    Button::new("node-note-save", "Save")
                        .primary()
                        .tooltip("Leave blank to remove the note.")
                        .on_click(move |_, _, cx| {
                            let text = save_input.read(cx).text().to_string();
                            let _ = save_entity.update(cx, |view, cx| {
                                access(view).target.close();
                                cx.notify();
                            });
                            save_session.update(cx, |session, cx| {
                                session
                                    .make_tree_choice(TreeChoice::NodeNote { node_id, text }, cx);
                            });
                        }),
                )
                .footer(cancel_modal_button(
                    "node-note-cancel",
                    access,
                    close,
                    modal.cx,
                ))
                .into_any_element(),
        )
    }
}
