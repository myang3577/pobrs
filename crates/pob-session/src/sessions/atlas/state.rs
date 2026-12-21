//! Mutable state and bounded undo/redo history of an open [`super::AtlasSession`].

use pob_build::BuildError;
use pob_build::atlas::AtlasTree;

use crate::SessionError;

/// Maximum number of snapshots kept in each undo/redo stack.
const HISTORY_LIMIT: usize = 50;

/// The open document of an [`super::AtlasSession`] and its history. The [`crate::Library`] holds
/// the state of every session, so a rename or delete of a saved atlas tree updates each of them.
#[derive(Debug)]
pub(crate) struct AtlasState {
    pub(super) doc: AtlasTree,
    pub(super) saved_name: Option<String>,
    undo: Vec<AtlasTree>,
    redo: Vec<AtlasTree>,
    pub(super) clean: Option<AtlasTree>,
    pub(super) generation: u64,
    pub(super) revision: u64,
}

impl AtlasState {
    pub(super) fn new_clean(doc: AtlasTree) -> Self {
        Self {
            clean: Some(doc.clone()),
            doc,
            saved_name: None,
            undo: Vec::new(),
            redo: Vec::new(),
            generation: 0,
            revision: 0,
        }
    }

    pub(super) fn is_dirty(&self) -> bool {
        self.clean.as_ref() != Some(&self.doc)
    }

    pub(super) const fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub(super) const fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Commits a document change to the undo stack when `self.doc` differs from `before`.
    pub(super) fn commit_change(&mut self, before: AtlasTree) {
        if self.doc != before {
            push_bounded(&mut self.undo, before);
            self.redo.clear();
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Replaces the open document and resets undo/redo history. When `clean` is `false` (an
    /// imported unsaved tree), the document starts dirty until saved.
    pub(super) fn replace_document(
        &mut self,
        doc: AtlasTree,
        saved_name: Option<String>,
        clean: bool,
    ) {
        self.clean = clean.then(|| doc.clone());
        self.doc = doc;
        self.saved_name = saved_name;
        self.undo.clear();
        self.redo.clear();
        self.generation = self.generation.wrapping_add(1);
        self.revision = self.revision.wrapping_add(1);
    }

    pub(super) fn swap_history(&mut self, undo: bool) -> Result<(), SessionError> {
        let (from, to, label) = if undo {
            (&mut self.undo, &mut self.redo, "undo")
        } else {
            (&mut self.redo, &mut self.undo, "redo")
        };
        let snapshot = from
            .pop()
            .ok_or_else(|| BuildError::InvalidInput(format!("nothing to {label}")))?;
        let previous = std::mem::replace(&mut self.doc, snapshot);
        push_bounded(to, previous);
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// Follows the rename or move of the saved atlas tree, or of a folder (`is_folder`), at
    /// `from` to `to`. The dirty state does not change.
    pub(crate) fn rename_saved(&mut self, is_folder: bool, from: &str, to: &str) {
        if let Some(rest) = saved_path_below(self.saved_name.as_deref(), is_folder, from) {
            self.saved_name = Some(format!("{to}{rest}"));
        }
    }

    /// Forgets the saved name after the saved atlas tree, or a folder (`is_folder`) with it, at
    /// `path` is deleted.
    pub(crate) fn forget_saved(&mut self, is_folder: bool, path: &str) {
        if saved_path_below(self.saved_name.as_deref(), is_folder, path).is_some() {
            self.forget_saved_tree();
        }
    }

    /// Forgets the saved name, for example after a change of the user folder, which can have
    /// another atlas tree at that path. The open tree then has no clean state and is dirty.
    pub(crate) fn forget_saved_tree(&mut self) {
        self.saved_name = None;
        self.clean = None;
    }
}

/// The rest of `saved_name` after `path` when `path` is the saved tree itself or, with
/// `is_folder`, a folder that holds it.
fn saved_path_below<'a>(
    saved_name: Option<&'a str>,
    is_folder: bool,
    path: &str,
) -> Option<&'a str> {
    let rest = saved_name?.strip_prefix(path)?;
    let below = if is_folder {
        rest.starts_with('/')
    } else {
        rest.is_empty()
    };
    below.then_some(rest)
}

fn push_bounded(stack: &mut Vec<AtlasTree>, doc: AtlasTree) {
    if stack.len() == HISTORY_LIMIT {
        stack.remove(0);
    }
    stack.push(doc);
}
