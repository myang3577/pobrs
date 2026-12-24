//! The atlas trees of a window, one for each game: an [`AtlasSession`] with the snapshot that the
//! views read, the background open and save, and the library changes of the Atlas home page.

use std::path::PathBuf;

use gpui::{App, AppContext, Context, EventEmitter, Global, Subscription, Task};
use pob_build::atlas::AtlasVariant;
use pob_core::Game;
use pob_session::library::{Library, SavedAtlasList};
use pob_session::{AtlasSession, AtlasSnapshot, SessionError};

use crate::home::document_home::{ListChange, ListDone};
use crate::widgets::document_list::{EntryId, EntryKind};

/// What the atlas controller tells its views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtlasEvent {
    /// A save or a list change in this window or another changed the saved atlas trees.
    ListChanged,
    /// The user folder changed, so the views list the saved atlas trees again.
    LibraryChanged,
}

/// Set after a save or a list change of the saved atlas trees. The controller of each window then
/// reads its atlas tree again, which a rename or delete in another window can change, and tells
/// its views that the list changed.
struct AtlasLibraryWritten;

impl Global for AtlasLibraryWritten {}

/// The error of a save of an atlas tree without a saved path.
const NO_NAME: &str = "Enter a name for this atlas tree.";

/// Tells the controller of each window that the saved atlas trees changed.
fn announce_library_write(cx: &mut App) {
    cx.set_global(AtlasLibraryWritten);
}

/// The open atlas trees of a window, of which it shows the one of the active game, and their
/// library.
pub struct AtlasController {
    session: AtlasSession,
    /// The active atlas tree. `None` until the game data of its game loads.
    snapshot: Option<AtlasSnapshot>,
    /// The error of the last edit, open, or save.
    error: Option<String>,
    busy: bool,
    task: Option<Task<()>>,
    _library_writes: Subscription,
}

impl EventEmitter<AtlasEvent> for AtlasController {}

impl AtlasController {
    /// A controller of `session` without an open atlas tree.
    #[must_use]
    pub fn new(session: AtlasSession, cx: &mut Context<Self>) -> Self {
        let library_writes = cx.observe_global::<AtlasLibraryWritten>(|this, cx| {
            this.refresh_if_open(cx);
            cx.emit(AtlasEvent::ListChanged);
        });
        Self {
            session,
            snapshot: None,
            error: None,
            busy: false,
            task: None,
            _library_writes: library_writes,
        }
    }

    /// The editing session.
    #[must_use]
    pub const fn session(&self) -> &AtlasSession {
        &self.session
    }

