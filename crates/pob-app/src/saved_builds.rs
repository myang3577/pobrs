//! Local store of named builds. Each build is one XML file in a directory.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::AppError;

/// File extension of a saved build.
const EXTENSION: &str = "xml";
/// Longest build file name in UTF-8 bytes (`NAME_MAX` of common file systems).
const MAX_FILE_NAME_BYTES: usize = 255;
/// Device names that Windows reserves in every directory, with or without an extension.
const WINDOWS_RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
/// Counter that makes the temporary file names of one process unique.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
/// Maximum attempts to open a fresh temporary file when stale `.tmp-*` files exist.
const MAX_TEMP_ATTEMPTS: usize = 16;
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
    if trimmed.len() + 1 + EXTENSION.len() > MAX_FILE_NAME_BYTES {
        return Err(invalid("is too long"));
    }
    if is_windows_reserved(trimmed) {
        return Err(invalid("is a reserved device name"));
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

/// Returns true if the part before the first '.' is a Windows device name, such as `CON.foo`.
fn is_windows_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let upper = stem.to_ascii_uppercase();
    let numbered = |prefix: &str| {
        upper
            .strip_prefix(prefix)
            .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
    };
    WINDOWS_RESERVED.contains(&upper.as_str()) || numbered("COM") || numbered("LPT")
}

/// Returns true if `path` is a regular file and not a symlink.
fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| !meta.file_type().is_symlink() && meta.is_file())
}

fn require_regular_file(path: &Path, name: &str) -> Result<(), AppError> {
    if !is_regular_file(path) {
        return Err(AppError::Storage(format!(
            "saved build '{name}' not found or is not a regular file"
        )));
    }
    Ok(())
}

fn open_unique_temp_from(dir: &Path, counter: &AtomicU64) -> std::io::Result<(PathBuf, fs::File)> {
    let pid = std::process::id();
    for attempt in 0..MAX_TEMP_ATTEMPTS {
        let unique = counter.fetch_add(1, Ordering::Relaxed);
        let temp = dir.join(format!(".tmp-{pid}-{unique}.{EXTENSION}"));
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => return Ok((temp, file)),
            Err(err)
                if err.kind() == ErrorKind::AlreadyExists && attempt + 1 < MAX_TEMP_ATTEMPTS => {}
            Err(err) => return Err(err),
        }
    }
    Err(std::io::Error::new(
        ErrorKind::AlreadyExists,
        "exhausted temporary file attempts",
    ))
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
            .filter(|path| {
                is_regular_file(path) && path.extension().is_some_and(|e| e == EXTENSION)
            })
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
        self.write_atomically(&path, xml)
            .map_err(|err| storage_error("save", name, &err))
    }

    /// Writes the build XML under a name that no saved build has.
    ///
    /// # Errors
    ///
    /// Returns an error if the name is invalid or taken, or the file cannot be written.
    pub fn save_new(&self, name: &str, xml: &str) -> Result<(), AppError> {
        let (path, name) = self.path_of(name)?;
        if fs::symlink_metadata(&path).is_ok() {
            return Err(AppError::Storage(format!(
                "A saved build named '{name}' already exists. Use another name, or delete that \
                 build first."
            )));
        }
        self.save(name, xml)
    }

    /// Writes to a temporary file and renames it. A failure never truncates `path`, and the
    /// rename replaces a symlink at `path` instead of following it.
    fn write_atomically(&self, path: &Path, xml: &str) -> std::io::Result<()> {
        self.write_atomically_with_counter(path, xml, &TEMP_COUNTER)
    }

    pub(crate) fn write_atomically_with_counter(
        &self,
        path: &Path,
        xml: &str,
        counter: &AtomicU64,
    ) -> std::io::Result<()> {
        let (temp, mut file) = open_unique_temp_from(&self.dir, counter)?;
        let result = (|| {
            file.write_all(xml.as_bytes())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, path)
        })();
        if result.is_err() {
            // Best effort: only runs after `open_unique_temp_from` created `temp`.
            let _ = fs::remove_file(&temp);
        }
        result
    }

    /// Reads the build XML saved under `name`.
    ///
    /// # Errors
    ///
    /// Returns an error if the name is invalid, no build has this name, or the file cannot be read.
    pub fn load(&self, name: &str) -> Result<String, AppError> {
        let (path, name) = self.path_of(name)?;
        require_regular_file(&path, name)?;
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
        require_regular_file(&path, name)?;
        fs::remove_file(path).map_err(|err| storage_error("delete", name, &err))
    }
}
