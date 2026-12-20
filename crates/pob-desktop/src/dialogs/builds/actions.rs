//! Build list mutations, inline form submission, drag-and-drop moves, and clipboard paste for
//! [`super::BuildsModal`].

use gpui::{App, Context, Window};
use pob_build::{SavedBuildList, SavedKind};

use super::forms::{EntryMode, PendingAction};
use super::rules::{
    SelectedRow, can_move_to, destination_path, folder_of, has_separator, is_empty_folder,
    join_path,
};
use super::{BuildClipboard, BuildsModal, BuildsModalEvent, ClipboardMode, DialogBanner};
use crate::dialogs::form_helpers::InputCallbacks;
use crate::session::SessionController;

type SavedListDone = Box<dyn FnOnce(Result<SavedBuildList, String>, &mut App)>;

impl BuildsModal {
    /// Opens a folder or loads a saved build.
    pub fn open_row(&mut self, row: SelectedRow, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.pending = None;
        match row.kind {
            SavedKind::Folder => {
                self.selected = None;
                self.query.folder = row.path;
                self.query.search.clear();
                self.search_input
                    .update(cx, |field, cx| field.set_text("", cx));
                cx.notify();
            }
            SavedKind::Build => {
                if self.session.read(cx).has_unsaved_work() {
                    cx.emit(BuildsModalEvent::GuardedLoad(row.path));
                    return;
                }
                self.busy = true;
                self.banner = None;
                let weak = cx.entity().downgrade();
                self.session.update(cx, |session, cx| {
                    session.load_saved_build(
                        row.path,
                        false,
                        move |result, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.busy = false;
                                match result {
                                    Ok(()) => cx.emit(BuildsModalEvent::Close),
                                    Err(err) => {
                                        this.banner = Some(DialogBanner {
                                            is_error: true,
                                            message: err,
                                        });
                                        cx.notify();
                                    }
                                }
                            });
                        },
                        cx,
                    );
                });
                cx.notify();
            }
        }
    }

    /// Opens the inline `New Folder` form.
    pub fn open_new_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.pending = Some(PendingAction::new_folder(
            InputCallbacks::new(Self::submit_pending, Self::cancel_pending),
            window,
            cx,
        ));
        cx.notify();
    }

    /// Opens inline Rename, Copy, or Delete for `row` (immediately deletes empty folders).
    pub fn start_row_action(
        &mut self,
        row: SelectedRow,
        action: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.selected = Some(row.clone());
        match action {
            "rename" | "copy" => {
                let mode = if action == "copy" {
                    EntryMode::Copy
                } else {
                    EntryMode::Rename
                };
                self.pending = Some(PendingAction::entry(
                    mode,
                    row,
                    &self.list,
                    |this: &mut Self| this.pending.as_mut(),
                    InputCallbacks::new(Self::submit_pending, Self::cancel_pending),
                    window,
                    cx,
                ));
                cx.notify();
            }
            "delete" => {
                if row.kind == SavedKind::Folder && is_empty_folder(&self.list, &row.path) {
                    self.run_delete(row, window, cx);
                } else {
                    let non_empty_folder = row.kind == SavedKind::Folder;
                    self.pending = Some(PendingAction::delete(row, non_empty_folder, window, cx));
                    cx.notify();
                }
            }
            _ => {}
        }
    }

    /// Sets the inline form's name input text (used in tests).
    pub fn set_pending_name(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(pending) = &self.pending {
            pending.set_input_text(text, cx);
            cx.notify();
        }
    }

    /// Sets the inline Rename/Copy form's target folder (used in tests).
    pub fn set_pending_folder(&mut self, folder: &str, cx: &mut Context<Self>) {
        if let Some(pending) = &mut self.pending {
            pending.set_target_folder(folder, cx);
            cx.notify();
        }
    }

    /// Submits the currently active inline form.
    pub fn submit_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(pending) = &self.pending else {
            return;
        };
        match pending {
            PendingAction::NewFolder { input, .. } => {
                let name = input.read(cx).text().trim().to_owned();
                if name.is_empty() || has_separator(&name) {
                    return;
                }
                let path = join_path(&self.query.folder, &name);
                let keep_sel = self.selected.clone();
                self.run_list_mutation(keep_sel, window, cx, move |session, on_done, cx| {
                    session.create_saved_folder(path, on_done, cx);
                });
            }
            PendingAction::Entry {
                mode,
                row,
                input,
                target_folder,
                ..
            } => {
                let name = input.read(cx).text().trim().to_owned();
                if name.is_empty() || has_separator(&name) {
                    return;
                }
                let to = join_path(target_folder, &name);
                if to == row.path {
                    return;
                }
                let mode = *mode;
                let kind = row.kind;
                let from = row.path.clone();
                let next_sel = Some(SelectedRow {
                    kind,
                    path: to.clone(),
                });
                let is_copy = mode == EntryMode::Copy;
                self.run_list_mutation(next_sel, window, cx, move |session, on_done, cx| {
                    session.transfer_saved(is_copy, kind, from, to, on_done, cx);
                });
            }
            PendingAction::Delete { row, .. } => {
                let row = row.clone();
                self.run_delete(row, window, cx);
            }
        }
    }

    /// Cancels the active inline form and returns focus to the list.
    pub fn cancel_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The focus was in the form, which goes away; without it, the keys leave the dialog.
        if self.pending.take().is_some() || self.selected.is_some() {
            window.focus(&self.list_handles.focus, cx);
        }
        cx.notify();
    }

    /// Submits the bottom `Build name` save form.
    pub fn submit_save_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.session.read(cx).build().is_none() {
            return;
        }
        let trimmed = self.save_input.read(cx).text().trim().to_owned();
        if trimmed.is_empty() || has_separator(&trimmed) {
            return;
        }
        let path = join_path(&self.query.folder, &trimmed);
        self.pending = None;
        self.busy = true;
        self.banner = None;
        let weak = cx.entity().downgrade();
        let window_handle = window.window_handle();
        let path_for_sel = path.clone();
        self.session.update(cx, |session, cx| {
            session.save_build(
                path,
                move |result, cx| {
                    let _ = window_handle.update(cx, |_, _, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.busy = false;
                            match result {
                                Ok(list) => {
                                    this.list = list;
                                    this.list_from_mutation = true;
                                    this.save_input
                                        .update(cx, |f, cx| f.set_text(trimmed.clone(), cx));
                                    this.selected = Some(SelectedRow {
                                        kind: SavedKind::Build,
                                        path: path_for_sel.clone(),
                                    });
                                    cx.emit(BuildsModalEvent::Saved);
                                }
                                Err(err) => {
                                    this.banner = Some(DialogBanner {
                                        is_error: true,
                                        message: err,
                                    });
                                }
                            }
                            cx.notify();
                        });
                    });
                },
                cx,
            );
        });
        cx.notify();
    }

    /// Moves `row` into `target_folder` (used by drag-and-drop and cut-paste).
    pub fn move_row_to_folder(
        &mut self,
        row: SelectedRow,
        target_folder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy || !can_move_to(&row, target_folder) {
            return;
        }
        let to = destination_path(&self.list, &row, target_folder);
        let kind = row.kind;
        let from = row.path;
        let next_sel = Some(SelectedRow {
            kind,
            path: to.clone(),
        });
        self.run_list_mutation(next_sel, window, cx, move |session, on_done, cx| {
            session.transfer_saved(false, kind, from, to, on_done, cx);
        });
    }

    /// Copies or cuts `row` into the dialog clipboard.
    pub fn set_clipboard(&mut self, is_cut: bool, row: SelectedRow, cx: &mut Context<Self>) {
        self.clipboard = Some(BuildClipboard {
            mode: if is_cut {
                ClipboardMode::Cut
            } else {
                ClipboardMode::Copy
            },
            row,
        });
        cx.notify();
    }

    /// Pastes the dialog clipboard entry into the currently open folder.
    pub fn paste_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(clip) = self.clipboard.take() else {
            return;
        };
        let folder = self.query.folder.clone();
        if folder_of(&clip.row.path) == folder {
            if clip.mode == ClipboardMode::Copy {
                self.start_row_action(clip.row, "copy", window, cx);
            } else {
                cx.notify();
            }
            return;
        }
        if !can_move_to(&clip.row, &folder) {
            let msg = match clip.mode {
                ClipboardMode::Copy => "A folder cannot be copied into itself.",
                ClipboardMode::Cut => "A folder cannot be moved into itself.",
            };
            self.banner = Some(DialogBanner {
                is_error: true,
                message: msg.to_owned(),
            });
            cx.notify();
            return;
        }
        let to = destination_path(&self.list, &clip.row, &folder);
        let kind = clip.row.kind;
        let from = clip.row.path;
        let mode = clip.mode;
        let next_sel = Some(SelectedRow {
            kind,
            path: to.clone(),
        });
        let is_copy = mode == ClipboardMode::Copy;
        self.run_list_mutation(next_sel, window, cx, move |session, on_done, cx| {
            session.transfer_saved(is_copy, kind, from, to, on_done, cx);
        });
    }

    fn run_delete(&mut self, row: SelectedRow, window: &mut Window, cx: &mut Context<Self>) {
        let kind = row.kind;
        let path = row.path;
        self.run_list_mutation(None, window, cx, move |session, on_done, cx| {
            session.delete_saved(kind, path, on_done, cx);
        });
    }

    fn run_list_mutation(
        &mut self,
        next_selection: Option<SelectedRow>,
        window: &mut Window,
        cx: &mut Context<Self>,
        dispatch: impl FnOnce(&mut SessionController, SavedListDone, &mut Context<SessionController>),
    ) {
        self.busy = true;
        self.banner = None;
        let weak = cx.entity().downgrade();
        let window_handle = window.window_handle();
        let on_done: SavedListDone = Box::new(move |result, cx| {
            let _ = window_handle.update(cx, |_, window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    this.busy = false;
                    match result {
                        Ok(list) => {
                            this.list = list;
                            this.list_from_mutation = true;
                            let form_closed = this.pending.take().is_some();
                            this.selected = next_selection;
                            // The focus was in a closed form; without it, the keys leave the
                            // dialog.
                            if form_closed || this.selected.is_some() {
                                window.focus(&this.list_handles.focus, cx);
                            }
                        }
                        Err(err) => {
                            this.banner = Some(DialogBanner {
                                is_error: true,
                                message: err,
                            });
                        }
                    }
                    cx.notify();
                });
            });
        });
        self.session
            .update(cx, |session, cx| dispatch(session, on_done, cx));
        cx.notify();
    }
}
