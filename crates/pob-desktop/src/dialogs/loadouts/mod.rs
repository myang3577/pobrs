//! `Manage Loadouts`, name/custom/delete sub-dialogs, and `Loadouts` help modal.

pub mod help_modal;
mod list;
mod name_dialog;

use gpui::{
    App, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Window, px,
};
use pob_build::{LoadoutEdit, LoadoutSelection};
use pob_session::views::set_views::NamedLoadoutView;
use rubigo::Modal;

pub use help_modal::render_loadouts_help_modal;
pub use list::format_loadout_row;
use name_dialog::{LoadoutNameDialog, NameDialogKind};

use crate::dialogs::form_helpers::{InputCallbacks, done_button};
use crate::dialogs::sets::render_error_box;
use crate::header::loadouts::is_active_loadout;
use crate::session::SessionController;

/// Events emitted by [`ManageLoadoutsModal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManageLoadoutsEvent {
    /// User closed `Manage Loadouts`.
    Close,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct LoadoutDrag {
    pub(super) index: usize,
}

enum SubDialog {
    Name(Box<LoadoutNameDialog>),
    Delete { loadout_name: String },
}

/// Modal dialog for managing untagged loadouts (`New`, `Rename`, `Copy`, `Delete`,
/// `New/Copy Custom`, drag-and-drop reorder, double-click activate, `F2` rename).
pub struct ManageLoadoutsModal {
    session: Entity<SessionController>,
    pub(super) selected_name: Option<String>,
    sub_dialog: Option<SubDialog>,
    pub(super) busy: bool,
    pub(super) error: Option<String>,
    _subscription: Subscription,
}

impl EventEmitter<ManageLoadoutsEvent> for ManageLoadoutsModal {}

