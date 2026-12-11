//! List of the saved builds and folders, with the character of each build.

use std::fs;
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::time::UNIX_EPOCH;

use pob_core::Game;
use serde::Serialize;

use super::files::is_regular_file;
use super::path::{EXTENSION, validate_name};
use crate::AppError;

/// Bytes of a build file that the list reads, like upstream `ReadBuildHeader`.
const HEADER_BYTES: u64 = 2048;

/// A saved build in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavedBuildEntry {
    /// Path of the build, for example `Leveling/My build`.
    pub path: String,
    /// Game of the build. `None` when the file is not a build.
    pub game: Option<Game>,
    /// Character level.
    pub level: Option<u32>,
    /// Class name.
    pub class_name: Option<String>,
    /// Ascendancy name.
    pub ascend_class_name: Option<String>,
    /// Time of the last change, in milliseconds after 1970.
    pub modified: Option<u64>,
}

/// A folder of saved builds in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavedFolderEntry {
    /// Path of the folder, for example `Leveling/Acts`.
    pub path: String,
    /// Time of the last change, in milliseconds after 1970.
    pub modified: Option<u64>,
}

/// All saved builds and folders. The order is that of the paths.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct SavedBuildList {
    /// The builds of all folders.
    pub builds: Vec<SavedBuildEntry>,
    /// The folders, with the folders inside them.
    pub folders: Vec<SavedFolderEntry>,
}

fn modified_time(path: &Path) -> Option<u64> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    let age = modified.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(age.as_millis()).ok()
}

/// The value of an attribute of the `<Build>` tag, like the patterns of upstream.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let (value, _) = tag[start..].split_once('"')?;
    (!value.is_empty()).then(|| value.to_owned())
}

/// The `<Build>` tag in the first bytes of a build file.
fn build_tag(header: &str) -> Option<&str> {
    let start = header
        .match_indices("<Build")
        .map(|(start, _)| start)
        .find(|start| header[start + "<Build".len()..].starts_with(char::is_whitespace))?;
    let (tag, _) = header[start..].split_once('>')?;
    Some(tag)
}

fn game_of(header: &str) -> Option<Game> {
    if header.contains("<PathOfBuilding2") {
        Some(Game::Poe2)
    } else if header.contains("<PathOfBuilding") {
        Some(Game::Poe1)
    } else {
        None
    }
}

fn read_build(file: &Path, path: String) -> SavedBuildEntry {
    let mut bytes = Vec::new();
    // A file that cannot be read stays in the list, so the user sees it.
    let _ = fs::File::open(file).and_then(|f| f.take(HEADER_BYTES).read_to_end(&mut bytes));
    let header = String::from_utf8_lossy(&bytes).replace(['\n', '\t', '\r'], " ");
    let tag = build_tag(&header).unwrap_or_default();
    SavedBuildEntry {
        path,
        game: game_of(&header),
        level: attribute(tag, "level").and_then(|level| level.parse().ok()),
        class_name: attribute(tag, "className"),
        ascend_class_name: attribute(tag, "ascendClassName").filter(|name| name != "None"),
        modified: modified_time(file),
    }
}

impl SavedBuildList {
    /// Adds the builds and folders in `dir`, whose path is `prefix`, and in its folders. It does
    /// not follow symlinks.
    fn add_dir(&mut self, dir: &Path, prefix: &str) -> std::io::Result<()> {
        for entry in fs::read_dir(dir)?.filter_map(Result::ok) {
            let file = entry.path();
            let name_of = |name: Option<&std::ffi::OsStr>| name?.to_str().map(str::to_owned);
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                let Some(name) = name_of(file.file_name()) else {
                    continue;
                };
                if validate_name("folder", &name).is_err() {
                    continue;
                }
                let path = format!("{prefix}{name}");
                let inner = format!("{path}/");
                self.folders.push(SavedFolderEntry {
                    path,
                    modified: modified_time(&file),
                });
                // A folder that cannot be read is an empty folder of the list.
                let _ = self.add_dir(&file, &inner);
            } else if is_regular_file(&file) && file.extension().is_some_and(|e| e == EXTENSION) {
                let Some(name) = name_of(file.file_stem()) else {
                    continue;
                };
                if validate_name("build", &name).is_ok() {
                    self.builds
                        .push(read_build(&file, format!("{prefix}{name}")));
                }
            }
        }
        Ok(())
    }

    /// Reads the builds directory. A missing directory has no builds.
    pub(super) fn read(dir: &Path) -> Result<Self, AppError> {
        let mut list = Self::default();
        match list.add_dir(dir, "") {
            Err(err) if err.kind() != ErrorKind::NotFound => Err(AppError::Storage(format!(
                "cannot list saved builds: {err}"
            ))),
            _ => {
                list.builds.sort_unstable_by(|a, b| a.path.cmp(&b.path));
                list.folders.sort_unstable_by(|a, b| a.path.cmp(&b.path));
                Ok(list)
            }
        }
    }
}
