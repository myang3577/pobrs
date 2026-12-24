//! The dialog that names a socket group.

use gpui::{
    Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled, Window, div,
};
use gpui::{Focusable, Subscription};
use pob_build::{PatchField, SkillGroupUpdate};
use rubigo::{Button, TextInput, Theme};

use super::{DialogClosed, close};
use crate::dialogs::form_helpers::{
    InputCallbacks, dialog_modal_no_close, dialog_text_input, labeled_field,
};
use crate::session::SessionController;
use crate::tabs::skills::detail::GroupIdentity;

const NAME_MAX_CHARS: usize = 50;

pub(super) struct RenameDialog {
    session: Entity<SessionController>,
    group: GroupIdentity,
    original: String,
    input: Entity<TextInput>,
    _subscription: Subscription,
}

impl EventEmitter<DialogClosed> for RenameDialog {}

impl RenameDialog {
    pub(super) fn new(
        session: Entity<SessionController>,
        group: GroupIdentity,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let original = group
            .read(session.read(cx))
            .and_then(|group| group.label.clone())
            .unwrap_or_default();
        let callbacks = InputCallbacks::new(
            |dialog: &mut Self, _, cx| dialog.save(cx),
            |dialog, _, cx| close(dialog, cx),
        );
        let (input, subscription) = dialog_text_input(
            original.clone(),
            Some(NAME_MAX_CHARS),
            false,
            callbacks,
            window,
            cx,
        );
        Self {
            session,
            group,
            original,
            input,
            _subscription: subscription,
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let name = self.input.read(cx).text().trim().to_owned();
        if name != self.original && self.group.is_current_in(self.session.read(cx)) {
            let patch = SkillGroupUpdate {
                label: if name.is_empty() {
                    PatchField::Clear
                } else {
                    PatchField::Set(name)
                },
                ..SkillGroupUpdate::default()
            };
            let index = self.group.group_index;
            self.session.update(cx, |session, cx| {
                session.update_skill_group(index, patch, cx);
            });
        }
        close(self, cx);
    }
}

impl Render for RenameDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        dialog_modal_no_close("skills-rename-dialog", "Rename skill", 420., close, cx)
            .initial_focus(self.input.focus_handle(cx))
            .child(labeled_field("Name", self.input.clone(), cx))
            .child(
                div()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child("Without a name, the list shows the names of the gems."),
            )
            .footer(
                Button::new("skills-rename-save", "Save")
                    .primary()
                    .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
            )
            .footer(
                Button::new("skills-rename-cancel", "Cancel")
                    .on_click(cx.listener(|this, _, _, cx| close(this, cx))),
            )
    }
}
