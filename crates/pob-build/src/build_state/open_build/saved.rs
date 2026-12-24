//! The saved files of the open builds: the snapshot that a save writes, and the saved names that
//! follow the changes of the build library.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;

use super::OpenBuild;
use crate::export::export_xml;
use crate::{BuildError, BuildState, SavedKind, evaluate_shown_build};

/// Copy of an open build that a save writes outside the state lock.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveSnapshot {
    /// Build XML of the snapshot.
    pub xml: String,
    doc: BuildDocument,
    /// ID of the open build of the snapshot.
    build_id: u64,
}

impl OpenBuild {
    /// Returns the part of the saved path of the build after `path`. `None` when a change of the
    /// entry at `path` does not change the saved build.
    fn saved_path_after(&self, kind: SavedKind, path: &str) -> Option<String> {
        let rest = self.build_name.as_deref()?.strip_prefix(path)?;
        let is_changed = match kind {
            SavedKind::Build => rest.is_empty(),
            SavedKind::Folder => rest.starts_with('/'),
        };
        is_changed.then(|| rest.to_owned())
    }

    fn forget_saved_name(&mut self) {
        self.build_name = None;
        self.history.clear_clean();
    }
}

impl BuildState {
    fn open_builds_mut(&mut self) -> [&mut OpenBuild; 2] {
        [&mut self.open, &mut self.kept]
    }

    /// Returns the saved name of the open build of `game`, if it was loaded from or saved to the
    /// store.
    #[must_use]
    pub fn build_name(&self, game: Game) -> Option<&str> {
        self.open_build(game).build_name.as_deref()
    }

    fn open_build(&self, game: Game) -> &OpenBuild {
        if game == self.active_game {
            &self.open
        } else {
            &self.kept
        }
    }

    /// Records that the active build matches the saved build named `name`.
    pub fn mark_saved(&mut self, name: &str) {
        self.open.build_name = Some(name.to_owned());
        if let Some((doc, _)) = &self.open.build {
            self.open.history.mark_clean(doc);
        }
    }

    /// Copies the open build of `game` and its XML for a save outside the state lock.
    ///
    /// # Errors
    ///
    /// Returns an error if the game has no open build.
    pub fn save_snapshot(&self, game: Game) -> Result<SaveSnapshot, BuildError> {
        let open = self.open_build(game);
        let (doc, _) = open.build.as_ref().ok_or(BuildError::NoActiveBuild)?;
        let xml = if game == self.active_game {
            self.export_build_xml()?
        } else {
            // The calculation cache is for the active build only.
            let game_data = self.game_data(game);
            let output = game_data
                .map(|game_data| evaluate_shown_build(doc, game_data))
                .transpose();
            export_xml(doc, game_data, output)
        };
        Ok(SaveSnapshot {
            xml,
            doc: doc.clone(),
            build_id: open.id,
        })
    }

    /// Records that `snapshot` was saved as `name`. Its build stays dirty when it changed after the
    /// snapshot.
    ///
    /// Returns `false` and changes nothing when another build replaced the build of the snapshot.
    pub fn mark_saved_snapshot(&mut self, name: &str, snapshot: &SaveSnapshot) -> bool {
        let Some(open) = self
            .open_builds_mut()
            .into_iter()
            .find(|open| open.build.is_some() && open.id == snapshot.build_id)
        else {
            return false;
        };
        open.build_name = Some(name.to_owned());
        open.history.mark_clean(&snapshot.doc);
        true
    }

    /// Follows the rename of a saved build or folder in the open build of each game. The dirty
    /// state does not change.
    pub fn rename_saved(&mut self, kind: SavedKind, from: &str, to: &str) {
        for open in self.open_builds_mut() {
            if let Some(rest) = open.saved_path_after(kind, from) {
                open.build_name = Some(format!("{to}{rest}"));
            }
        }
    }

    /// Removes the saved name from the open build of each game after its saved build or folder is
    /// deleted. Such a build then has no clean state and is dirty.
    pub fn forget_saved(&mut self, kind: SavedKind, path: &str) {
        for open in self.open_builds_mut() {
            if open.saved_path_after(kind, path).is_some() {
                open.forget_saved_name();
            }
        }
    }

    /// Removes the saved name from the open build of each game, as [`Self::forget_saved`] does,
    /// after a change of the user folder.
    pub fn forget_saved_names(&mut self) {
        for open in self.open_builds_mut() {
            if open.build_name.is_some() {
                open.forget_saved_name();
            }
        }
    }
}
