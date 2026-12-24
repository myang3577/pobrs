//! The open atlas trees of an [`super::AtlasSession`] with their bounded undo/redo history.

use pob_build::BuildError;
use pob_build::atlas::AtlasTree;
use pob_core::Game;

use crate::SessionError;

/// Maximum number of snapshots kept in each undo/redo stack.
const HISTORY_LIMIT: usize = 50;

/// The open atlas trees of an [`super::AtlasSession`]: the active one, and the one of the other
/// game, which a switch back shows again as it was. The [`crate::Library`] holds the state of every
/// session, so a rename or delete of a saved atlas tree updates each of them.
#[derive(Debug)]
pub(crate) struct AtlasState {
    pub(super) open: OpenTree,
    kept: Option<OpenTree>,
    /// Count of opened trees, which gives each its ID.
    opened: u64,
    /// Count of changes of the active tree, also by a game switch.
    pub(super) revision: u64,
}

/// An open atlas tree and its history.
#[derive(Debug)]
pub(super) struct OpenTree {
    /// ID of the tree, which no other open tree of the session has.
    id: u64,
    pub(super) doc: AtlasTree,
    pub(super) saved_name: Option<String>,
    undo: Vec<AtlasTree>,
    redo: Vec<AtlasTree>,
    clean: Option<AtlasTree>,
}

/// An open atlas tree as it was when a save started. The save stays for this tree when the session
/// switches games or opens another tree.
#[derive(Debug)]
pub struct AtlasSave {
    pub(super) id: u64,
    pub(super) doc: AtlasTree,
    pub(super) saved_name: Option<String>,
}

impl OpenTree {
    /// A tree without history. When `clean` is `false` (an imported unsaved tree), it starts dirty
    /// until saved.
    fn new(id: u64, doc: AtlasTree, saved_name: Option<String>, clean: bool) -> Self {
        Self {
            id,
            clean: clean.then(|| doc.clone()),
            doc,
            saved_name,
            undo: Vec::new(),
            redo: Vec::new(),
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

    pub(super) fn start_save(&self) -> AtlasSave {
        AtlasSave {
            id: self.id,
            doc: self.doc.clone(),
            saved_name: self.saved_name.clone(),
        }
    }

    /// Whether the tree is a new tree that nothing changed.
    fn is_new(&self) -> bool {
        self.saved_name.is_none() && !self.can_undo() && !self.can_redo() && !self.is_dirty()
    }

    /// Forgets the saved name. The tree then has no clean state and is dirty.
    fn forget_saved_name(&mut self) {
        self.saved_name = None;
        self.clean = None;
    }
}

impl AtlasState {
    pub(super) fn new_clean(doc: AtlasTree) -> Self {
        Self {
            open: OpenTree::new(0, doc, None, true),
            kept: None,
            opened: 0,
            revision: 0,
        }
    }

    /// The open tree of `game`, if any.
    pub(super) fn tree_of(&self, game: Game) -> Option<&OpenTree> {
        std::iter::once(&self.open)
            .chain(&self.kept)
            .find(|open| open.doc.game == game)
    }

    /// The open tree of the game that is not active, if any.
    pub(super) const fn kept(&self) -> Option<&OpenTree> {
        self.kept.as_ref()
    }

    /// Runs `edit` on the active tree. A change is an undo step, and a failed edit changes nothing.
    pub(super) fn edit<T>(
        &mut self,
        edit: impl FnOnce(&mut AtlasTree) -> Result<T, SessionError>,
    ) -> Result<T, SessionError> {
        let open = &mut self.open;
        let before = open.doc.clone();
        let result = edit(&mut open.doc);
        if result.is_err() {
            open.doc = before;
        } else if open.doc != before {
            push_bounded(&mut open.undo, before);
            open.redo.clear();
            self.revision = self.revision.wrapping_add(1);
        }
        result
    }

    /// Makes `doc` the open tree of its game, without undo/redo history, and makes it active. The
    /// open tree of the other game stays. When `clean` is `false` (an imported unsaved tree), the
    /// document starts dirty until saved.
    pub(super) fn replace_document(
        &mut self,
        doc: AtlasTree,
        saved_name: Option<String>,
        clean: bool,
    ) {
        self.opened = self.opened.wrapping_add(1);
        let is_other_game = doc.game != self.open.doc.game;
        let replaced = std::mem::replace(
            &mut self.open,
            OpenTree::new(self.opened, doc, saved_name, clean),
        );
        if is_other_game {
            self.keep(replaced);
        }
        self.revision = self.revision.wrapping_add(1);
    }

    /// Makes the open tree of `game` active again, or `new_tree` when the game has none. Nothing
    /// changes when `game` is active.
    pub(super) fn switch_game(&mut self, game: Game, new_tree: impl FnOnce() -> AtlasTree) {
        if self.open.doc.game == game {
            return;
        }
        if let Some(kept) = self.kept.take() {
            let left = std::mem::replace(&mut self.open, kept);
            self.keep(left);
            self.revision = self.revision.wrapping_add(1);
        } else {
            self.replace_document(new_tree(), None, true);
        }
    }

    /// Keeps `left` for a switch back. A new tree starts again instead, because the first one of a
    /// session does not know the tree version of the game data.
    fn keep(&mut self, left: OpenTree) {
        self.kept = (!left.is_new()).then_some(left);
    }

    /// Records that the tree with this `id` was saved as `name` when it was `doc`. Nothing changes
    /// when another tree replaced it.
    pub(super) fn mark_saved(&mut self, id: u64, name: &str, doc: AtlasTree) {
        if let Some(open) = self.trees_mut().find(|open| open.id == id) {
            open.saved_name = Some(name.to_owned());
            open.clean = Some(doc);
        }
    }

    fn trees_mut(&mut self) -> impl Iterator<Item = &mut OpenTree> {
        std::iter::once(&mut self.open).chain(&mut self.kept)
    }

    pub(super) fn swap_history(&mut self, undo: bool) -> Result<(), SessionError> {
        let open = &mut self.open;
        let (from, to, label) = if undo {
            (&mut open.undo, &mut open.redo, "undo")
        } else {
            (&mut open.redo, &mut open.undo, "redo")
        };
        let snapshot = from
            .pop()
            .ok_or_else(|| BuildError::InvalidInput(format!("nothing to {label}")))?;
        let previous = std::mem::replace(&mut open.doc, snapshot);
        push_bounded(to, previous);
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// Follows the rename or move of the saved atlas tree, or of a folder (`is_folder`), at
    /// `from` to `to` in the open tree of each game. The dirty state does not change.
    pub(crate) fn rename_saved(&mut self, is_folder: bool, from: &str, to: &str) {
        for open in self.trees_mut() {
            if let Some(rest) = saved_path_below(open.saved_name.as_deref(), is_folder, from) {
                open.saved_name = Some(format!("{to}{rest}"));
            }
        }
    }

    /// Forgets the saved name in the open tree of each game after the saved atlas tree, or a folder
    /// (`is_folder`) with it, at `path` is deleted.
    pub(crate) fn forget_saved(&mut self, is_folder: bool, path: &str) {
        for open in self.trees_mut() {
            if saved_path_below(open.saved_name.as_deref(), is_folder, path).is_some() {
                open.forget_saved_name();
            }
        }
    }

    /// Forgets the saved name of the open tree of each game after a change of the user folder,
    /// which can have another atlas tree at that path.
    pub(crate) fn forget_saved_names(&mut self) {
        for open in self.trees_mut() {
            if open.saved_name.is_some() {
                open.forget_saved_name();
            }
        }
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
