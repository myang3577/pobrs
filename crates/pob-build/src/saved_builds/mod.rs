//! Local store of named builds. Each build is one XML file in a directory or in a folder of it.
//!
//! No operation leaves the directory, follows a symlink, or replaces a build, except
//! [`SavedBuildsStore::save`], which replaces the build of its path.

use std::fs;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use crate::BuildError;

mod files;
#[cfg(test)]
mod folder_tests;
mod import;
mod list;
mod path;
mod shared_items;
#[cfg(test)]
mod tests;

use files::{
    copy_dir, fill_new_file, is_case_change, is_real_dir, is_regular_file, write_atomically,
};
pub use import::BuildsImport;
pub use list::{SavedBuildEntry, SavedBuildList, SavedFolderEntry};
use path::StorePath;
pub use shared_items::SharedItemsStore;

/// The kind of an entry in the list of saved builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedKind {
    /// A saved build.
    Build,
    /// A folder of saved builds.
    Folder,
}

/// Saved builds in one directory. The directory is created when the first build is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedBuildsStore {
    dir: PathBuf,
}

fn storage_error(action: &str, name: &str, err: &Error) -> BuildError {
    if err.kind() == ErrorKind::AlreadyExists {
        return already_exists(name);
    }
    BuildError::Storage(format!("cannot {action} '{name}': {err}"))
}

fn already_exists(name: &str) -> BuildError {
    BuildError::Storage(format!(
        "'{name}' already exists. Use another name, or delete it first."
    ))
}

impl SavedBuildsStore {
    /// Creates a store that keeps builds in `dir`.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The directory of the store.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The file or directory on disk for an existing saved build or folder.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or does not exist.
    pub fn entry_path(&self, kind: SavedKind, path: &str) -> Result<PathBuf, BuildError> {
        match kind {
            SavedKind::Build => self.existing_build(&StorePath::build(path)?),
            SavedKind::Folder => self.existing_folder(&StorePath::folder(path)?),
        }
    }

    /// Returns an error if the folder of a path does not exist or is behind a symlink.
    fn require_parents(&self, path: &StorePath) -> Result<(), BuildError> {
        if path
            .parents()
            .all(|parent| is_real_dir(&self.dir.join(parent)))
        {
            return Ok(());
        }
        Err(BuildError::Storage(format!(
            "folder '{}' not found",
            path.folder
        )))
    }

    /// The file of a saved build that exists.
    fn existing_build(&self, path: &StorePath) -> Result<PathBuf, BuildError> {
        let file = self.dir.join(path.build_file());
        if self.require_parents(path).is_err() || !is_regular_file(&file) {
            return Err(BuildError::Storage(format!(
                "saved build '{}' not found or is not a regular file",
                path.text
            )));
        }
        Ok(file)
    }

    /// The directory of a folder that exists.
    fn existing_folder(&self, path: &StorePath) -> Result<PathBuf, BuildError> {
        let dir = self.dir.join(path.folder_dir());
        if self.require_parents(path).is_err() || !is_real_dir(&dir) {
            return Err(BuildError::Storage(format!(
                "folder '{}' not found",
                path.text
            )));
        }
        Ok(dir)
    }

    /// The file or directory of a new entry. Nothing exists there.
    fn new_entry(&self, path: &StorePath, entry: PathBuf) -> Result<PathBuf, BuildError> {
        self.require_parents(path)?;
        let entry = self.dir.join(entry);
        if fs::symlink_metadata(&entry).is_ok() {
            return Err(already_exists(&path.text));
        }
        Ok(entry)
    }

    /// Lists all saved builds and folders.
    ///
    /// # Errors
    ///
    /// Returns an error if the directory exists and cannot be read.
    pub fn list(&self) -> Result<SavedBuildList, BuildError> {
        SavedBuildList::read(&self.dir)
    }

    /// Writes the build XML at `path`. It replaces a saved build with the same path.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or the file cannot be written.
    pub fn save(&self, path: &str, xml: &str) -> Result<(), BuildError> {
        let path = StorePath::build(path)?;
        let save_error = |err: Error| storage_error("save", &path.text, &err);
        fs::create_dir_all(&self.dir).map_err(save_error)?;
        for parent in path.parents() {
            match fs::create_dir(self.dir.join(parent)) {
                Err(err) if err.kind() != ErrorKind::AlreadyExists => return Err(save_error(err)),
                _ => {}
            }
        }
        self.require_parents(&path)?;
        write_atomically(&self.dir.join(path.build_file()), xml.as_bytes()).map_err(save_error)
    }

    /// Writes the build XML at a path that no saved build has. Returns the path without the blank
    /// space around the name.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or taken, or the file cannot be written.
    pub fn save_new(&self, path: &str, xml: &str) -> Result<String, BuildError> {
        let path = StorePath::new_build(path)?;
        fs::create_dir_all(&self.dir).map_err(|err| storage_error("save", &path.text, &err))?;
        self.write_new(&path, xml.as_bytes())?;
        Ok(path.text)
    }

    fn write_new(&self, path: &StorePath, bytes: &[u8]) -> Result<(), BuildError> {
        let file = self.new_entry(path, path.build_file())?;
        fill_new_file(&file, || write_atomically(&file, bytes))
            .map_err(|err| storage_error("save", &path.text, &err))
    }

