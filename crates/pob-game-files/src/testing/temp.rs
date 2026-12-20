//! Temporary folders for tests.

use std::fs;
use std::io;
use std::path::PathBuf;

/// A new empty folder for one test, named by `name` and the process.
///
/// # Errors
///
/// Returns an error if the folder cannot be created.
pub fn temp_dir(name: &str) -> io::Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!("pob-game-files-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}