impl ManageLoadoutsModal {
    /// Creates `Manage Loadouts` bound to `session`.
    pub fn new(session: Entity<SessionController>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&session, |this, _, cx| {
            this.sync_selection(cx);
            cx.notify();
        });
        Self {
            session,
            selected_name: None,
            sub_dialog: None,
            busy: false,
            error: None,
            _subscription: subscription,
        }
    }

    /// Currently selected loadout name, if any.
    #[must_use]
    pub fn selected_name(&self) -> Option<&str> {
        self.selected_name.as_deref()
    }

    /// Current inline error message, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Whether a sub-dialog (`New`, `Rename`, `Copy`, `Custom`, `Delete`) is open.
    #[must_use]
    pub const fn has_sub_dialog(&self) -> bool {
        self.sub_dialog.is_some()
    }

    /// Selects a loadout row by name.
    pub fn select(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        self.selected_name = name;
        cx.notify();
    }

    /// Opens the `New Loadout` sub-dialog.
    pub fn open_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.open_name_dialog(
            NameDialogKind::New,
            "New Loadout".to_owned(),
            None,
            window,
            cx,
        );
    }

    /// Opens the `Rename Loadout` sub-dialog for the currently selected loadout.
    pub fn open_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_selected_name_dialog(
            |name| NameDialogKind::Rename { loadout_name: name },
            window,
            cx,
        );
    }

    /// Opens the `Copy Loadout` sub-dialog for the currently selected loadout.
    pub fn open_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_selected_name_dialog(
            |name| NameDialogKind::Copy { source_name: name },
            window,
            cx,
        );
    }

    fn open_selected_name_dialog(
        &mut self,
        build_kind: impl FnOnce(String) -> NameDialogKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        let Some(name) = self.selected_name.clone() else {
            return;
        };
        self.open_name_dialog(build_kind(name.clone()), name, None, window, cx);
    }

    /// Opens `Create Custom Loadout`, pre-populated from the selected loadout if any.
    pub fn open_custom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let source = self.selected_loadout(cx);
        let default_name = source
            .as_ref()
            .map_or_else(|| "New Loadout".to_owned(), |l| l.name.clone());
        self.open_name_dialog(
            NameDialogKind::Custom,
            default_name,
            source.as_ref(),
            window,
            cx,
        );
    }

    /// Opens the `Delete Loadout` confirmation sub-dialog.
    pub fn open_delete(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.manageable_loadouts(cx).len() <= 1 {
            return;
        }
        let Some(name) = self.selected_name.clone() else {
            return;
        };
        self.error = None;
        self.sub_dialog = Some(SubDialog::Delete { loadout_name: name });
        cx.notify();
    }

    /// Cancels the active sub-dialog and clears any sub-dialog error while preserving selection.
    pub fn cancel_sub_dialog(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.sub_dialog = None;
        self.error = None;
        cx.notify();
    }

    /// Submits the active sub-dialog.
    pub fn submit_sub_dialog(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let (edit, next_selection) = match &self.sub_dialog {
            Some(SubDialog::Name(dialog)) => {
                let build = self.session.read(cx).build();
                if !dialog.is_valid(build, cx) {
                    return;
                }
                let Some(edit) = dialog.build_edit(cx) else {
                    return;
                };
                let next_sel = match &edit {
                    LoadoutEdit::Rename { new_name, .. } => Some(new_name.clone()),
                    _ => self.selected_name.clone(),
                };
                (edit, next_sel)
            }
            Some(SubDialog::Delete { loadout_name }) => (
                LoadoutEdit::Delete {
                    loadout_name: loadout_name.clone(),
                },
                None,
            ),
            None => return,
        };
        self.run_edit(edit, next_selection, cx);
    }

    /// Reorders untagged loadout from 0-based `from_index` to 0-based `to_index`.
    pub fn reorder(&mut self, from_index: usize, to_index: usize, cx: &mut Context<Self>) {
        if self.busy || from_index == to_index {
            return;
        }
        let from = u32::try_from(from_index + 1).unwrap_or(1);
        let to = u32::try_from(to_index + 1).unwrap_or(1);
        let keep = self.selected_name.clone();
        self.run_edit(LoadoutEdit::Reorder { from, to }, keep, cx);
    }

    /// Activates `loadout` without closing `Manage Loadouts`.
    pub fn activate(&self, loadout: &NamedLoadoutView, cx: &mut Context<Self>) {
        let is_current = self
            .session
            .read(cx)
            .build()
            .is_some_and(|b| is_active_loadout(b, loadout));
        if is_current {
            return;
        }
        let selection = LoadoutSelection {
            tree_spec: Some(loadout.tree_spec),
            item_set: Some(loadout.item_set),
            skill_set: Some(loadout.skill_set),
            config_set: Some(loadout.config_set),
        };
        self.session
            .update(cx, |session, cx| session.switch_loadout(selection, cx));
    }

    /// Sets the active name sub-dialog's input text.
    pub fn set_sub_dialog_name(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        if let Some(SubDialog::Name(dialog)) = &self.sub_dialog {
            dialog
                .input()
                .update(cx, |field, cx| field.set_text(value, cx));
            cx.notify();
        }
    }

    /// Sets the custom loadout source selections.
    pub fn set_custom_sources(
        &mut self,
        tree_spec: Option<u32>,
        skill_set: Option<u32>,
        item_set: Option<u32>,
        config_set: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        if let Some(SubDialog::Name(dialog)) = &mut self.sub_dialog {
            dialog.set_custom_sources(tree_spec, skill_set, item_set, config_set, cx);
            cx.notify();
        }
    }

    /// Returns whether the active name sub-dialog's current input is valid.
    #[must_use]
    pub fn is_sub_dialog_valid(&self, cx: &App) -> bool {
        match &self.sub_dialog {
            Some(SubDialog::Name(dialog)) => dialog.is_valid(self.session.read(cx).build(), cx),
            Some(SubDialog::Delete { .. }) => true,
            None => false,
        }
    }

    /// Formatted display labels of all manageable loadouts.
    #[must_use]
    pub fn formatted_rows(&self, cx: &App) -> Vec<String> {
        let Some(build) = self.session.read(cx).build() else {
            return Vec::new();
        };
        build
            .sets
            .loadouts
            .iter()
            .filter(|l| !l.tagged)
            .map(|l| format_loadout_row(build, l))
            .collect()
    }

    fn open_name_dialog(
        &mut self,
        kind: NameDialogKind,
        default_name: String,
        source: Option<&NamedLoadoutView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let build = self.session.read(cx).build().cloned();
        self.error = None;
        let dialog = LoadoutNameDialog::new(
            kind,
            default_name,
            source,
            build.as_ref(),
            |this: &mut Self| match &mut this.sub_dialog {
                Some(SubDialog::Name(dialog)) => Some(dialog),
                _ => None,
            },
            InputCallbacks::new(
                |this: &mut Self, _, cx| this.submit_sub_dialog(cx),
                |this: &mut Self, _, cx| this.cancel_sub_dialog(cx),
            ),
            window,
            cx,
        );
        self.sub_dialog = Some(SubDialog::Name(Box::new(dialog)));
        cx.notify();
    }

    fn run_edit(
        &mut self,
        edit: LoadoutEdit,
        next_selection: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        self.error = None;
        if let Some(SubDialog::Name(dialog)) = &self.sub_dialog {
            dialog.set_disabled(true, cx);
        }
        let weak = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.edit_loadout(
                edit,
                move |result, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.busy = false;
                        if let Some(SubDialog::Name(dialog)) = &this.sub_dialog {
                            dialog.set_disabled(false, cx);
                        }
                        match result {
                            Ok(()) => {
                                this.sub_dialog = None;
                                this.selected_name = next_selection;
                            }
                            Err(err) => {
                                this.error = Some(err);
                            }
                        }
                        cx.notify();
                    });
                },
                cx,
            );
        });
        cx.notify();
    }

    fn sync_selection(&mut self, cx: &App) {
        let Some(selected) = &self.selected_name else {
            return;
        };
        let present = self
            .manageable_loadouts(cx)
            .iter()
            .any(|l| &l.name == selected);
        if !present {
            self.selected_name = None;
        }
    }

    fn manageable_loadouts(&self, cx: &App) -> Vec<NamedLoadoutView> {
        self.session
            .read(cx)
            .build()
            .map_or_else(Vec::new, |build| {
                build
                    .sets
                    .loadouts
                    .iter()
                    .filter(|l| !l.tagged)
                    .cloned()
                    .collect()
            })
    }

    fn selected_loadout(&self, cx: &App) -> Option<NamedLoadoutView> {
        let name = self.selected_name.as_deref()?;
        self.manageable_loadouts(cx)
            .into_iter()
            .find(|l| l.name == name)
    }
}

