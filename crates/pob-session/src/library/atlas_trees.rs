//! Saved atlas passive trees in `<user folder>/atlas/`.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use pob_build::atlas::planner::{self, AtlasPoints};
use pob_build::atlas::{AtlasTree, AtlasVariant};
use pob_build::{DocumentStore, SavedDocumentEntry, SavedFolderEntry};
use pob_core::Game;
use pob_data_gen::tree::AtlasTreeData;

use crate::{Library, SessionError};

/// File extension used for saved atlas passive tree documents.
pub const ATLAS_EXTENSION: &str = "json";

/// One saved atlas tree row in the library list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedAtlasEntry {
    /// Relative path without extension, for example `League/Bossing`.
    pub path: String,
    /// Document name (leaf segment of `path`), for example `Bossing`.
    pub name: String,
    /// Parent folder path, or empty string for the atlas root directory.
    pub folder: String,
    /// Time of the last change, in milliseconds after 1970.
    pub modified: Option<u64>,
    /// Game of the atlas tree. `None` when the file cannot be read or validated.
    pub game: Option<Game>,
    /// Tree version, such as `3_30` or `1_0`. `None` when the file cannot be read or validated.
    pub tree_version: Option<String>,
    /// Ruleset variant. `None` when the file cannot be read or validated.
    pub variant: Option<AtlasVariant>,
    /// Allocated point count of the active loadout without tree data (excludes no free nodes).
    /// Prefer [`Self::points_with_data`] or [`crate::AtlasSession::entry_points`] when game data
    /// is loaded so `PoE 2` free nodes and roots are excluded and the total budget is included.
    /// `None` when the file cannot be read or validated.
    pub allocated_points: Option<usize>,
    /// Allocated node IDs of the active loadout. `None` when the file cannot be read or validated.
    pub active_nodes: Option<BTreeSet<u32>>,
}

impl SavedAtlasEntry {
    /// Computes exact point usage and total budget of this saved tree against `data` (excluding
    /// free roots and `PoE 2` `free_allocate` nodes). Returns `None` if the entry could not be
    /// parsed.
    #[must_use]
    pub fn points_with_data(&self, data: &AtlasTreeData) -> Option<AtlasPoints> {
        let nodes = self.active_nodes.as_ref()?;
        Some(planner::points_for_nodes(data, nodes))
    }
}

/// All saved atlas trees and folders in the user folder. The order is that of the paths.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SavedAtlasList {
    /// The saved atlas trees across all folders.
    pub trees: Vec<SavedAtlasEntry>,
    /// The folders, including nested folders.
    pub folders: Vec<SavedFolderEntry>,
}

fn split_path(path: &str) -> (String, String) {
    match path.rsplit_once('/') {
        Some((folder, name)) => (folder.to_owned(), name.to_owned()),
        None => (String::new(), path.to_owned()),
    }
}

fn read_atlas_entry(entry: SavedDocumentEntry) -> SavedAtlasEntry {
    let (folder, name) = split_path(&entry.path);
    // Keep unreadable or damaged files visible in the list so the user can inspect or delete them.
    let parsed = fs::read_to_string(&entry.file)
        .ok()
        .and_then(|json| AtlasTree::from_json(&json).ok());
    let (game, tree_version, variant, allocated_points, active_nodes) = match parsed {
        Some(tree) => {
            let nodes = tree
                .active()
                .map_or_default(|loadout| loadout.nodes.clone());
            (
                Some(tree.game),
                Some(tree.tree_version.clone()),
                Some(tree.variant),
                Some(nodes.len()),
                Some(nodes),
            )
        }
        None => (None, None, None, None, None),
    };
    SavedAtlasEntry {
        path: entry.path,
        name,
        folder,
        modified: entry.modified,
        game,
        tree_version,
        variant,
        allocated_points,
        active_nodes,
    }
}

fn list_store(store: &DocumentStore) -> Result<SavedAtlasList, SessionError> {
    let docs = store.list()?;
    Ok(SavedAtlasList {
        trees: docs.files.into_iter().map(read_atlas_entry).collect(),
        folders: docs.folders,
    })
}

impl Library {
    /// Lists all saved atlas trees and folders.
    ///
    /// # Errors
    ///
    /// Returns an error if the atlas directory exists and cannot be read.
    pub fn list_atlas_trees(&self) -> Result<SavedAtlasList, SessionError> {
        self.with_atlas_trees(list_store)
    }

    /// Loads and validates the atlas tree saved at `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid, the file does not exist or cannot be read, or the
    /// document fails JSON parsing or validation.
    pub fn load_atlas_tree(&self, path: &str) -> Result<AtlasTree, SessionError> {
        let json = self.with_atlas_trees(|store| store.load(path))?;
        Ok(AtlasTree::from_json(&json)?)
    }

    /// Validates and writes `tree` at `path`, replacing any existing atlas tree at that path.
    ///
    /// # Errors
    ///
    /// Returns an error if `tree` fails validation, the path is invalid, or the file cannot be
    /// written.
    pub fn save_atlas_tree(
        &self,
        path: &str,
        tree: &AtlasTree,
    ) -> Result<SavedAtlasList, SessionError> {
        let json = tree.to_json()?;
        self.with_atlas_trees(|store| {
            store.save(path, &json)?;
            list_store(store)
        })
    }

