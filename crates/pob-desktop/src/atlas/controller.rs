//! The atlas tree of a window: an [`AtlasSession`] with the snapshot that the views read, the
//! background open and save, and the library changes of the Atlas home page.

use std::path::PathBuf;

use gpui::{App, AppContext, Context, EventEmitter, Task};
use pob_build::atlas::AtlasVariant;
use pob_session::library::SavedAtlasList;
use pob_session::{AtlasSession, AtlasSnapshot, SessionError};

use crate::home::document_home::{ListChange, ListDone};
use crate::widgets::document_list::{EntryId, EntryKind};

/// What the atlas controller tells its views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtlasEvent {
    /// A save wrote the library, so the list of saved atlas trees changed.
    Saved,
    /// The user folder changed, so the views list the saved atlas trees again.
    LibraryChanged,
}

/// The open atlas tree of a window and its library.
pub struct AtlasController {
    session: AtlasSession,
    /// The open atlas tree. `None` until the window opens or starts one.
    snapshot: Option<AtlasSnapshot>,
    /// The error of the last edit, open, or save.
    error: Option<String>,
    busy: bool,
    task: Option<Task<()>>,
}

impl EventEmitter<AtlasEvent> for AtlasController {}

impl AtlasController {
    /// A controller of `session` without an open atlas tree.
    #[must_use]
    pub const fn new(session: AtlasSession) -> Self {
        Self {
            session,
            snapshot: None,
            error: None,
            busy: false,
            task: None,
        }
    }

    /// The editing session.
    #[must_use]
    pub const fn session(&self) -> &AtlasSession {
        &self.session
    }

    /// The open atlas tree, if any.
    #[must_use]
    pub const fn snapshot(&self) -> Option<&AtlasSnapshot> {
        self.snapshot.as_ref()
    }

    /// Whether an atlas tree is open in this window.
    #[must_use]
    pub const fn has_document(&self) -> bool {
        self.snapshot.is_some()
    }

