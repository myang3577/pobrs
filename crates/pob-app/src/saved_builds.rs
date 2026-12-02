//! Local store of named builds. Each build is one XML file in a directory.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::AppError;

/// File extension of a saved build.
const EXTENSION: &str = "xml";
/// Longest build name in characters.
const MAX_NAME_CHARS: usize = 100;
/// Characters that file systems of the supported platforms reject.
const FORBIDDEN_CHARS: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// Saved builds in one directory. The directory is created when the first build is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedBuildsStore {
    dir: PathBuf,
}

/// Returns the trimmed name, or an error if it can leave the builds directory or is not portable.
fn validate_name(name: &str) -> Result<&str, AppError> {
    let trimmed = name.trim();
    let invalid = |reason: &str| AppError::InvalidInput(format!("build name {reason}"));
    if trimmed.is_empty() {
        return Err(invalid("is empty"));
    }
    if trimmed.chars().count() > MAX_NAME_CHARS {
        return Err(invalid("is too long"));
    }
    if trimmed.contains("..") || trimmed.starts_with('.') {
        return Err(invalid("cannot start with '.' or contain '..'"));
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || FORBIDDEN_CHARS.contains(&c))
    {
        return Err(invalid("contains a forbidden character"));
    }
    Ok(trimmed)
}

fn storage_error(action: &str, name: &str, err: &std::io::Error) -> AppError {
    if err.kind() == ErrorKind::NotFound && action != "save" {
        return AppError::Storage(format!("saved build '{name}' not found"));
    }
    AppError::Storage(format!("cannot {action} saved build '{name}': {err}"))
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

    fn path_of<'a>(&self, name: &'a str) -> Result<(PathBuf, &'a str), AppError> {
        let name = validate_name(name)?;
        Ok((self.dir.join(format!("{name}.{EXTENSION}")), name))
    }

    /// Lists the names of the saved builds in alphabetical order.
    ///
    /// # Errors
    ///
    /// Returns an error if the directory exists and cannot be read.
    pub fn list(&self) -> Result<Vec<String>, AppError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => {
                return Err(AppError::Storage(format!(
                    "cannot list saved builds: {err}"
                )));
            }
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && path.extension().is_some_and(|e| e == EXTENSION))
            .filter_map(|path| path.file_stem()?.to_str().map(str::to_owned))
            .filter(|name| validate_name(name).is_ok_and(|valid| valid == name))
            .collect();
        names.sort_unstable();
        Ok(names)
    }

    /// Writes the build XML under `name`. It replaces a saved build with the same name.
    ///
    /// # Errors
    ///
    /// Returns an error if the name is invalid or the file cannot be written.
    pub fn save(&self, name: &str, xml: &str) -> Result<(), AppError> {
        let (path, name) = self.path_of(name)?;
        fs::create_dir_all(&self.dir).map_err(|err| storage_error("save", name, &err))?;
        fs::write(path, xml).map_err(|err| storage_error("save", name, &err))
    }

    /// Reads the build XML saved under `name`.
    ///
    /// # Errors
    ///
    /// Returns an error if the name is invalid, no build has this name, or the file cannot be read.
    pub fn load(&self, name: &str) -> Result<String, AppError> {
        let (path, name) = self.path_of(name)?;
        fs::read_to_string(path).map_err(|err| storage_error("load", name, &err))
    }

    /// Deletes the build saved under `name`.
    ///
    /// # Errors
    ///
    /// Returns an error if the name is invalid, no build has this name, or the file cannot be
    /// deleted.
    pub fn delete(&self, name: &str) -> Result<(), AppError> {
        let (path, name) = self.path_of(name)?;
        fs::remove_file(path).map_err(|err| storage_error("delete", name, &err))
    }
}