    /// Validates and writes `tree` at a new `path` that no saved atlas tree uses. Returns the
    /// normalized path and the updated list.
    ///
    /// # Errors
    ///
    /// Returns an error if `tree` fails validation, the path is invalid or already taken, or the
    /// file cannot be written.
    pub fn save_new_atlas_tree(
        &self,
        path: &str,
        tree: &AtlasTree,
    ) -> Result<(String, SavedAtlasList), SessionError> {
        let json = tree.to_json()?;
        self.with_atlas_trees(|store| {
            let saved_path = store.save_new(path, &json)?;
            let list = list_store(store)?;
            Ok((saved_path, list))
        })
    }

    /// Renames or moves a saved atlas tree from `from` to `to`. The atlas tree of each open
    /// atlas session follows it. Returns the normalized new path and the updated list.
    ///
    /// # Errors
    ///
    /// Returns an error if either path is invalid, `from` does not exist, `to` already exists, or
    /// the file cannot be moved.
    pub fn rename_atlas_tree(
        &self,
        from: &str,
        to: &str,
    ) -> Result<(String, SavedAtlasList), SessionError> {
        self.with_atlas_trees(|store| {
            let new_path = store.rename(from, to)?;
            self.update_open_atlas_trees(|state| state.rename_saved(false, from, &new_path));
            let list = list_store(store)?;
            Ok((new_path, list))
        })
    }

    /// Copies a saved atlas tree from `from` to `to`. Returns the normalized copy path and the
    /// updated list.
    ///
    /// # Errors
    ///
    /// Returns an error if either path is invalid, `from` does not exist, `to` already exists, or
    /// the file cannot be copied.
    pub fn copy_atlas_tree(
        &self,
        from: &str,
        to: &str,
    ) -> Result<(String, SavedAtlasList), SessionError> {
        self.with_atlas_trees(|store| {
            let copy_path = store.copy(from, to)?;
            let list = list_store(store)?;
            Ok((copy_path, list))
        })
    }

    /// Deletes the saved atlas tree at `path`. An open atlas session with that tree keeps it
    /// unnamed and dirty.
    ///
    /// # Errors
    ///
    /// Returns an error if `path` is invalid, does not exist, or cannot be deleted.
    pub fn delete_atlas_tree(&self, path: &str) -> Result<SavedAtlasList, SessionError> {
        self.with_atlas_trees(|store| {
            store.delete(path)?;
            self.update_open_atlas_trees(|state| state.forget_saved(false, path));
            list_store(store)
        })
    }

    /// Creates a folder under the atlas directory.
    ///
    /// # Errors
    ///
    /// Returns an error if `path` is invalid, already exists, or cannot be created.
    pub fn create_atlas_folder(&self, path: &str) -> Result<SavedAtlasList, SessionError> {
        self.with_atlas_trees(|store| {
            store.create_folder(path)?;
            list_store(store)
        })
    }

    /// Renames or moves an atlas folder from `from` to `to`. The open atlas trees in it follow
    /// it. Returns the normalized new path and the updated list.
    ///
    /// # Errors
    ///
    /// Returns an error if either path is invalid, `from` does not exist, `to` is inside `from`
    /// or already exists, or the folder cannot be moved.
    pub fn rename_atlas_folder(
        &self,
        from: &str,
        to: &str,
    ) -> Result<(String, SavedAtlasList), SessionError> {
        self.with_atlas_trees(|store| {
            let new_path = store.rename_folder(from, to)?;
            self.update_open_atlas_trees(|state| state.rename_saved(true, from, &new_path));
            let list = list_store(store)?;
            Ok((new_path, list))
        })
    }

    /// Copies an atlas folder and all its contents from `from` to `to`. Returns the normalized
    /// copy path and the updated list.
    ///
    /// # Errors
    ///
    /// Returns an error if either path is invalid, `from` does not exist, `to` is inside `from`
    /// or already exists, or a file cannot be copied.
    pub fn copy_atlas_folder(
        &self,
        from: &str,
        to: &str,
    ) -> Result<(String, SavedAtlasList), SessionError> {
        self.with_atlas_trees(|store| {
            let copy_path = store.copy_folder(from, to)?;
            let list = list_store(store)?;
            Ok((copy_path, list))
        })
    }

    /// Deletes an atlas folder and all its contents. The open atlas sessions with a tree in it
    /// keep their trees unnamed and dirty.
    ///
    /// # Errors
    ///
    /// Returns an error if `path` is invalid, does not exist, or cannot be deleted.
    pub fn delete_atlas_folder(&self, path: &str) -> Result<SavedAtlasList, SessionError> {
        self.with_atlas_trees(|store| {
            store.delete_folder(path)?;
            self.update_open_atlas_trees(|state| state.forget_saved(true, path));
            list_store(store)
        })
    }

    /// Returns the file on disk for an existing saved atlas tree.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or does not exist.
    pub fn atlas_tree_path(&self, path: &str) -> Result<PathBuf, SessionError> {
        self.with_atlas_trees(|store| store.file_path(path))
            .map_err(SessionError::from)
    }

    /// Returns the directory on disk for an existing atlas folder.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or does not exist.
    pub fn atlas_folder_path(&self, path: &str) -> Result<PathBuf, SessionError> {
        self.with_atlas_trees(|store| store.folder_path(path))
            .map_err(SessionError::from)
    }
}
