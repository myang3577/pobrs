//! Reset Tree / Remove All Tattoos toolbar button and confirmation dialog.

use gpui::{AnyElement, Context, Entity, IntoElement, ParentElement, Styled, div};
use pob_core::Game;
use pob_session::edit::tree_choices::TreeChoice;
use rubigo::{Button, Modal, Theme};

use crate::session::SessionController;

/// State of the Reset Tree confirmation dialog, dismissed when switching builds or specs.
#[derive(Debug, Default)]
pub(crate) struct ResetTreeState {
    scope: (u64, u32),
    open: bool,
}

impl ResetTreeState {
    /// Whether the confirmation modal is open.
    #[must_use]
    pub(crate) const fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the confirmation modal.
    pub(crate) const fn open(&mut self) {
        self.open = true;
    }

    /// Dismisses an open confirmation modal if the build generation or active spec changed.
    pub(crate) fn sync_scope(&mut self, generation: u64, active_spec: u32) {
        let next = (generation, active_spec);
        if self.scope != next {
            self.scope = next;
            self.open = false;
        }
    }

    /// Renders the toolbar trigger button.
    pub(crate) fn render_button<V: 'static>(
        game: Game,
        access: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        let label = match game {
            Game::Poe1 => "Reset Tree/Tattoos",
            Game::Poe2 => "Reset Tree",
        };
        let entity = cx.entity().downgrade();
        Button::new("tree-reset-button", label)
            .compact()
            .text_size(theme.text.compact)
            .on_click(move |_, _, cx| {
                let _ = entity.update(cx, |view, cx| {
                    access(view).open();
                    cx.notify();
                });
            })
    }

    /// Renders the confirmation modal when open.
    pub(crate) fn render_modal<V: 'static>(
        &self,
        game: Game,
        session: Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) -> Option<AnyElement> {
        if !self.open {
            return None;
        }
        let (title, warning, confirm_label) = match game {
            Game::Poe1 => (
                "Reset Tree/Tattoos",
                "Warning: resetting your passive tree or removing all tattoos cannot be undone.",
                "Reset Tree",
            ),
            Game::Poe2 => (
                "Reset Tree",
                "Warning: resetting your passive tree cannot be undone.",
                "Reset",
            ),
        };
        let close_entity = cx.entity().downgrade();
        let cancel_entity = cx.entity().downgrade();
        let reset_entity = cx.entity().downgrade();
        let reset_session = session.clone();

        let mut modal = Modal::new("reset-tree-modal", title)
            .close_button(false)
            .on_close(move |_, cx| {
                let _ = close_entity.update(cx, |view, cx| {
                    access(view).open = false;
                    cx.notify();
                });
            })
            .child(div().child(warning))
            .footer(
                Button::new("reset-tree-confirm", confirm_label).on_click(move |_, _, cx| {
                    reset_session.update(cx, |session, cx| {
                        session.run_edit(pob_session::BuildSession::reset_tree, cx);
                    });
                    let _ = reset_entity.update(cx, |view, cx| {
                        access(view).open = false;
                        cx.notify();
                    });
                }),
            );

        if game == Game::Poe1 {
            let tattoo_entity = cx.entity().downgrade();
            modal = modal.footer(
                Button::new("reset-remove-tattoos", "Remove All Tattoos").on_click(
                    move |_, _, cx| {
                        session.update(cx, |session, cx| {
                            session.make_tree_choice(TreeChoice::RemoveAllTattoos, cx);
                        });
                        let _ = tattoo_entity.update(cx, |view, cx| {
                            access(view).open = false;
                            cx.notify();
                        });
                    },
                ),
            );
        }

        modal = modal.footer(Button::new("reset-tree-cancel", "Cancel").on_click(
            move |_, _, cx| {
                let _ = cancel_entity.update(cx, |view, cx| {
                    access(view).open = false;
                    cx.notify();
                });
            },
        ));
        Some(modal.into_any_element())
    }
}
