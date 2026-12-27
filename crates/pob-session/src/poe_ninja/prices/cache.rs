//! The files of poe.ninja on the disk and in memory.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::settings::store::write_atomic;

/// The data of one answer of poe.ninja.
pub(super) struct Kept<T> {
    /// The version of the answer, for the next request.
    pub(super) etag: Option<String>,
    /// When poe.ninja last said that the data is current, in seconds since the Unix epoch.
    pub(super) checked: i64,
    pub(super) data: Arc<T>,
}

impl<T> Clone for Kept<T> {
    fn clone(&self) -> Self {
        Self {
            etag: self.etag.clone(),
            checked: self.checked,
            data: Arc::clone(&self.data),
        }
    }
}

/// [`Kept`] as the file on the disk.
#[derive(Serialize, Deserialize)]
struct SavedFile<T> {
    etag: Option<String>,
    checked: i64,
    data: T,
}

/// Files of one type, by path. Each file that the process used is also in memory, so a folder that
/// cannot be written does not cause more requests.
pub(super) struct FileCache<T> {
    files: HashMap<PathBuf, Kept<T>>,
}

impl<T> Default for FileCache<T> {
    fn default() -> Self {
        Self {
            files: HashMap::new(),
        }
    }
}

impl<T: Serialize + DeserializeOwned> FileCache<T> {
    /// The data of the file `path`. A file that is missing or damaged has none.
    pub(super) fn read(&mut self, path: &Path) -> Option<Kept<T>> {
        if let Some(kept) = self.files.get(path) {
            return Some(kept.clone());
        }
        let saved: SavedFile<T> = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        let kept = Kept {
            etag: saved.etag,
            checked: saved.checked,
            data: Arc::new(saved.data),
        };
        self.files.insert(path.to_path_buf(), kept.clone());
        Some(kept)
    }

    /// Keeps `kept` as the file `path`.
    pub(super) fn write(&mut self, path: &Path, kept: Kept<T>) {
        let saved = SavedFile {
            etag: kept.etag.clone(),
            checked: kept.checked,
            data: &*kept.data,
        };
        if let (Ok(json), Some(folder)) = (serde_json::to_vec(&saved), path.parent()) {
            // Without the file, the next start of the app gets the data again.
            let _ = std::fs::create_dir_all(folder).and_then(|()| write_atomic(path, &json));
        }
        self.files.insert(path.to_path_buf(), kept);
    }
}