    /// The game of the active atlas tree, also before its game data loads.
    #[must_use]
    pub fn game(&self) -> Game {
        self.session.game()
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

    /// Whether the atlas trees of both games are new and unchanged, like the default tree of a new
    /// window: an empty startup window can still take a build link.
    #[must_use]
    pub fn is_untouched(&self) -> bool {
        !self.is_dirty() && self.saved_name().is_none() && self.session.kept_tree().is_none()
    }

    /// The revision of the atlas trees, which every change and every game switch advances.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.session.revision()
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

    /// Opens a new unsaved atlas tree of the current version for `game` and `variant`.
    pub fn new_tree(&mut self, game: Game, variant: AtlasVariant, cx: &mut Context<Self>) {
        match self.session.new_tree(game, variant) {
            Ok(()) => {
                self.error = None;
                self.refresh(cx);
            }
            Err(err) => {
                if self
                    .snapshot
                    .as_ref()
                    .is_some_and(|snap| snap.tree.game != game)
                {
                    self.snapshot = None;
                }
                self.error = Some(err.to_string());
                cx.notify();
            }
        }
    }

    /// Shows the open atlas tree of `game` again, or a new one when the game has none. The tree
    /// does not show before the data of `game` loads.
    pub fn switch_game(&mut self, game: Game, cx: &mut Context<Self>) {
        self.session.switch_game(game);
        self.snapshot = self.session.snapshot().ok();
        self.error = None;
        cx.notify();
    }

    /// Imports a `PoE` 1 atlas link or bare code as a new unsaved Standard atlas tree.
    ///
    /// # Errors
    ///
    /// Returns the error message if decoding, version lookup, or node/choice validation fails.
    pub fn import_link(&mut self, input: &str, cx: &mut Context<Self>) -> Result<(), String> {
        self.apply_import(|session| session.import_link(input), cx)
    }

    /// Imports a `PoE` 2 `pobrs-atlas:` share code as a new unsaved Standard atlas tree.
    ///
    /// # Errors
    ///
    /// Returns the error message if decoding, version lookup, or validation fails.
    pub fn import_code(&mut self, input: &str, cx: &mut Context<Self>) -> Result<(), String> {
        self.apply_import(|session| session.import_code(input), cx)
    }

    fn apply_import(
        &mut self,
        import: impl FnOnce(&AtlasSession) -> Result<(), SessionError>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        match import(&self.session) {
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
                Ok(None) => Err(NO_NAME.to_owned()),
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

    /// Saves the open atlas tree of the game that is not active as `path`, or at its own path with
    /// `None`, in the background.
    pub fn save_kept(
        &mut self,
        path: Option<String>,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let session = self.session.clone();
        self.run(
            move || match session.save_kept(path.as_deref()) {
                Ok(true) => Ok(()),
                Ok(false) => Err(NO_NAME.to_owned()),
                Err(err) => Err(err.to_string()),
            },
            Self::finish_save,
            on_done,
            cx,
        );
    }

    fn finish_save<T>(&mut self, result: &Result<T, String>, cx: &mut Context<Self>) {
        if result.is_ok() {
            self.error = None;
            announce_library_write(cx);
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

    /// Picks or removes the Atlas Master keystone `keystone_id`. A pick replaces the other pick
    /// of its Master in the same level row.
    pub fn toggle_master_keystone(&mut self, keystone_id: &str, cx: &mut Context<Self>) {
        self.edit(|session| session.toggle_master_keystone(keystone_id), cx);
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

    /// Runs `change` on the saved atlas trees in the background. The open atlas tree of each
    /// window follows a rename or a delete of its file.
    pub fn change_list(
        &self,
        change: ListChange,
        done: ListDone<SavedAtlasList>,
        cx: &mut Context<Self>,
    ) {
        let library = self.session.library().clone();
        let work = cx.background_spawn(async move { apply_change(&library, &change) });
        cx.spawn(async move |_, cx| {
            let result = work.await;
            cx.update(|cx| {
                done(result, cx);
                announce_library_write(cx);
            });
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

    /// Reads the open atlas tree again, which no longer has a saved file, and lists the saved
    /// atlas trees again after a change of the user folder.
    pub fn reload_library(&mut self, cx: &mut Context<Self>) {
        self.refresh_if_open(cx);
        cx.emit(AtlasEvent::LibraryChanged);
    }
}

/// Runs `change` on `library` and returns the new list.
fn apply_change(library: &Library, change: &ListChange) -> Result<SavedAtlasList, String> {
    let result = match change {
        ListChange::CreateFolder(path) => library.create_atlas_folder(path),
        ListChange::Transfer {
            copy,
            kind,
            from,
            to,
        } => {
            let moved = match (copy, *kind == EntryKind::Folder) {
                (true, false) => library.copy_atlas_tree(from, to),
                (true, true) => library.copy_atlas_folder(from, to),
                (false, false) => library.rename_atlas_tree(from, to),
                (false, true) => library.rename_atlas_folder(from, to),
            };
            moved.map(|(_, list)| list)
        }
        ListChange::Delete { kind, path } => match kind {
            EntryKind::Document => library.delete_atlas_tree(path),
            EntryKind::Folder => library.delete_atlas_folder(path),
        },
    };
    result.map_err(|err| err.to_string())
}
