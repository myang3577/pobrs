//! Local store of named documents in folders. Each document is one file with the configured
//! extension in a directory or in a subfolder of it.
//!
//! No operation leaves the directory, follows a symlink, or replaces a document, except
//! [`DocumentStore::save`], which replaces the document of its path.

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
pub use list::{
    DocumentList, SavedBuildEntry, SavedBuildList, SavedDocumentEntry, SavedFolderEntry,
};
use path::StorePath;
pub use shared_items::SharedItemsStore;

/// File extension used for saved character builds.
pub const BUILD_EXTENSION: &str = "xml";

/// The kind of an entry in the list of saved builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedKind {
    /// A saved build.
    Build,
    /// A folder of saved builds.
    Folder,
}

/// Saved documents in one directory, parameterized by file extension (for example `"xml"` for
/// builds or `"json"` for atlas trees). The directory is created when the first document or folder
/// is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentStore {
    dir: PathBuf,
    extension: String,
}

fn storage_error(action: &str, name: &str, err: &Error) -> BuildError {
    if err.kind() == ErrorKind::AlreadyExists {
        return already_exists(name);
    }
    BuildError::Storage(format!("cannot {action} '{name}': {err}"))
}

fn already_exists(name: &str) -> BuildError {
    BuildError::Storage(format!(
        "'{name}' already exists. Choose a different name or delete the existing one first."
    ))
}

impl DocumentStore {
    /// Creates a store that keeps documents with `extension` (without leading dot) in `dir`.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>, extension: impl Into<String>) -> Self {
        Self {
            dir: dir.into(),
            extension: extension.into(),
        }
    }

    /// The directory of the store.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The file extension of documents in this store (without leading dot).
    #[must_use]
    pub fn extension(&self) -> &str {
        &self.extension
    }

    /// The file on disk for an existing saved document.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or does not exist.
    pub fn file_path(&self, path: &str) -> Result<PathBuf, BuildError> {
        self.existing_document(&StorePath::document(path, &self.extension)?)
    }

    /// The directory on disk for an existing folder.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or does not exist.
    pub fn folder_path(&self, path: &str) -> Result<PathBuf, BuildError> {
        self.existing_folder(&StorePath::folder(path)?)
    }

    /// The file or directory on disk for an existing saved build or folder.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or does not exist.
    pub fn entry_path(&self, kind: SavedKind, path: &str) -> Result<PathBuf, BuildError> {
        match kind {
            SavedKind::Build => self.file_path(path),
            SavedKind::Folder => self.folder_path(path),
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

    /// The file of a saved document that exists.
    fn existing_document(&self, path: &StorePath) -> Result<PathBuf, BuildError> {
        let file = self.dir.join(path.file(&self.extension));
        if self.require_parents(path).is_err() || !is_regular_file(&file) {
            return Err(BuildError::Storage(format!(
                "saved document '{}' not found or is not a regular file",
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

    /// Lists all saved documents and folders in this store.
    ///
    /// # Errors
    ///
    /// Returns an error if the directory exists and cannot be read.
    pub fn list(&self) -> Result<DocumentList, BuildError> {
        DocumentList::read(&self.dir, &self.extension)
    }

    /// Lists all saved builds and folders, parsing character metadata from each build header.
    ///
    /// # Errors
    ///
    /// Returns an error if the directory exists and cannot be read.
    pub fn list_builds(&self) -> Result<SavedBuildList, BuildError> {
        SavedBuildList::read(&self.dir, &self.extension)
    }

    /// Writes `content` at `path`. It replaces a saved document with the same path.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or the file cannot be written.
    pub fn save(&self, path: &str, content: &str) -> Result<(), BuildError> {
        let path = StorePath::document(path, &self.extension)?;
        let save_error = |err: Error| storage_error("save", &path.text, &err);
        fs::create_dir_all(&self.dir).map_err(save_error)?;
        for parent in path.parents() {
            match fs::create_dir(self.dir.join(parent)) {
                Err(err) if err.kind() != ErrorKind::AlreadyExists => return Err(save_error(err)),
                _ => {}
            }
        }
        self.require_parents(&path)?;
        write_atomically(
            &self.dir.join(path.file(&self.extension)),
            content.as_bytes(),
        )
        .map_err(save_error)
    }

    /// Writes `content` at a path that no saved document has. Returns the path without the blank
    /// space around the name.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or taken, or the file cannot be written.
    pub fn save_new(&self, path: &str, content: &str) -> Result<String, BuildError> {
        let path = StorePath::new_document(path, &self.extension)?;
        fs::create_dir_all(&self.dir).map_err(|err| storage_error("save", &path.text, &err))?;
        self.write_new(&path, content.as_bytes())?;
        Ok(path.text)
    }

    fn write_new(&self, path: &StorePath, bytes: &[u8]) -> Result<(), BuildError> {
        let file = self.new_entry(path, path.file(&self.extension))?;
        fill_new_file(&file, || write_atomically(&file, bytes))
            .map_err(|err| storage_error("save", &path.text, &err))
    }

    /// Reads the document saved at `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid, no document has this path, or the file cannot be
    /// read.
    pub fn load(&self, path: &str) -> Result<String, BuildError> {
        let path = StorePath::document(path, &self.extension)?;
        fs::read_to_string(self.existing_document(&path)?)
            .map_err(|err| storage_error("load", &path.text, &err))
    }

    /// Deletes the document saved at `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid, no document has this path, or the file cannot be
    /// deleted.
    pub fn delete(&self, path: &str) -> Result<(), BuildError> {
        let path = StorePath::document(path, &self.extension)?;
        fs::remove_file(self.existing_document(&path)?)
            .map_err(|err| storage_error("delete", &path.text, &err))
    }

    /// Renames a saved document or moves it to another folder. Returns the new path.
    ///
    /// # Errors
    ///
    /// Returns an error if a path is invalid, no document is at `from`, the folder of `to` does
    /// not exist, something is at `to`, or the file cannot be moved.
    pub fn rename(&self, from: &str, to: &str) -> Result<String, BuildError> {
        let from = StorePath::document(from, &self.extension)?;
        let to = StorePath::new_document(to, &self.extension)?;
        let source = self.existing_document(&from)?;
        if from == to {
            return Ok(to.text);
        }
        self.require_parents(&to)?;
        let target = self.dir.join(to.file(&self.extension));
        let result = if is_case_change(&source, &target) {
            fs::rename(&source, &target)
        } else {
            let target = self.new_entry(&to, to.file(&self.extension))?;
            fill_new_file(&target, || fs::rename(&source, &target))
        };
        result.map_err(|err| storage_error("rename", &from.text, &err))?;
        Ok(to.text)
    }

    /// Copies a saved document. Returns the path of the copy.
    ///
    /// # Errors
    ///
    /// Returns an error if a path is invalid, no document is at `from`, the folder of `to` does
    /// not exist, something is at `to`, or the file cannot be copied.
    pub fn copy(&self, from: &str, to: &str) -> Result<String, BuildError> {
        let from = StorePath::document(from, &self.extension)?;
        let to = StorePath::new_document(to, &self.extension)?;
        let bytes = fs::read(self.existing_document(&from)?)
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
                "a folder can't be moved or copied into itself".to_owned(),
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