    /// Whether the open atlas tree has unsaved changes.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.snapshot.as_ref().is_some_and(|snap| snap.is_dirty)
    }

    /// The saved library path of the open atlas tree.
    #[must_use]
    pub fn saved_name(&self) -> Option<&str> {
        self.snapshot.as_ref()?.saved_name.as_deref()
    }

    /// The revision of the open atlas tree, which every change advances.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.snapshot.as_ref().map_or(0, |snap| snap.revision)
    }

    /// The error of the last edit, open, or save.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Whether an open or a save runs.
    #[must_use]
    pub const fn is_busy(&self) -> bool {
        self.busy
    }

    /// Reads the snapshot of the session again after a change.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        match self.session.snapshot() {
            Ok(snapshot) => self.snapshot = Some(snapshot),
            Err(err) => self.error = Some(err.to_string()),
        }
        cx.notify();
    }

    /// Runs an edit of the open atlas tree and shows its error, if any.
    fn edit<T>(
        &mut self,
        edit: impl FnOnce(&AtlasSession) -> Result<T, SessionError>,
        cx: &mut Context<Self>,
    ) {
        if self.snapshot.is_none() || self.busy {
            return;
        }
        self.error = edit(&self.session).err().map(|err| err.to_string());
        self.refresh(cx);
    }

    /// Opens a new unsaved atlas tree of the current version and `variant`.
    pub fn new_tree(&mut self, variant: AtlasVariant, cx: &mut Context<Self>) {
        match self.session.new_tree(variant) {
            Ok(()) => {
                self.error = None;
                self.refresh(cx);
            }
            Err(err) => {
                self.error = Some(err.to_string());
                cx.notify();
            }
        }
    }

    /// Imports an atlas link or bare code as a new unsaved Standard atlas tree.
    ///
    /// # Errors
    ///
    /// Returns the error message if decoding, version lookup, or node/choice validation fails.
    pub fn import_link(&mut self, input: &str, cx: &mut Context<Self>) -> Result<(), String> {
        match self.session.import_link(input) {
            Ok(()) => {
                self.error = None;
                self.refresh(cx);
                Ok(())
            }
            Err(err) => {
                let message = err.to_string();
                self.error = Some(message.clone());
                cx.notify();
                Err(message)
            }
        }
    }

    /// Opens the saved atlas tree at `path` in the background and calls `on_done` after.
    pub fn load(
        &mut self,
        path: String,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let session = self.session.clone();
        self.run(
            move || session.load(&path).map_err(|err| err.to_string()),
            |this, result, _cx| {
                if result.is_ok() {
                    this.error = None;
                }
            },
            on_done,
            cx,
        );
    }

    /// Saves the open atlas tree to its saved name in the background. `on_done` gets whether it
    /// saved; an unnamed tree does not save.
    pub fn save(&mut self, on_done: impl FnOnce(bool, &mut App) + 'static, cx: &mut Context<Self>) {
        if self.saved_name().is_none() || self.busy {
            on_done(false, cx);
            return;
        }
        let session = self.session.clone();
        self.run(
            move || match session.save() {
                Ok(Some(_)) => Ok(()),
                Ok(None) => Err("The atlas tree has no name.".to_owned()),
                Err(err) => Err(err.to_string()),
            },
            Self::finish_save,
            move |result, cx| on_done(result.is_ok(), cx),
            cx,
        );
    }

    /// Saves the open atlas tree as `path` in the background. `on_done` gets the saved path, or
    /// the error.
    pub fn save_as(
        &mut self,
        path: String,
        on_done: impl FnOnce(Result<String, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let session = self.session.clone();
        self.run(
            move || {
                session
                    .save_as(&path)
                    .map(|(saved, _)| saved)
                    .map_err(|err| err.to_string())
            },
            Self::finish_save,
            on_done,
            cx,
        );
    }

    fn finish_save<T>(&mut self, result: &Result<T, String>, cx: &mut Context<Self>) {
        if result.is_ok() {
            self.error = None;
            cx.emit(AtlasEvent::Saved);
        }
    }

    /// Runs `work` on the background executor while the controller is busy. Then `finish`
    /// updates the controller with the result, the snapshot follows the session, and `on_done`
    /// gets the result outside the update of the controller.
    fn run<T: Send + 'static>(
        &mut self,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
        finish: impl FnOnce(&mut Self, &Result<T, String>, &mut Context<Self>) + 'static,
        on_done: impl FnOnce(Result<T, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        cx.notify();
        let work = cx.background_spawn(async move { work() });
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                if let Err(message) = &result {
                    this.error = Some(message.clone());
                }
                finish(this, &result, cx);
                this.refresh(cx);
            });
            cx.update(|cx| on_done(result, cx));
        }));
    }

    /// Allocates the path to `node_id`.
    pub fn allocate(&mut self, node_id: u32, cx: &mut Context<Self>) {
        self.edit(|session| session.allocate(node_id), cx);
    }

    /// Refunds `node_id` and the nodes that only it connects.
    pub fn refund(&mut self, node_id: u32, cx: &mut Context<Self>) {
        self.edit(|session| session.refund(node_id), cx);
    }

    /// Chooses `effect_id` on the choice node `node_id`, or clears the choice.
    pub fn set_choice(&mut self, node_id: u32, effect_id: Option<u32>, cx: &mut Context<Self>) {
        self.edit(|session| session.set_choice(node_id, effect_id), cx);
    }

    /// Refunds every node of the active loadout.
    pub fn reset_loadout(&mut self, cx: &mut Context<Self>) {
        self.edit(AtlasSession::reset_loadout, cx);
    }

    /// Makes the loadout at `index` active.
    pub fn switch_loadout(&mut self, index: usize, cx: &mut Context<Self>) {
        self.edit(|session| session.switch_loadout(index), cx);
    }

    /// Adds an empty loadout with the next default name and makes it active.
    pub fn add_loadout(&mut self, cx: &mut Context<Self>) {
        self.edit(|session| session.add_loadout(None), cx);
    }

    /// Renames the loadout at `index`.
    pub fn rename_loadout(&mut self, index: usize, name: &str, cx: &mut Context<Self>) {
        self.edit(|session| session.rename_loadout(index, name), cx);
    }

    /// Deletes the loadout at `index`. The last loadout stays.
    pub fn delete_loadout(&mut self, index: usize, cx: &mut Context<Self>) {
        self.edit(|session| session.delete_loadout(index), cx);
    }

    /// Switches the open atlas tree to `variant`.
    pub fn set_variant(&mut self, variant: AtlasVariant, cx: &mut Context<Self>) {
        self.edit(|session| session.set_variant(variant), cx);
    }

    /// Undoes the last edit, if any.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if self.snapshot.as_ref().is_some_and(|snap| snap.can_undo) {
            self.edit(AtlasSession::undo, cx);
        }
    }

    /// Redoes the last undone edit, if any.
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if self.snapshot.as_ref().is_some_and(|snap| snap.can_redo) {
            self.edit(AtlasSession::redo, cx);
        }
    }

    /// Lists the saved atlas trees in the background.
    pub fn list_trees(&self, cx: &App) -> Task<Result<SavedAtlasList, String>> {
        let library = self.session.library().clone();
        cx.background_spawn(
            async move { library.list_atlas_trees().map_err(|err| err.to_string()) },
        )
    }

    /// Runs `change` on the saved atlas trees in the background. The open atlas tree follows a
    /// rename or a delete of its file.
    pub fn change_list(
        &self,
        change: ListChange,
        done: ListDone<SavedAtlasList>,
        cx: &mut Context<Self>,
    ) {
        let session = self.session.clone();
        let work = cx.background_spawn(async move { apply_change(&session, &change) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, AtlasController::refresh_if_open);
            cx.update(|cx| done(result, cx));
        })
        .detach();
    }

    fn refresh_if_open(&mut self, cx: &mut Context<Self>) {
        if self.snapshot.is_some() {
            self.refresh(cx);
        }
    }

    /// The file or folder on disk of `row`.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or does not exist.
    pub fn entry_disk_path(&self, row: &EntryId) -> Result<PathBuf, String> {
        let library = self.session.library();
        match row.kind {
            EntryKind::Document => library.atlas_tree_path(&row.path),
            EntryKind::Folder => library.atlas_folder_path(&row.path),
        }
        .map_err(|err| err.to_string())
    }

    /// Lists the saved atlas trees again after a change of the user folder.
    pub fn reload_library(&mut self, cx: &mut Context<Self>) {
        cx.emit(AtlasEvent::LibraryChanged);
    }
}

/// Runs `change` on the library of `session` and returns the new list.
fn apply_change(session: &AtlasSession, change: &ListChange) -> Result<SavedAtlasList, String> {
    let library = session.library();
    let result = match change {
        ListChange::CreateFolder(path) => library.create_atlas_folder(path),
        ListChange::Transfer {
            copy,
            kind,
            from,
            to,
        } => {
            let is_folder = *kind == EntryKind::Folder;
            let moved = match (copy, is_folder) {
                (true, false) => library.copy_atlas_tree(from, to),
                (true, true) => library.copy_atlas_folder(from, to),
                (false, false) => library.rename_atlas_tree(from, to),
                (false, true) => library.rename_atlas_folder(from, to),
            };
            moved.map(|(new_path, list)| {
                if !copy {
                    session.rename_saved(is_folder, from, &new_path);
                }
                list
            })
        }
        ListChange::Delete { kind, path } => {
            let is_folder = *kind == EntryKind::Folder;
            let deleted = if is_folder {
                library.delete_atlas_folder(path)
            } else {
                library.delete_atlas_tree(path)
            };
            deleted.inspect(|_| session.forget_saved(is_folder, path))
        }
    };
    result.map_err(|err| err.to_string())
}
