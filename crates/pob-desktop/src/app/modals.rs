//! Modal dialog rendering for [`DesktopApp`].

use gpui::{AnyElement, Context, Div, IntoElement, Subscription, div, prelude::*};

use super::DesktopApp;
use super::rail::UpdateButton;
use crate::actions::ToggleAbout;
use crate::dialogs::about::render_about_modal;
use crate::dialogs::class_change::render_class_change_modal;
use crate::dialogs::game_version::render_game_version_modal;
use crate::dialogs::unsaved_changes::{
    ModalCallback, UnsavedModalActions, render_unsaved_changes_modal,
};
use crate::windows::updates::AppUpdates;

impl DesktopApp {
    /// Draws the update button of the game rail and the About dialog again when the updates change.
    /// A download changes them many times, so the window draws again only for a change that shows.
    pub(super) fn observe_updates(cx: &mut Context<Self>) -> Subscription {
        cx.observe_global::<AppUpdates>(|this: &mut Self, cx| {
            let button = UpdateButton::current(cx);
            let button_changed = button != this.update_button;
            this.update_button = button;
            if this.about_open || button_changed {
                cx.notify();
            }
        })
    }

    pub(super) fn handle_toggle_about(
        &mut self,
        _: &ToggleAbout,
        _: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_about(cx);
    }

    /// Opens or closes the About dialog. It does not open over another dialog.
    pub fn toggle_about(&mut self, cx: &mut Context<Self>) {
        if self.about_open {
            self.about_open = false;
            cx.notify();
        } else if !self.has_open_modal(cx) {
            self.about_open = true;
            cx.notify();
        }
    }

    /// The modal layer with the shell dialogs and the dialogs `tab_dialogs` of the tabs. It covers
    /// the whole window, so a dialog backdrop blocks every control.
    pub(super) fn render_modals(&self, tab_dialogs: Vec<AnyElement>, cx: &Context<Self>) -> Div {
        let mut layer = div().absolute().inset_0();
        if self.about_open {
            let version = self
                .session
                .read(cx)
                .status()
                .map(|s| s.app_version.clone());
            let app = cx.entity().downgrade();
            layer = layer.child(render_about_modal(
                version.as_deref(),
                move |_, cx| {
                    let _ = app.update(cx, |this, cx| {
                        this.about_open = false;
                        cx.notify();
                    });
                },
                cx,
            ));
        }

        layer = layer.children(self.render_class_change(cx));

        if let Some(dialog) = self.dialogs.render(|this: &mut Self| &mut this.dialogs, cx) {
            layer = layer.child(dialog);
        }
        let share = self.header.read(cx).share();
        layer = layer
            .children(share.read(cx).dialogs(&share.downgrade(), cx))
            .children(self.import_dialog(cx));
        if let Some(dialog) = self.compare.read(cx).dialog() {
            layer = layer.child(dialog);
        }
        layer = layer.children(
            self.skills
                .read(cx)
                .render_dialogs(&self.skills.downgrade(), cx),
        );

        layer = layer
            .children(self.config.read(cx).render_dialogs(cx))
            .children(self.craft.read(cx).render_dialog(cx))
            .children(tab_dialogs);

        // The Builds home page closes before a guarded open, so the prompt shows over the build.
        // The unsaved-changes prompt comes over the other dialogs, so that a window close or a
        // quit always asks. An error comes over all dialogs, as upstream draws its prompt last.
        layer
            .children(self.render_conversion_prompt(cx))
            .children(self.render_unsaved_prompt(cx))
            .children(self.render_crash_modal(cx))
    }

    /// The unsaved-changes prompt of the pending guard. Naming a document in `Save As` for its
    /// Save hides it until the save ends.
    fn render_unsaved_prompt(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if self.pending_guard.is_none() || self.dialogs.is_naming_for_guard() {
            return None;
        }
        let dirty = self.pending_guard_dirty_documents(cx);
        let busy = self.session.read(cx).is_busy();
        let app_save = cx.entity().downgrade();
        let app_discard = cx.entity().downgrade();
        let app_cancel = cx.entity().downgrade();
        let on_save: ModalCallback = Box::new(move |window, cx| {
            let _ = app_save.update(cx, |this, cx| {
                this.save_and_complete_guard(window, cx);
            });
        });
        Some(
            render_unsaved_changes_modal(
                &dirty,
                busy,
                UnsavedModalActions {
                    on_save,
                    on_discard: Box::new(move |window, cx| {
                        let _ = app_discard.update(cx, |this, cx| {
                            this.discard_pending_guard(window, cx);
                        });
                    }),
                    on_cancel: Box::new(move |_, cx| {
                        let _ = app_cancel.update(cx, Self::cancel_pending_guard);
                    }),
                },
            )
            .into_any_element(),
        )
    }

    /// The game version prompt of a build open that waits for the user.
    fn render_conversion_prompt(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let convert_to = self.session.read(cx).conversion_prompt()?;
        let convert_session = self.session.downgrade();
        let cancel_session = self.session.downgrade();
        Some(render_game_version_modal(
            convert_to,
            move |_, cx| {
                let _ = convert_session.update(cx, |session, cx| {
                    session.answer_conversion(true, cx);
                });
            },
            move |_, cx| {
                let _ = cancel_session.update(cx, |session, cx| {
                    session.answer_conversion(false, cx);
                });
            },
        ))
    }

    /// The class change question of the tree, while it waits for the user.
    fn render_class_change(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let pending = self.pending_class_change.as_ref()?;
        let reset_app = cx.entity().downgrade();
        let connect_app = cx.entity().downgrade();
        let cancel_app = cx.entity().downgrade();
        Some(render_class_change_modal(
            &pending.class_name,
            move |_, cx| {
                let _ = reset_app.update(cx, |this, cx| this.confirm_class_change(false, cx));
            },
            move |_, cx| {
                let _ = connect_app.update(cx, |this, cx| this.confirm_class_change(true, cx));
            },
            move |_, cx| {
                let _ = cancel_app.update(cx, |this, cx| {
                    this.pending_class_change = None;
                    cx.notify();
                });
            },
        ))
    }
}
