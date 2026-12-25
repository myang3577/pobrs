//! Undo and redo history of the active build.

#[cfg(test)]
mod batch_tests;
mod view_state;
#[cfg(test)]
mod view_state_tests;

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;

use pob_core::build_xml::BuildDocument;

use super::BuildState;
use crate::evaluate::evaluate_with_auto_level;
use crate::{BuildError, BuildSummary, UnifiedCalcOutput};

/// Maximum number of snapshots in each stack.
const HISTORY_LIMIT: usize = 50;

/// Snapshots of the active build before and after undone edits.
#[derive(Debug, Default)]
pub(super) struct History {
    undo: Vec<BuildDocument>,
    redo: Vec<BuildDocument>,
    clean: Option<BuildDocument>,
    /// Whether the last edit changed the notes, so the next change of the notes is the same edit.
    editing_notes: bool,
    /// Whether a batch of edits runs. The batch records one entry when it ends.
    batching: bool,
}

impl History {
    pub(super) const fn new() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            clean: None,
            editing_notes: false,
            batching: false,
        }
    }

    /// Whether there is no edit to undo or redo.
    pub(super) const fn is_empty(&self) -> bool {
        self.undo.is_empty() && self.redo.is_empty()
    }

    pub(super) fn mark_clean(&mut self, doc: &BuildDocument) {
        self.clean = Some(doc.clone());
        self.editing_notes = false;
    }

    /// Records the build from before an edit.
    fn record(&mut self, before: BuildDocument) {
        if self.batching {
            return;
        }
        push_bounded(&mut self.undo, before);
        self.redo.clear();
        self.editing_notes = false;
    }

    /// Records the build from before a change of its notes. The changes of the notes between two
    /// other edits are one edit.
    pub(super) fn record_notes(&mut self, before: &BuildDocument) {
        if !self.editing_notes {
            self.record(before.clone());
            self.editing_notes = true;
        }
    }

    pub(super) fn clear_clean(&mut self) {
        self.clean = None;
    }

    pub(super) fn is_clean(&self, doc: &BuildDocument) -> bool {
        self.clean.as_ref() == Some(doc)
    }

    /// Changes the undo and redo snapshots, so that undo and redo do not revert the change.
    fn change_steps(&mut self, change: &impl Fn(&mut BuildDocument)) {
        for doc in self.undo.iter_mut().chain(&mut self.redo) {
            change(doc);
        }
    }

    /// Changes the snapshot of the saved build, so that the change does not make the build
    /// unsaved.
    fn change_clean(&mut self, change: &impl Fn(&mut BuildDocument)) {
        if let Some(doc) = &mut self.clean {
            change(doc);
        }
    }
}

/// The result of the engine work after an edit.
enum Settled {
    /// The edit did not change the build.
    Unchanged,
    /// The edit changed the build. Holds the calculation of the build when the engine work
    /// needed one.
    Changed(Option<Arc<UnifiedCalcOutput>>),
}

