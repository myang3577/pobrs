//! `Manage Passive Trees` modal with rich spec rows and URL import/export triggers.

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render,
    SharedString, Subscription, Task, Window,
};
use pob_build::{SetKind, TreeSpecRow};
use pob_core::Game;
use rubigo::Button;

use super::core::BuildSetCore;
use super::manager::SetManagerEvent;
use super::tree_url::{ExportTreeDialog, ImportTreeDialog, TreeUrlEvent};
use super::{SetListRow, SetMeta};
use crate::dialogs::form_helpers::{dialog_modal_no_close, done_button};
use crate::session::SessionController;
use crate::widgets::sets::set_title;

/// Formats one passive tree spec row for `Manage Passive Trees`.
#[must_use]
pub fn format_spec_row(row: &TreeSpecRow) -> String {
    let class_label = row.ascendancy_name.as_deref().unwrap_or(&row.class_name);
    let prefix = if row.version_is_latest {
        String::new()
    } else {
        format!("[{}] ", row.version)
    };
    format!(
        "{prefix}{} ({class_label}, {} points)",
        set_title(&row.title),
        row.points_used
    )
}

enum TreeUrlDialog {
    Import {
        dialog: Entity<ImportTreeDialog>,
        _sub: Subscription,
    },
    Export {
        dialog: Entity<ExportTreeDialog>,
        _sub: Subscription,
    },
}

/// Modal dialog for `Manage Passive Trees`, with spec summaries and `Import Tree` / `Export Tree`.
pub struct TreeSpecManagerModal {
    core: BuildSetCore,
    rows: Vec<TreeSpecRow>,
    rows_key: (u64, u64),
    allow_url_tools: bool,
    url_dialog: Option<TreeUrlDialog>,
    rows_task: Option<Task<()>>,
    _subscription: Subscription,
}

impl EventEmitter<SetManagerEvent> for TreeSpecManagerModal {}

impl TreeSpecManagerModal {
    /// Creates `Manage Passive Trees`.
    pub fn new(
        session: Entity<SessionController>,
        allow_url_tools: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscription = cx.observe(&session, |this, _, cx| {
            this.core.sync_selection(cx);
            this.refresh_rows_if_needed(cx);
            cx.notify();
        });
        let core = BuildSetCore::new(session, SetKind::TreeSpec, cx);
        let mut modal = Self {
            core,
            rows: Vec::new(),
            rows_key: (0, 0),
            allow_url_tools,
            url_dialog: None,
            rows_task: None,
            _subscription: subscription,
        };
        modal.refresh_rows_if_needed(cx);
        modal
    }

    /// Currently loaded [`TreeSpecRow`] summaries.
    #[must_use]
    pub fn spec_rows(&self) -> &[TreeSpecRow] {
        &self.rows
    }

    /// Currently selected spec ID.
    #[must_use]
    pub const fn selected_id(&self) -> Option<u32> {
        self.core.selected_id
    }

    /// Selects a spec row programmatically.
    pub fn select(&mut self, id: Option<u32>, cx: &mut Context<Self>) {
        self.core.selected_id = id;
        cx.notify();
    }

