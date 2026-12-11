//! Undo and redo history of the active build.

use pob_core::build_xml::BuildDocument;

use super::AppState;
use crate::{AppError, BuildSummary};

/// Maximum number of snapshots in each stack.
const HISTORY_LIMIT: usize = 50;

/// Snapshots of the active build before and after undone edits.
#[derive(Debug, Default)]
pub(super) struct History {
    undo: Vec<BuildDocument>,
    redo: Vec<BuildDocument>,
    clean: Option<BuildDocument>,
}

impl History {
    pub(super) const fn new() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            clean: None,
        }
    }

    pub(super) fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    pub(super) fn mark_clean(&mut self, doc: &BuildDocument) {
        self.clean = Some(doc.clone());
    }

    pub(super) fn clear_clean(&mut self) {
        self.clean = None;
    }

    pub(super) fn is_clean(&self, doc: &BuildDocument) -> bool {
        self.clean.as_ref() == Some(doc)
    }
}

/// Adds a snapshot. The oldest snapshot goes when the stack is full.
fn push_bounded(stack: &mut Vec<BuildDocument>, doc: BuildDocument) {
    if stack.len() == HISTORY_LIMIT {
        stack.remove(0);
    }
    stack.push(doc);
}

impl AppState {
    /// Runs an edit of the active build and records an undo entry when it succeeds and changes
    /// the build.
    ///
    /// The build stays unchanged when the edit fails, and so does the history.
    pub(super) fn recorded<T>(
        &mut self,
        edit: impl FnOnce(&mut Self) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let before = self.build.clone();
        match edit(self) {
            Ok(value) => {
                let changed = before.as_ref().map(|(doc, _)| doc) != self.active_build();
                if let Some((doc, _)) = before.filter(|_| changed) {
                    if let Some((edited, _)) = &mut self.build {
                        edited.discard_orphaned_unmodelled();
                    }
                    push_bounded(&mut self.history.undo, doc);
                    self.history.redo.clear();
                    self.invalidate_eval_caches();
                }
                Ok(value)
            }
            Err(err) => {
                self.build = before;
                Err(err)
            }
        }
    }

    /// Returns whether an edit can be undone.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.build.is_some() && !self.history.undo.is_empty()
    }

    /// Returns whether an undone edit can be redone.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.build.is_some() && !self.history.redo.is_empty()
    }

    /// Restores the build from before the last edit.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or there is no edit to undo.
    pub fn undo(&mut self) -> Result<(), AppError> {
        self.swap_with_history(true)
    }

    /// Applies the last undone edit again.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or there is no undone edit.
    pub fn redo(&mut self) -> Result<(), AppError> {
        self.swap_with_history(false)
    }

    /// Replaces the build with the newest snapshot of one stack. The old build goes on the other
    /// stack.
    fn swap_with_history(&mut self, undo: bool) -> Result<(), AppError> {
        let (current, summary) = self.build.as_mut().ok_or(AppError::NoActiveBuild)?;
        let (from, to, what) = if undo {
            (&mut self.history.undo, &mut self.history.redo, "undo")
        } else {
            (&mut self.history.redo, &mut self.history.undo, "redo")
        };
        let snapshot = from
            .pop()
            .ok_or_else(|| AppError::InvalidInput(format!("nothing to {what}")))?;
        push_bounded(to, std::mem::replace(current, snapshot));
        *summary = BuildSummary::from_document(current);
        self.invalidate_eval_caches();
        Ok(())
    }
}
