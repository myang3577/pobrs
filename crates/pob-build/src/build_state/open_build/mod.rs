//! The open build of each game: what belongs to one, and which one is active. The other game keeps
//! its open build, so that a switch back shows it again as it was.

mod new_build;
mod saved;
#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;

use super::history::History;
use super::sets::ComparedBuilds;
use super::{BuildState, DisplayItem, PassiveAttribute, SessionStatus};
use crate::{BuildError, BuildSummary};

pub(in crate::build_state) use new_build::blank_build;
pub use saved::SaveSnapshot;

/// An open build and everything that belongs to it.
#[derive(Debug)]
pub(super) struct OpenBuild {
    /// The count of build replacements when the build opened, which no other build has.
    id: u64,
    pub(super) build: Option<(BuildDocument, BuildSummary)>,
    pub(super) build_name: Option<String>,
    pub(super) history: History,
    /// Whether the build came from an import. Without a saved name, it exists nowhere else.
    is_import: bool,
    /// Attribute of newly allocated `PoE` 2 attribute nodes.
    pub(super) path_attribute: PassiveAttribute,
    /// Builds of the Compare tab.
    pub(super) compared: ComparedBuilds,
    /// The item that the Items tab shows and edits.
    pub(super) display_item: Option<DisplayItem>,
}

impl OpenBuild {
    /// The place of a game that has no open build.
    pub(super) const fn empty() -> Self {
        Self {
            id: 0,
            build: None,
            build_name: None,
            history: History::new(),
            is_import: false,
            path_attribute: PassiveAttribute::Strength,
            compared: ComparedBuilds::new(),
            display_item: None,
        }
    }

    /// A clean build without a saved name or undo history.
    fn new(id: u64, doc: BuildDocument, summary: BuildSummary, is_import: bool) -> Self {
        let mut open = Self {
            id,
            is_import,
            ..Self::empty()
        };
        open.history.mark_clean(&doc);
        open.build = Some((doc, summary));
        open
    }

    pub(super) fn doc(&self) -> Result<&BuildDocument, BuildError> {
        let build = self.build.as_ref().ok_or(BuildError::NoActiveBuild)?;
        Ok(&build.0)
    }

    pub(super) fn doc_mut(&mut self) -> Result<&mut BuildDocument, BuildError> {
        let build = self.build.as_mut().ok_or(BuildError::NoActiveBuild)?;
        Ok(&mut build.0)
    }

    fn is_dirty(&self) -> bool {
        self.build
            .as_ref()
            .is_some_and(|(doc, _)| !self.history.is_clean(doc))
    }

    const fn is_unsaved_import(&self) -> bool {
        self.is_import && self.build_name.is_none()
    }

    /// Whether the build is a new build that nothing changed.
    fn is_empty(&self) -> bool {
        !self.is_dirty() && !self.is_import && self.build_name.is_none() && self.history.is_empty()
    }
}

/// The open build of the game that is not active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptBuild {
    /// Game of the build.
    pub game: Game,
    /// Saved name of the build. `None` when it is not saved.
    pub name: Option<String>,
    /// Whether a replacement of the build loses work: unsaved changes, or an import without a
    /// saved name.
    pub has_unsaved_work: bool,
    /// Whether the build is a new build that nothing changed.
    pub is_empty: bool,
}

impl BuildState {
    /// Makes the open build of `game` active. Without one, no build is active. A switch counts as
    /// a replacement of the active build, so that work for the build of the other game is stale.
    pub fn switch_game(&mut self, game: Game) -> SessionStatus {
        if game != self.active_game {
            self.show_game(game);
            self.count_replacement();
        }
        self.session_status()
    }

    /// Returns whether the active build differs from its last clean (saved, loaded, or imported)
    /// state.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.open.is_dirty()
    }

    /// Returns whether the active build came from an import and has no saved name, so that it
    /// exists nowhere else.
    #[must_use]
    pub const fn is_unsaved_import(&self) -> bool {
        self.open.is_unsaved_import()
    }

    /// Identifies the active open build. A switch to the other game and back keeps it, and no other
    /// build of the session has it.
    #[must_use]
    pub const fn open_build_id(&self) -> u64 {
        self.open.id
    }

    /// The open build of the game that is not active, if any.
    #[must_use]
    pub fn kept_build(&self) -> Option<KeptBuild> {
        let kept = &self.kept;
        let (doc, _) = kept.build.as_ref()?;
        Some(KeptBuild {
            game: doc.game,
            name: kept.build_name.clone(),
            has_unsaved_work: kept.is_dirty() || kept.is_unsaved_import(),
            is_empty: kept.is_empty(),
        })
    }

    /// The open build of `game`, active or not. `None` when it is a new build that nothing changed.
    pub(super) fn used_build(&self, game: Game) -> Option<&BuildDocument> {
        let open = if game == self.active_game {
            &self.open
        } else {
            &self.kept
        };
        let (doc, _) = open.build.as_ref()?;
        (doc.game == game && !open.is_empty()).then_some(doc)
    }

    /// Makes `doc` the clean open build of its game, without a saved name or undo history, and
    /// switches to its game. The open build of the other game stays.
    pub(super) fn replace_build(
        &mut self,
        doc: BuildDocument,
        summary: BuildSummary,
        is_import: bool,
    ) {
        self.show_game(doc.game);
        self.count_replacement();
        self.open = OpenBuild::new(self.build_generation, doc, summary, is_import);
    }

    /// Runs `change` while the open build of `game` is in the place of the active build. Then the
    /// active build is active again. The caller invalidates the calculations.
    pub(super) fn with_open_build(&mut self, game: Game, change: impl FnOnce(&mut Self)) {
        let active_game = self.active_game;
        self.show_game(game);
        change(self);
        self.show_game(active_game);
    }

    fn show_game(&mut self, game: Game) {
        if game != self.active_game {
            self.active_game = game;
            std::mem::swap(&mut self.open, &mut self.kept);
        }
    }

    fn count_replacement(&mut self) {
        self.build_generation = self.build_generation.wrapping_add(1);
        self.count_edit();
        self.invalidate_eval_caches();
    }
}
