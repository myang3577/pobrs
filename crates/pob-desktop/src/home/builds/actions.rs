//! Build list mutations, inline form submission, drag-and-drop moves, clipboard paste, context
//! menus, and import submission for [`super::BuildsHome`].

use std::path::PathBuf;

use gpui::{App, Context, Window};
use pob_build::SavedBuildList;
use rubigo::MenuItem;

use super::rules::{BUILDS_LIST_LABELS, entry_kind_to_saved};
use super::{BuildsHome, BuildsHomeEvent};
use crate::dialogs::form_helpers::InputCallbacks;
use crate::session::SessionController;
use crate::widgets::document_list::forms::{EntryMode, PendingAction};
use crate::widgets::document_list::menu::{DocumentMenuActions, empty_menu_items, row_menu_items};
use crate::widgets::document_list::rules::{
    can_move_to, destination_path, folder_of, has_separator, is_empty_folder, join_path,
};
use crate::widgets::document_list::{ClipboardMode, EntryId, EntryKind, ListBanner, ListClipboard};
use crate::widgets::import_code::ImportCodeBox;

type SavedListDone = Box<dyn FnOnce(Result<SavedBuildList, String>, &mut App)>;

impl BuildsHome {
    /// Opens a folder or loads a saved build.
    pub fn open_row(&mut self, row: EntryId, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.pending = None;
        match row.kind {
            EntryKind::Folder => {
                self.selected = None;
                self.query.folder = row.path;
                self.query.search.clear();
                self.search_input
                    .update(cx, |field, cx| field.set_text("", cx));
                cx.notify();
            }
            EntryKind::Document => {
                if self.session.read(cx).has_unsaved_work() {
                    cx.emit(BuildsHomeEvent::GuardedLoad(row.path));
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
                                    Ok(()) => cx.emit(BuildsHomeEvent::Back),
                                    Err(err) => {
                                        this.banner = Some(ListBanner {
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
        row: EntryId,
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
                let folders = self.list.folders.iter().map(|folder| folder.path.as_str());
                self.pending = Some(PendingAction::entry(
                    mode,
                    row,
                    folders,
                    BUILDS_LIST_LABELS,
                    |this: &mut Self| this.pending.as_mut(),
                    InputCallbacks::new(Self::submit_pending, Self::cancel_pending),
                    window,
                    cx,
                ));
                cx.notify();
            }
            "delete" => {
                let docs = self.list.builds.iter().map(|b| b.path.as_str());
                let folders = self.list.folders.iter().map(|f| f.path.as_str());
                if row.kind == EntryKind::Folder && is_empty_folder(docs, folders, &row.path) {
                    self.run_delete(row, window, cx);
                } else {
                    let non_empty_folder = row.kind == EntryKind::Folder;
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
                entry,
                input,
                target_folder,
                ..
            } => {
                let name = input.read(cx).text().trim().to_owned();
                if name.is_empty() || has_separator(&name) {
                    return;
                }
                let to = join_path(target_folder, &name);
                if to == entry.path {
                    return;
                }
                let mode = *mode;
                let kind = entry.kind;
                let saved_kind = entry_kind_to_saved(kind);
                let from = entry.path.clone();
                let next_sel = Some(EntryId {
                    kind,
                    path: to.clone(),
                });
                let is_copy = mode == EntryMode::Copy;
                self.run_list_mutation(next_sel, window, cx, move |session, on_done, cx| {
                    session.transfer_saved(is_copy, saved_kind, from, to, on_done, cx);
                });
            }
            PendingAction::Delete { entry, .. } => {
                let entry = entry.clone();
                self.run_delete(entry, window, cx);
            }
        }
    }

    /// Cancels the active inline form and returns focus to the list.
    pub fn cancel_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The focus was in the form, which goes away; keep focus in the Builds home list.
        if self.pending.take().is_some() || self.selected.is_some() {
            window.focus(&self.list_handles.focus, cx);
        }
        cx.notify();
    }

    /// Moves `row` into `target_folder` (used by drag-and-drop and cut-paste).
    pub fn move_row_to_folder(
        &mut self,
        row: EntryId,
        target_folder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy || !can_move_to(&row, target_folder) {
            return;
        }
        let docs = self.list.builds.iter().map(|b| b.path.as_str());
        let to = destination_path(docs, &row, target_folder);
        let kind = row.kind;
        let saved_kind = entry_kind_to_saved(kind);
        let from = row.path;
        let next_sel = Some(EntryId {
            kind,
            path: to.clone(),
        });
        self.run_list_mutation(next_sel, window, cx, move |session, on_done, cx| {
            session.transfer_saved(false, saved_kind, from, to, on_done, cx);
        });
    }

    /// Copies or cuts `row` into the list clipboard.
    pub fn set_clipboard(&mut self, is_cut: bool, row: EntryId, cx: &mut Context<Self>) {
        self.clipboard = Some(ListClipboard {
            mode: if is_cut {
                ClipboardMode::Cut
            } else {
                ClipboardMode::Copy
            },
            entry: row,
        });
        cx.notify();
    }

    /// Copies the currently selected row into the list clipboard, if any.
    pub fn copy_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(row) = self.selected.clone() {
            self.set_clipboard(false, row, cx);
        }
    }

    /// Pastes the list clipboard entry into the currently open folder.
    pub fn paste_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(clip) = self.clipboard.take() else {
            return;
        };
        let folder = self.query.folder.clone();
        if folder_of(&clip.entry.path) == folder {
            if clip.mode == ClipboardMode::Copy {
                self.start_row_action(clip.entry, "copy", window, cx);
            } else {
                cx.notify();
            }
            return;
        }
        if !can_move_to(&clip.entry, &folder) {
            let msg = match clip.mode {
                ClipboardMode::Copy => "A folder cannot be copied into itself.",
                ClipboardMode::Cut => "A folder cannot be moved into itself.",
            };
            self.banner = Some(ListBanner {
                is_error: true,
                message: msg.to_owned(),
            });
            cx.notify();
            return;
        }
        let docs = self.list.builds.iter().map(|b| b.path.as_str());
        let to = destination_path(docs, &clip.entry, &folder);
        let kind = clip.entry.kind;
        let saved_kind = entry_kind_to_saved(kind);
        let from = clip.entry.path;
        let mode = clip.mode;
        let next_sel = Some(EntryId {
            kind,
            path: to.clone(),
        });
        let is_copy = mode == ClipboardMode::Copy;
        self.run_list_mutation(next_sel, window, cx, move |session, on_done, cx| {
            session.transfer_saved(is_copy, saved_kind, from, to, on_done, cx);
        });
    }

    /// Reads the right-column Import box and imports it as a new build.
    pub fn submit_import(&mut self, cx: &mut Context<Self>) {
        if self.busy || !self.import_box.read(cx).can_import() {
            return;
        }
        self.import_box.update(cx, ImportCodeBox::read);
        cx.notify();
    }

    /// Context menu entries of a saved build or folder row.
    #[must_use]
    pub fn row_menu(&self, row: EntryId, cx: &Context<Self>) -> Vec<MenuItem> {
        row_menu_items(
            row,
            BUILDS_LIST_LABELS,
            self.busy,
            &cx.entity().downgrade(),
            Self::menu_actions(),
        )
    }

    /// Context menu entries of empty space in the build list.
    #[must_use]
    pub fn empty_menu(&self, cx: &Context<Self>) -> Vec<MenuItem> {
        empty_menu_items(
            BUILDS_LIST_LABELS,
            self.busy,
            self.clipboard.is_some(),
            &cx.entity().downgrade(),
            Self::menu_actions(),
        )
    }

    /// Resolves the on-disk file or directory of `row`.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or does not exist on disk.
    pub fn entry_disk_path(&self, row: &EntryId, cx: &App) -> Result<PathBuf, String> {
        self.session
            .read(cx)
            .build_session()
            .library()
            .saved_entry_path(entry_kind_to_saved(row.kind), &row.path)
            .map_err(|err| err.to_string())
    }

    fn menu_actions() -> DocumentMenuActions<Self> {
        DocumentMenuActions {
            open: Self::open_row,
            rename: |this, row, window, cx| this.start_row_action(row, "rename", window, cx),
            duplicate: |this, row, window, cx| this.start_row_action(row, "copy", window, cx),
            copy_clip: |this, row, cx| this.set_clipboard(false, row, cx),
            cut_clip: |this, row, cx| this.set_clipboard(true, row, cx),
            reveal: Self::reveal_row,
            delete: |this, row, window, cx| this.start_row_action(row, "delete", window, cx),
            new_document: |_, cx| cx.emit(BuildsHomeEvent::NewBuild),
            new_folder: Self::open_new_folder,
            new_folder_in: Self::open_new_folder_in,
            paste: Self::paste_clipboard,
        }
    }

    /// Opens `row` (a folder) and starts the inline `New Folder` form inside it.
    fn open_new_folder_in(&mut self, row: EntryId, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.open_row(row, cx);
        self.open_new_folder(window, cx);
    }

    /// Reveals the file or directory of `row` in the system file manager.
    fn reveal_row(&mut self, row: &EntryId, cx: &mut Context<Self>) {
        match self.entry_disk_path(row, cx) {
            Ok(path) => cx.reveal_path(&path),
            Err(message) => {
                self.banner = Some(ListBanner {
                    is_error: true,
                    message,
                });
                cx.notify();
            }
        }
    }

    fn run_delete(&mut self, row: EntryId, window: &mut Window, cx: &mut Context<Self>) {
        let saved_kind = entry_kind_to_saved(row.kind);
        let path = row.path;
        self.run_list_mutation(None, window, cx, move |session, on_done, cx| {
            session.delete_saved(saved_kind, path, on_done, cx);
        });
    }

    fn run_list_mutation(
        &mut self,
        next_selection: Option<EntryId>,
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
                            // The focus was in a closed form; keep focus inside BuildsHome.
                            if form_closed || this.selected.is_some() {
                                window.focus(&this.list_handles.focus, cx);
                            }
                        }
                        Err(err) => {
                            this.banner = Some(ListBanner {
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
