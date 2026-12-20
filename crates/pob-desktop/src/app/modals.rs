//! Modal dialog rendering for [`DesktopApp`].

use gpui::{AnyElement, Context, Div, div, prelude::*};

use super::DesktopApp;
use crate::actions::ToggleAbout;
use crate::dialogs::about::render_about_modal;
use crate::dialogs::class_change::render_class_change_modal;
use crate::dialogs::unsaved_changes::{
    ModalCallback, UnsavedModalActions, render_unsaved_changes_modal,
};

impl DesktopApp {
    pub(super) fn handle_toggle_about(
        &mut self,
        _: &ToggleAbout,
        _: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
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

        if let Some(pending) = &self.pending_class_change {
            let reset_app = cx.entity().downgrade();
            let connect_app = cx.entity().downgrade();
            let cancel_app = cx.entity().downgrade();
            layer = layer.child(render_class_change_modal(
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
            ));
        }

        if let Some(dialog) = self.dialogs.render(|this: &mut Self| &mut this.dialogs, cx) {
            layer = layer.child(dialog);
        }
        if let Some(dialog) = self.import.read(cx).dialog(&self.import.downgrade(), cx) {
            layer = layer.child(dialog);
        }
        if let Some(dialog) = self.compare.read(cx).dialog() {
            layer = layer.child(dialog);
        }
        if let Some(dialog) = self
            .opened_link
            .read(cx)
            .dialog(&self.opened_link.downgrade(), cx)
        {
            layer = layer.child(dialog);
        }
        layer = layer.children(
            self.skills
                .read(cx)
                .render_dialogs(&self.skills.downgrade(), cx),
        );

        layer = layer
            .children(self.config.read(cx).render_dialogs(cx))
            .children(tab_dialogs);

        // The unsaved-changes prompt comes over the other dialogs, so that a window close or a
        // quit always asks. An error comes over all dialogs, as upstream draws its prompt last.
        layer
            .children(self.render_unsaved_prompt(cx))
            .children(self.render_crash_modal(cx))
    }

    /// The unsaved-changes prompt of the pending guard. Naming the build in `Saved builds` for its
    /// Save hides it until the save ends.
    fn render_unsaved_prompt(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if self.pending_guard.is_none() || self.dialogs.is_naming_for_guard() {
            return None;
        }
        let (build_name, busy) = {
            let session = self.session.read(cx);
            (
                session
                    .build()
                    .and_then(|b| b.session.active_build_name.clone()),
                session.is_busy(),
            )
        };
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
                build_name.as_deref(),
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
}