    /// Opens `Import Tree` dialog programmatically.
    pub fn open_import_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_url_dialog(true, window, cx);
    }

    /// Opens `Export Tree` dialog programmatically.
    pub fn open_export_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_url_dialog(false, window, cx);
    }

    fn open_url_dialog(&mut self, import: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.url_tools_enabled(cx) {
            return;
        }
        let session = self.core.session.clone();
        self.url_dialog = Some(if import {
            let dialog = cx.new(|cx| ImportTreeDialog::new(session, window, cx));
            let sub = Self::subscribe_url_close(&dialog, cx);
            TreeUrlDialog::Import { dialog, _sub: sub }
        } else {
            let dialog = cx.new(|cx| ExportTreeDialog::new(session, window, cx));
            let sub = Self::subscribe_url_close(&dialog, cx);
            TreeUrlDialog::Export { dialog, _sub: sub }
        });
        cx.notify();
    }

    fn subscribe_url_close<T: EventEmitter<TreeUrlEvent> + 'static>(
        dialog: &Entity<T>,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe(dialog, |this, _, _: &TreeUrlEvent, cx| {
            this.url_dialog = None;
            cx.notify();
        })
    }

    /// Opens the New Tree prompt programmatically.
    pub fn open_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.core
            .open_new(|this: &mut Self| &mut this.core, window, cx);
    }

    /// Opens the Copy Tree prompt programmatically.
    pub fn open_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.core
            .open_copy(|this: &mut Self| &mut this.core, window, cx);
    }

    /// Opens the Rename Tree prompt programmatically.
    pub fn open_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.core
            .open_rename(|this: &mut Self| &mut this.core, window, cx);
    }

    /// Opens the Delete Tree confirmation prompt programmatically.
    pub fn open_delete(&mut self, cx: &mut Context<Self>) {
        self.core.open_delete(cx);
    }

    /// Submits the active naming or delete prompt.
    pub fn submit_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.core
            .submit_prompt(|this: &mut Self| &mut this.core, window, cx);
    }

    /// Sets the active naming prompt's text value.
    pub fn set_prompt_name(&self, value: impl Into<SharedString>, cx: &mut App) {
        self.core.set_prompt_name(value, cx);
    }

    /// Active `Import Tree` dialog entity when open.
    #[must_use]
    pub fn import_dialog(&self) -> Option<Entity<ImportTreeDialog>> {
        match &self.url_dialog {
            Some(TreeUrlDialog::Import { dialog, .. }) => Some(dialog.clone()),
            _ => None,
        }
    }

    /// Active `Export Tree` dialog entity when open.
    #[must_use]
    pub fn export_dialog(&self) -> Option<Entity<ExportTreeDialog>> {
        match &self.url_dialog {
            Some(TreeUrlDialog::Export { dialog, .. }) => Some(dialog.clone()),
            _ => None,
        }
    }

    fn url_tools_enabled(&self, cx: &App) -> bool {
        if !self.allow_url_tools {
            return false;
        }
        let session = self.core.session.read(cx);
        session.active_game() == Game::Poe1 && session.build().is_some()
    }

    fn refresh_rows_if_needed(&mut self, cx: &mut Context<Self>) {
        let key = {
            let session = self.core.session.read(cx);
            (session.build_generation(), session.build_revision())
        };
        if key == self.rows_key {
            return;
        }
        self.rows_key = key;
        let query = self
            .core
            .session
            .read(cx)
            .query(pob_session::BuildSession::list_tree_spec_rows, cx);
        self.rows_task = Some(cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |modal, cx| {
                if modal.rows_key == key
                    && let Ok(rows) = result
                {
                    modal.rows = rows;
                    cx.notify();
                }
            });
        }));
    }

    fn display_rows(&self, cx: &App) -> Vec<SetListRow> {
        let Some(build) = self.core.session.read(cx).build() else {
            return Vec::new();
        };
        let active = build.sets.active_spec;
        build
            .sets
            .tree_specs
            .iter()
            .map(|spec| {
                let label = self
                    .rows
                    .iter()
                    .find(|row| row.id == spec.id)
                    .map_or_else(|| set_title(&spec.title).to_owned(), format_spec_row);
                SetListRow {
                    id: spec.id,
                    label,
                    tooltip: None,
                    current: spec.id == active,
                }
            })
            .collect()
    }
}

impl Render for TreeSpecManagerModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(dialog) = &self.url_dialog {
            return match dialog {
                TreeUrlDialog::Import { dialog, .. } => dialog.clone().into_any_element(),
                TreeUrlDialog::Export { dialog, .. } => dialog.clone().into_any_element(),
            };
        }
        if let Some(prompt) =
            self.core
                .render_prompt("tree-spec-prompt", |this: &mut Self| &mut this.core, cx)
        {
            return prompt;
        }

        let rows = self.display_rows(cx);
        let pane = self.core.render_pane(
            "tree-spec",
            &rows,
            |this: &mut Self| &mut this.core,
            None,
            window,
            cx,
        );
        let url_enabled = self.url_tools_enabled(cx);
        let import_v = cx.entity().downgrade();
        let export_v = cx.entity().downgrade();
        let emit_close = |_: &mut Self, cx: &mut Context<Self>| cx.emit(SetManagerEvent::Close);

        dialog_modal_no_close(
            "tree-spec-manager-modal",
            SetMeta::of(SetKind::TreeSpec).modal_title(),
            720.,
            emit_close,
            cx,
        )
        .child(pane)
        .footer(
            Button::new("tree-spec-import", "Import Tree")
                .disabled(!url_enabled)
                .on_click(move |_, window, cx| {
                    let _ = import_v.update(cx, |this, cx| this.open_import_url(window, cx));
                }),
        )
        .footer(
            Button::new("tree-spec-export", "Export Tree")
                .disabled(!url_enabled)
                .on_click(move |_, window, cx| {
                    let _ = export_v.update(cx, |this, cx| this.open_export_url(window, cx));
                }),
        )
        .footer(done_button("tree-spec-done", emit_close, cx))
        .into_any_element()
    }
}
