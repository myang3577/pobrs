//! Modal dialog for managing Config Sets or Skill Sets (`Manage Config Sets`, `Manage Skill Sets`).

use gpui::{
    App, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, SharedString,
    Subscription, Window,
};
use pob_build::SetKind;

use super::core::BuildSetCore;
use super::prompt::SetPrompt;
use super::{SetMeta, default_set_rows};
use crate::dialogs::form_helpers::{dialog_modal_no_close, done_button};
use crate::session::SessionController;

/// Events emitted by set manager modals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetManagerEvent {
    /// User closed the manager modal (`Done` or `Escape`).
    Close,
}

/// Modal dialog for managing Config Sets or Skill Sets.
pub struct SetManagerModal {
    core: BuildSetCore,
    _subscription: Subscription,
}

impl EventEmitter<SetManagerEvent> for SetManagerModal {}

impl SetManagerModal {
    /// Creates a set manager modal for `kind` bound to `session`.
    pub fn new(session: Entity<SessionController>, kind: SetKind, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&session, |this, _, cx| {
            this.core.sync_selection(cx);
            cx.notify();
        });
        let core = BuildSetCore::new(session, kind, cx);
        Self {
            core,
            _subscription: subscription,
        }
    }

    /// Currently selected set ID, if any.
    #[must_use]
    pub const fn selected_id(&self) -> Option<u32> {
        self.core.selected_id
    }

    /// Whether a naming or delete prompt is currently active.
    #[must_use]
    pub const fn has_prompt(&self) -> bool {
        self.core.prompt.is_some()
    }

    /// Selects a set row programmatically.
    pub fn select(&mut self, id: Option<u32>, cx: &mut Context<Self>) {
        self.core.selected_id = id;
        cx.notify();
    }

    /// Opens the New prompt programmatically.
    pub fn open_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.core
            .open_new(|this: &mut Self| &mut this.core, window, cx);
    }

    /// Opens the Copy prompt for the selected set programmatically.
    pub fn open_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.core
            .open_copy(|this: &mut Self| &mut this.core, window, cx);
    }

    /// Opens the Rename prompt for the selected set programmatically.
    pub fn open_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.core
            .open_rename(|this: &mut Self| &mut this.core, window, cx);
    }

    /// Opens the Delete confirmation prompt for the selected set programmatically.
    pub fn open_delete(&mut self, cx: &mut Context<Self>) {
        self.core.open_delete(cx);
    }

    /// Submits the currently active naming or delete prompt.
    pub fn submit_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.core
            .submit_prompt(|this: &mut Self| &mut this.core, window, cx);
    }

    /// Cancels the currently active prompt.
    pub fn cancel_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.core.cancel_prompt(window, cx);
    }

    /// Reorders a set from `dragged_id` onto `target_id`.
    pub fn move_row(&mut self, dragged_id: u32, target_id: Option<u32>, cx: &mut Context<Self>) {
        self.core
            .reorder_build(dragged_id, target_id, |this: &mut Self| &mut this.core, cx);
    }

    /// Sets the active naming prompt's text value.
    pub fn set_prompt_name(&self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.core.set_prompt_name(value, cx);
    }

    /// Current text of the active naming prompt, if any.
    #[must_use]
    pub fn prompt_name(&self, cx: &App) -> Option<String> {
        self.core
            .prompt
            .as_ref()
            .and_then(SetPrompt::input_entity)
            .map(|input| input.read(cx).text().to_string())
    }
}

impl Render for SetManagerModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(prompt) =
            self.core
                .render_prompt("set-manager-prompt", |this: &mut Self| &mut this.core, cx)
        {
            return prompt;
        }
        let rows = self
            .core
            .session
            .read(cx)
            .build()
            .map_or_else(Vec::new, |build| default_set_rows(build, self.core.kind));
        let meta = SetMeta::of(self.core.kind);
        let pane = self.core.render_pane(
            "build-set",
            &rows,
            |this: &mut Self| &mut this.core,
            None,
            window,
            cx,
        );
        let emit_close = |_: &mut Self, cx: &mut Context<Self>| cx.emit(SetManagerEvent::Close);

        dialog_modal_no_close(
            "set-manager-modal",
            meta.modal_title(),
            720.,
            emit_close,
            cx,
        )
        .child(pane)
        .footer(done_button("set-manager-done", emit_close, cx))
        .into_any_element()
    }
}
