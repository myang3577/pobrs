//! The user folder for all user data and the location file that names it.
//!
//! ```text
//! <user folder>/
//! ├── builds/                       builds of both games, in folders
//! ├── atlas/                        atlas passive trees, in folders
//! ├── shared-items/{poe1,poe2}.json
//! ├── shared-item-sets/{poe1,poe2}.json
//! └── settings.json
//! ```

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::store::write_atomic;
use crate::SessionError;

/// File name of the location file in the app data folder.
const LOCATION_FILE: &str = "location.json";

/// A folder with the layout of the user data. The folders of the layout exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserFolder {
    root: PathBuf,
}

impl UserFolder {
    /// Uses the folder `root` for the user data. It creates the folders of the layout that do not
    /// exist. Files that exist stay as they are, so a folder with the layout is used as is.
    ///
    /// # Errors
    ///
    /// Returns an error if `root` is not a folder or a folder of the layout cannot be created.
    pub fn open(root: &Path) -> Result<Self, SessionError> {
        let error = |path: &Path, source: io::Error| SessionError::UserFolder {
            path: path.to_path_buf(),
            source,
        };
        if !root.is_dir() {
            return Err(error(
                root,
                io::Error::new(io::ErrorKind::NotFound, "the folder does not exist"),
            ));
        }
        let folder = Self {
            root: root.to_path_buf(),
        };
        for dir in [
            folder.builds_dir(),
            folder.atlas_dir(),
            folder.shared_items_dir(),
            folder.shared_item_sets_dir(),
        ] {
            std::fs::create_dir_all(&dir).map_err(|source| error(&dir, source))?;
        }
        Ok(folder)
    }

    /// The user folder `root`, whose layout folders the stores create when they first write.
    pub(crate) fn at(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    /// The folder of the user data.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether `other` is this folder, also through another path to it, such as a link.
    pub(crate) fn is_same(&self, other: &Self) -> bool {
        match (self.root.canonicalize(), other.root.canonicalize()) {
            (Ok(root), Ok(other)) => root == other,
            _ => self.root == other.root,
        }
    }

    /// The folder of the saved builds of both games.
    pub(crate) fn builds_dir(&self) -> PathBuf {
        self.root.join("builds")
    }

    /// The folder of the saved atlas passive trees.
    pub(crate) fn atlas_dir(&self) -> PathBuf {
        self.root.join("atlas")
    }

    /// The folder of the shared items, with one file for each game.
    pub(crate) fn shared_items_dir(&self) -> PathBuf {
        self.root.join("shared-items")
    }

    /// The folder of the shared item sets, with one file for each game.
    pub(crate) fn shared_item_sets_dir(&self) -> PathBuf {
        self.root.join("shared-item-sets")
    }

    /// The folder of the crash logs. The crash handler of the app creates it when it first
    /// writes a log.
    #[must_use]
    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    /// The settings file.
    pub(crate) fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Location {
    user_folder: PathBuf,
}

/// The file in the app data folder that names the user folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocationFile {
    path: PathBuf,
}

impl LocationFile {
    /// The location file in the app data folder `app_data_dir`.
    #[must_use]
    pub fn new(app_data_dir: &Path) -> Self {
        Self {
            path: app_data_dir.join(LOCATION_FILE),
        }
    }

    fn error(&self, action: &'static str, message: &impl ToString) -> SessionError {
        SessionError::UserFolderLocation {
            action,
            path: self.path.clone(),
            message: message.to_string(),
        }
    }

    /// Reads the path of the user folder. `None` when no user folder was picked.
    ///
    /// # Errors
    ///
    /// Returns an error if the file exists and cannot be read or has no folder path.
    pub fn read(&self) -> Result<Option<PathBuf>, SessionError> {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(self.error("read", &err)),
        };
        let location: Location =
            serde_json::from_slice(&bytes).map_err(|err| self.error("read", &err))?;
        Ok(Some(location.user_folder))
    }

    /// Records `folder` as the user folder.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be written.
    pub fn write(&self, folder: &UserFolder) -> Result<(), SessionError> {
        let location = Location {
            user_folder: folder.root.clone(),
        };
        let bytes =
            serde_json::to_vec_pretty(&location).map_err(|err| self.error("write", &err))?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| self.error("write", &err))?;
        }
        write_atomic(&self.path, &bytes).map_err(|err| self.error("write", &err))
    }

    /// Opens the user folder that the file names.
    ///
    /// # Errors
    ///
    /// Returns an error if the file names no folder, cannot be read, or its folder cannot be
    /// used. The user then picks a folder.
    pub fn open(&self) -> Result<UserFolder, UserFolderProblem> {
        match self.read() {
            Ok(Some(root)) => UserFolder::open(&root).map_err(UserFolderProblem::Unusable),
            Ok(None) => Err(UserFolderProblem::NotPicked),
            Err(err) => Err(UserFolderProblem::Unusable(err)),
        }
    }
}

/// Why the app has no user folder at startup.
#[derive(Debug)]
pub enum UserFolderProblem {
    /// The user did not pick a folder yet.
    NotPicked,
    /// The location file or the folder that it names cannot be used.
    Unusable(SessionError),
}