impl Render for ManageLoadoutsModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(sub) = &self.sub_dialog {
            return match sub {
                SubDialog::Name(dialog) => {
                    let submit_v = cx.entity().downgrade();
                    let cancel_v = cx.entity().downgrade();
                    let build = self.session.read(cx).build();
                    dialog.render(
                        build,
                        self.busy,
                        self.error.as_deref(),
                        move |_, cx| {
                            let _ = submit_v.update(cx, Self::submit_sub_dialog);
                        },
                        move |_, cx| {
                            let _ = cancel_v.update(cx, Self::cancel_sub_dialog);
                        },
                        cx,
                    )
                }
                SubDialog::Delete { loadout_name } => self.render_delete_dialog(loadout_name, cx),
            };
        }

        let build = self.session.read(cx).build().cloned();
        let loadouts = self.manageable_loadouts(cx);
        let has_selection = self.selected_name.is_some();
        let can_delete = loadouts.len() > 1;
        let close_esc = cx.entity().downgrade();
        let emit_close = |_: &mut Self, cx: &mut Context<Self>| cx.emit(ManageLoadoutsEvent::Close);

        let mut modal = Modal::new("manage-loadouts-modal", "Manage Loadouts")
            .w(px(720.))
            .on_close(move |_, cx| {
                let _ = close_esc.update(cx, |_, cx| cx.emit(ManageLoadoutsEvent::Close));
            })
            .child(self.render_toolbar(has_selection, can_delete, cx));

        if let Some(err) = &self.error {
            modal = modal.child(render_error_box(err, cx));
        }

        modal
            .child(self.render_list(build.as_ref(), &loadouts, cx))
            .footer(done_button("manage-loadouts-done", emit_close, cx))
            .into_any_element()
    }
}