    /// Reads the build XML saved at `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid, no build has this path, or the file cannot be read.
    pub fn load(&self, path: &str) -> Result<String, BuildError> {
        let path = StorePath::build(path)?;
        fs::read_to_string(self.existing_build(&path)?)
            .map_err(|err| storage_error("load", &path.text, &err))
    }

    /// Deletes the build saved at `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid, no build has this path, or the file cannot be
    /// deleted.
    pub fn delete(&self, path: &str) -> Result<(), BuildError> {
        let path = StorePath::build(path)?;
        fs::remove_file(self.existing_build(&path)?)
            .map_err(|err| storage_error("delete", &path.text, &err))
    }

    /// Renames a saved build or moves it to another folder. Returns the new path.
    ///
    /// # Errors
    ///
    /// Returns an error if a path is invalid, no build is at `from`, the folder of `to` does not
    /// exist, something is at `to`, or the file cannot be moved.
    pub fn rename(&self, from: &str, to: &str) -> Result<String, BuildError> {
        let (from, to) = (StorePath::build(from)?, StorePath::new_build(to)?);
        let source = self.existing_build(&from)?;
        if from == to {
            return Ok(to.text);
        }
        self.require_parents(&to)?;
        let target = self.dir.join(to.build_file());
        let result = if is_case_change(&source, &target) {
            fs::rename(&source, &target)
        } else {
            let target = self.new_entry(&to, to.build_file())?;
            fill_new_file(&target, || fs::rename(&source, &target))
        };
        result.map_err(|err| storage_error("rename", &from.text, &err))?;
        Ok(to.text)
    }

    /// Copies a saved build. Returns the path of the copy.
    ///
    /// # Errors
    ///
    /// Returns an error if a path is invalid, no build is at `from`, the folder of `to` does not
    /// exist, something is at `to`, or the file cannot be copied.
    pub fn copy(&self, from: &str, to: &str) -> Result<String, BuildError> {
        let (from, to) = (StorePath::build(from)?, StorePath::new_build(to)?);
        let bytes = fs::read(self.existing_build(&from)?)
            .map_err(|err| storage_error("copy", &from.text, &err))?;
        self.write_new(&to, &bytes)?;
        Ok(to.text)
    }

    /// Creates a folder. Returns its path.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid, something is at it, or the folder cannot be
    /// created.
    pub fn create_folder(&self, path: &str) -> Result<String, BuildError> {
        let path = StorePath::new_folder(path)?;
        let create_error = |err: Error| storage_error("create", &path.text, &err);
        fs::create_dir_all(&self.dir).map_err(create_error)?;
        let dir = self.new_entry(&path, path.folder_dir())?;
        fs::create_dir(dir).map_err(create_error)?;
        Ok(path.text)
    }

    /// Returns an error if the new entry `target` is inside the folder `source`. Upstream refuses
    /// this too. A file system that ignores case, such as those of macOS and Windows, has more than
    /// one text for a folder, so this compares the real directories, not the paths.
    fn require_outside(source: &Path, target: &Path, name: &str) -> Result<(), BuildError> {
        let is_inside = |source: &Path, target: &Path| -> Result<bool, Error> {
            let parent = target.parent().unwrap_or(target);
            Ok(fs::canonicalize(parent)?.starts_with(fs::canonicalize(source)?))
        };
        if is_inside(source, target).map_err(|err| storage_error("check", name, &err))? {
            return Err(BuildError::InvalidInput(
                "a folder cannot go into itself".to_owned(),
            ));
        }
        Ok(())
    }

    /// Renames a folder or moves it into another folder. Returns the new path.
    ///
    /// # Errors
    ///
    /// Returns an error if a path is invalid, no folder is at `from`, `to` is inside `from`,
    /// something is at `to`, or the folder cannot be moved.
    pub fn rename_folder(&self, from: &str, to: &str) -> Result<String, BuildError> {
        let (from, to) = (StorePath::folder(from)?, StorePath::new_folder(to)?);
        let source = self.existing_folder(&from)?;
        if from == to {
            return Ok(to.text);
        }
        self.require_parents(&to)?;
        let target = self.dir.join(to.folder_dir());
        Self::require_outside(&source, &target, &from.text)?;
        let target = if is_case_change(&source, &target) {
            target
        } else {
            self.new_entry(&to, to.folder_dir())?
        };
        fs::rename(source, target).map_err(|err| storage_error("rename", &from.text, &err))?;
        Ok(to.text)
    }

    /// Copies a folder with all its files. Returns the path of the copy.
    ///
    /// # Errors
    ///
    /// Returns an error if a path is invalid, no folder is at `from`, `to` is inside `from`,
    /// something is at `to`, or a file cannot be copied.
    pub fn copy_folder(&self, from: &str, to: &str) -> Result<String, BuildError> {
        let (from, to) = (StorePath::folder(from)?, StorePath::new_folder(to)?);
        let source = self.existing_folder(&from)?;
        let target = self.new_entry(&to, to.folder_dir())?;
        Self::require_outside(&source, &target, &from.text)?;
        copy_dir(&source, &target).map_err(|err| storage_error("copy", &from.text, &err))?;
        Ok(to.text)
    }

    /// Deletes a folder with all its files.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid, no folder is at it, or a file cannot be deleted.
    pub fn delete_folder(&self, path: &str) -> Result<(), BuildError> {
        let path = StorePath::folder(path)?;
        fs::remove_dir_all(self.existing_folder(&path)?)
            .map_err(|err| storage_error("delete", &path.text, &err))
    }
}