#[cfg(test)]
thread_local! {
    /// Makes the engine work after the next edit on this thread panic.
    static PANIC_AFTER_EDIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Makes the engine work after the next edit on this thread panic.
#[cfg(test)]
fn request_panic_after_edit() {
    PANIC_AFTER_EDIT.set(true);
}

#[cfg(test)]
fn panic_after_edit_if_requested() {
    assert!(
        !PANIC_AFTER_EDIT.take(),
        "engine work after the edit failed"
    );
}

/// Adds a snapshot. The oldest snapshot goes when the stack is full.
fn push_bounded(stack: &mut Vec<BuildDocument>, doc: BuildDocument) {
    if stack.len() == HISTORY_LIMIT {
        stack.remove(0);
    }
    stack.push(doc);
}

impl BuildState {
    /// Runs an edit of the active build and records an undo entry when it succeeds and changes
    /// the build.
    ///
    /// The build stays unchanged when the edit fails, and so does the history. When the edit or
    /// the engine work after it panics, the build returns to its state from before the edit and
    /// the panic continues.
    pub(crate) fn recorded<T>(
        &mut self,
        edit: impl FnOnce(&mut Self) -> Result<T, BuildError>,
    ) -> Result<T, BuildError> {
        let before = self.open.build.clone();
        let result = catch_unwind(AssertUnwindSafe(|| {
            let value = edit(self)?;
            Ok((value, self.settle_edit(before.as_ref().map(|(doc, _)| doc))))
        }));
        match result {
            Ok(Ok((value, Settled::Changed(output)))) => {
                if let Some((doc, _)) = before {
                    self.open.history.record(doc);
                }
                self.count_edit();
                self.invalidate_eval_caches();
                if let Some(output) = output {
                    self.store_active_output_arc(output);
                }
                Ok(value)
            }
            Ok(Ok((value, Settled::Unchanged))) => Ok(value),
            Ok(Err(err)) => {
                self.open.build = before;
                Err(err)
            }
            Err(panic) => {
                self.open.build = before;
                self.invalidate_eval_caches();
                resume_unwind(panic);
            }
        }
    }

    /// Runs the engine work that follows an edit of the active build: the sync of forbidden
    /// jewels and granted gems, and the level of a build whose level follows its points.
    fn settle_edit(&mut self, before: Option<&BuildDocument>) -> Settled {
        self.sync_forbidden_jewels(before);
        self.sync_granted_groups();
        let Some(before) = before.filter(|&before| Some(before) != self.active_build()) else {
            return Settled::Unchanged;
        };
        if let Some((edited, _)) = &mut self.open.build {
            edited.discard_orphaned_unmodeled();
        }
        self.unequip_misplaced_flasks();
        let output = self.follow_points();
        let output = self
            .reconcile_charm_slots(before, output)
            // Unequipped charms change the points and the level that auto mode follows.
            .or_else(|| self.follow_points());
        #[cfg(test)]
        panic_after_edit_if_requested();
        Settled::Changed(output)
    }

    /// Runs `edits` as one edit: the undo history gets one entry for all of them, the entry of
    /// the build from before the first edit.
    ///
    /// When an edit fails, the build, its undo history, and [`Self::edit_count`] return to their
    /// state from before the batch. When an edit panics, they also return to it, and the panic
    /// continues.
    ///
    /// # Errors
    ///
    /// Returns the error of the edit that failed.
    pub fn edit_batch<T>(
        &mut self,
        edits: impl FnOnce(&mut Self) -> Result<T, BuildError>,
    ) -> Result<T, BuildError> {
        let before = self.open.build.clone();
        let edit_count = self.edit_count;
        let editing_notes = self.open.history.editing_notes;
        self.open.history.batching = true;
        let result = catch_unwind(AssertUnwindSafe(|| edits(self)));
        self.open.history.batching = false;
        let result = match result {
            Ok(result) => result,
            Err(panic) => {
                self.open.build = before;
                self.invalidate_eval_caches();
                self.open.history.editing_notes = editing_notes;
                self.edit_count = edit_count;
                resume_unwind(panic);
            }
        };
        match result {
            Ok(value) => {
                if let Some((doc, _)) = before
                    && self.active_build() != Some(&doc)
                {
                    self.open.history.record(doc);
                }
                Ok(value)
            }
            Err(err) => {
                if self.active_build() != before.as_ref().map(|(doc, _)| doc) {
                    self.open.build = before;
                    self.invalidate_eval_caches();
                }
                self.open.history.editing_notes = editing_notes;
                self.edit_count = edit_count;
                Err(err)
            }
        }
    }

    /// Updates the level of a build whose level follows the allocated points. Returns the
    /// calculation of the build when this needed one.
    fn follow_points(&mut self) -> Option<Arc<UnifiedCalcOutput>> {
        let game = self
            .active_build()
            .filter(|doc| doc.meta.character_level_auto_mode)?
            .game;
        let game_data = self.game_data_shared(game)?;
        let (doc, summary) = self.open.build.as_mut()?;
        let output = evaluate_with_auto_level(doc, &game_data).ok()?;
        *summary = BuildSummary::from_document(doc);
        // A granted gem can take its level from the level that auto mode just set.
        self.sync_granted_groups();
        Some(Arc::new(output))
    }

    /// Returns whether an edit can be undone.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.open.build.is_some() && !self.open.history.undo.is_empty()
    }

    /// Returns whether an undone edit can be redone.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.open.build.is_some() && !self.open.history.redo.is_empty()
    }

    /// Restores the build from before the last edit.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or there is no edit to undo.
    pub fn undo(&mut self) -> Result<(), BuildError> {
        self.swap_with_history(true)
    }

    /// Applies the last undone edit again.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or there is no undone edit.
    pub fn redo(&mut self) -> Result<(), BuildError> {
        self.swap_with_history(false)
    }

    /// Replaces the build with the newest snapshot of one stack. The old build goes on the other
    /// stack.
    fn swap_with_history(&mut self, undo: bool) -> Result<(), BuildError> {
        let (current, summary) = self.open.build.as_mut().ok_or(BuildError::NoActiveBuild)?;
        let (from, to, what) = if undo {
            (
                &mut self.open.history.undo,
                &mut self.open.history.redo,
                "undo",
            )
        } else {
            (
                &mut self.open.history.redo,
                &mut self.open.history.undo,
                "redo",
            )
        };
        let snapshot = from
            .pop()
            .ok_or_else(|| BuildError::InvalidInput(format!("nothing to {what}")))?;
        push_bounded(to, std::mem::replace(current, snapshot));
        self.open.history.editing_notes = false;
        *summary = BuildSummary::from_document(current);
        self.count_edit();
        self.invalidate_eval_caches();
        Ok(())
    }
}
