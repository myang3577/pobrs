//! Saved builds, build files, loadouts, and set management commands for [`SessionController`].

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gpui::{App, Context};
use pob_build::{LoadoutEdit, LoadoutSelection, SavedBuildList, SavedKind, SetKind};
use pob_session::library::shared_item_sets::{SharedItemSetEdit, SharedItemSetView};
use pob_session::{BuildView, SessionError, Workbench};

use super::imports::import_notice;
use super::queue::{OpOutput, PendingOp};
use super::{ActionOutcome, EditOutcome, SessionController};

/// The error that a dialog shows when another build replaced the edited build first.
const DROPPED_MESSAGE: &str = "Build changed before the edit ran.";

impl SessionController {
    /// Queues an edit of the active build and calls `on_done` after the session update ends. A
    /// failure shows no error banner: `on_done` gets the message.
    fn run_build_mutation(
        &mut self,
        work: impl FnOnce(&Workbench) -> Result<BuildView, SessionError> + Send + 'static,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_edit_then(
            work,
            move |outcome, _, cx| {
                let result = match outcome {
                    EditOutcome::Applied => Ok(()),
                    EditOutcome::Failed(message) => Err(message),
                    EditOutcome::Dropped => Err(DROPPED_MESSAGE.to_owned()),
                };
                cx.defer(move |cx| on_done(result, cx));
            },
            cx,
        );
    }

    /// Queues a workbench operation that returns a value to `on_done`. `on_done` runs after the
    /// session update ends, so it can update the session and open dialogs.
    ///
    /// When `work` returns an [`ActionOutcome`], the cached status and build views refresh. With
    /// `error_banner` false, only `on_done` gets the error.
    pub(super) fn run_serialized<T: Send + 'static>(
        &mut self,
        error_banner: bool,
        expected_generation: Option<u64>,
        work: impl FnOnce(&Workbench) -> Result<(T, Option<ActionOutcome>), SessionError>
        + Send
        + 'static,
        on_done: impl FnOnce(Result<T, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let slot: Arc<Mutex<Option<T>>> = Arc::new(Mutex::new(None));
        let write_slot = Arc::clone(&slot);
        self.enqueue(
            PendingOp {
                work: Box::new(move |workbench| {
                    let (value, outcome) = work(workbench)?;
                    if let Ok(mut guard) = write_slot.lock() {
                        *guard = Some(value);
                    }
                    match outcome {
                        Some(outcome) => OpOutput::action(workbench, outcome),
                        None => Ok(OpOutput::Unchanged),
                    }
                }),
                on_complete: Some(Box::new(move |status, _, cx| {
                    let value = slot.lock().ok().and_then(|mut guard| guard.take());
                    let result = match (status.ok, value) {
                        (true, Some(value)) => Ok(value),
                        _ => Err(status.error.unwrap_or_else(|| DROPPED_MESSAGE.to_owned())),
                    };
                    cx.defer(move |cx| on_done(result, cx));
                })),
                clear_error: error_banner,
                error_banner,
                expected_generation,
                build_edit: false,
            },
            cx,
        );
    }

    fn run_saved_list_op(
        &mut self,
        expected_generation: Option<u64>,
        notice: String,
        saved: bool,
        work: impl FnOnce(&Workbench) -> Result<SavedBuildList, SessionError> + Send + 'static,
        on_done: impl FnOnce(Result<SavedBuildList, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_serialized(
            false,
            expected_generation,
            move |wb| {
                let list = work(wb)?;
                Ok((
                    list,
                    Some(ActionOutcome {
                        notice: Some(notice),
                        saved,
                        ..ActionOutcome::default()
                    }),
                ))
            },
            on_done,
            cx,
        );
    }

    /// Saves the active build under `path` and returns the updated [`SavedBuildList`].
    pub fn save_build(
        &mut self,
        path: String,
        on_done: impl FnOnce(Result<SavedBuildList, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let generation = self.build_generation();
        let notice = format!("Saved build \"{path}\".");
        self.run_saved_list_op(
            Some(generation),
            notice,
            true,
            move |wb| wb.save_build(&path),
            on_done,
            cx,
        );
    }

    /// Loads saved build `name`, replacing the active build.
    pub fn load_saved_build(
        &mut self,
        name: String,
        report_global_error: bool,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_serialized(
            report_global_error,
            None,
            move |wb| {
                let build = wb.load_saved_build(&name)?;
                Ok((
                    (),
                    Some(ActionOutcome {
                        build: Some(build),
                        notice: Some(format!("Loaded saved build \"{name}\".")),
                        replaces_build: true,
                        ..ActionOutcome::default()
                    }),
                ))
            },
            on_done,
            cx,
        );
    }

    /// Creates a saved-builds folder at `path` and returns the updated [`SavedBuildList`].
    pub fn create_saved_folder(
        &mut self,
        path: String,
        on_done: impl FnOnce(Result<SavedBuildList, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let notice = format!("Created folder \"{path}\".");
        self.run_saved_list_op(
            None,
            notice,
            false,
            move |wb| wb.create_saved_folder(&path),
            on_done,
            cx,
        );
    }

    /// Renames, moves, or copies a saved build or folder from `from` to `to`.
    pub fn transfer_saved(
        &mut self,
        copy: bool,
        kind: SavedKind,
        from: String,
        to: String,
        on_done: impl FnOnce(Result<SavedBuildList, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let notice = if copy {
            format!("Copied \"{from}\" to \"{to}\".")
        } else {
            format!("Renamed \"{from}\" to \"{to}\".")
        };
        self.run_saved_list_op(
            None,
            notice,
            false,
            move |wb| {
                if copy {
                    wb.copy_saved(kind, &from, &to)
                } else {
                    wb.rename_saved(kind, &from, &to)
                }
            },
            on_done,
            cx,
        );
    }

    /// Deletes a saved build or folder at `path`.
    pub fn delete_saved(
        &mut self,
        kind: SavedKind,
        path: String,
        on_done: impl FnOnce(Result<SavedBuildList, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let notice = format!("Deleted \"{path}\".");
        self.run_saved_list_op(
            None,
            notice,
            false,
            move |wb| wb.delete_saved(kind, &path),
            on_done,
            cx,
        );
    }

    /// Imports an XML or share-code build file from `path` as the active build.
    pub fn import_build_file(
        &mut self,
        path: PathBuf,
        report_global_error: bool,
        on_done: impl FnOnce(Result<String, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_serialized(
            report_global_error,
            None,
            move |wb| {
                let summary = wb.import_build_file(&path)?;
                let notice = import_notice(&summary);
                Ok((
                    notice.clone(),
                    Some(ActionOutcome {
                        notice: Some(notice),
                        replaces_build: true,
                        imported: Some(summary.evaluated),
                        ..ActionOutcome::default()
                    }),
                ))
            },
            on_done,
            cx,
        );
    }

    /// Exports the active build XML to `path` without altering the saved build name or dirty flag.
    pub fn export_build_file(
        &mut self,
        path: PathBuf,
        on_done: impl FnOnce(Result<String, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let generation = self.build_generation();
        self.run_serialized(
            false,
            Some(generation),
            move |wb| {
                wb.export_build_file(&path)?;
                let notice = format!("Exported build XML to \"{}\".", path.display());
                Ok((notice, None))
            },
            on_done,
            cx,
        );
    }

    /// Switches all four build sets to `selection`.
    pub fn switch_loadout(&mut self, selection: LoadoutSelection, cx: &mut Context<Self>) {
        self.run_edit(move |wb| wb.switch_loadout(selection), cx);
    }

    /// Applies a [`LoadoutEdit`], delivering any error locally to `on_done`.
    pub fn edit_loadout(
        &mut self,
        edit: LoadoutEdit,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_build_mutation(move |wb| wb.edit_loadout(edit), on_done, cx);
    }

    /// Activates the set with `set_id` for `kind`.
    pub fn select_set(&mut self, kind: SetKind, set_id: u32, cx: &mut Context<Self>) {
        self.run_edit(
            move |wb| match kind {
                SetKind::TreeSpec => wb.set_active_spec(set_id),
                SetKind::ItemSet => wb.set_active_item_set(set_id),
                SetKind::SkillSet => wb.set_active_skill_set(set_id),
                SetKind::ConfigSet => wb.set_active_config_set(set_id),
            },
            cx,
        );
    }

    /// Creates a new set of `kind` and reports any error to `on_done`.
    pub fn create_set(
        &mut self,
        kind: SetKind,
        title: String,
        activate: bool,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_build_mutation(
            move |wb| wb.create_set(kind, Some(title), activate),
            on_done,
            cx,
        );
    }

    /// Duplicates `set_id` of `kind` under `title` and reports any error to `on_done`.
    pub fn duplicate_set(
        &mut self,
        kind: SetKind,
        set_id: u32,
        title: String,
        activate: bool,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_build_mutation(
            move |wb| wb.duplicate_set(kind, set_id, Some(title), activate),
            on_done,
            cx,
        );
    }

    /// Renames `set_id` of `kind` to `title` and reports any error to `on_done`.
    pub fn rename_set(
        &mut self,
        kind: SetKind,
        set_id: u32,
        title: String,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_build_mutation(move |wb| wb.rename_set(kind, set_id, title), on_done, cx);
    }

    /// Deletes `set_id` of `kind` and reports any error to `on_done`.
    pub fn delete_set(
        &mut self,
        kind: SetKind,
        set_id: u32,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_build_mutation(move |wb| wb.delete_set(kind, set_id), on_done, cx);
    }

    /// Moves a set from 1-based position `from` to 1-based position `to`.
    pub fn move_set(
        &mut self,
        kind: SetKind,
        from: u32,
        to: u32,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_build_mutation(move |wb| wb.move_set(kind, from, to), on_done, cx);
    }

    /// Copies build item set `id` into the shared item set list at 1-based `position`.
    pub fn share_item_set(
        &mut self,
        id: u32,
        position: usize,
        on_done: impl FnOnce(Result<Vec<SharedItemSetView>, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let generation = self.build_generation();
        self.run_serialized(
            false,
            Some(generation),
            move |wb| Ok((wb.share_item_set(id, position)?, None)),
            on_done,
            cx,
        );
    }

    /// Copies shared item set `id` into the active build at 1-based `position`.
    pub fn add_shared_item_set(
        &mut self,
        id: u32,
        position: usize,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_build_mutation(move |wb| wb.add_shared_item_set(id, position), on_done, cx);
    }

    /// Edits (renames, deletes, or reorders) a shared item set.
    pub fn edit_shared_item_set(
        &mut self,
        edit: SharedItemSetEdit,
        on_done: impl FnOnce(Result<Vec<SharedItemSetView>, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_serialized(
            false,
            None,
            move |wb| Ok((wb.edit_shared_item_set(edit)?, None)),
            on_done,
            cx,
        );
    }

    /// Imports a passive tree URL as a new tree spec named `title`.
    pub fn import_tree_url(
        &mut self,
        url: String,
        title: String,
        on_done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_build_mutation(move |wb| wb.import_tree_url(&url, title), on_done, cx);
    }
}
