//! Keystone and class names extracted from passive tree files for the modifier parsers.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::Deserialize;

use super::{NodeKind, PassiveTreeData, read_bundle};

/// Keystone and character class names gathered from one or more passive trees.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeNames {
    /// Regular passive tree keystones (`group_id.is_some()`).
    pub keystones: BTreeSet<String>,
    /// Cluster jewel keystones (`group_id.is_none()`).
    pub cluster_keystones: BTreeSet<String>,
    /// Character class names (`classes[].name`).
    pub classes: BTreeSet<String>,
}

#[derive(Deserialize)]
struct RawTreeNames {
    #[serde(default)]
    classes: Vec<RawClassName>,
    #[serde(default)]
    nodes: Vec<RawNodeName>,
}

#[derive(Deserialize)]
struct RawClassName {
    name: String,
}

#[derive(Deserialize)]
struct RawNodeName {
    name: String,
    kind: NodeKind,
    #[serde(default)]
    group_id: Option<u32>,
}

impl TreeNames {
    /// Extracts keystone and class names from an already-loaded passive tree.
    #[must_use]
    pub fn from_tree(tree: &PassiveTreeData) -> Self {
        let mut names = Self::default();
        for class in &tree.classes {
            if !class.name.is_empty() {
                names.classes.insert(class.name.clone());
            }
        }
        for node in &tree.nodes {
            if node.kind == NodeKind::Keystone && !node.name.is_empty() {
                if node.group_id.is_some() {
                    names.keystones.insert(node.name.clone());
                } else {
                    names.cluster_keystones.insert(node.name.clone());
                }
            }
        }
        names
    }

    /// Reads only keystone and class names from a passive tree JSON file, skipping all other
    /// fields so historical trees stay cheap to scan.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or parsed as JSON.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let raw: RawTreeNames = read_bundle(path)?;
        let mut names = Self::default();
        for class in raw.classes {
            if !class.name.is_empty() {
                names.classes.insert(class.name);
            }
        }
        for node in raw.nodes {
            if node.kind == NodeKind::Keystone && !node.name.is_empty() {
                if node.group_id.is_some() {
                    names.keystones.insert(node.name);
                } else {
                    names.cluster_keystones.insert(node.name);
                }
            }
        }
        Ok(names)
    }

    /// Reads and merges keystone and class names from every tree file in `paths`, scanning in
    /// parallel when there are multiple files.
    ///
    /// # Errors
    ///
    /// Returns the first read or parse error encountered.
    pub fn from_paths(paths: &[PathBuf]) -> Result<Self, String> {
        if paths.is_empty() {
            return Ok(Self::default());
        }
        if paths.len() == 1 {
            return Self::from_path(&paths[0]);
        }
        let workers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(paths.len());
        let chunk_size = paths.len().div_ceil(workers);
        let chunks: Vec<Result<Self, String>> = std::thread::scope(|scope| {
            let handles: Vec<_> = paths
                .chunks(chunk_size)
                .map(|chunk| {
                    scope.spawn(move || {
                        let mut acc = Self::default();
                        for path in chunk {
                            acc.merge(Self::from_path(path)?);
                        }
                        Ok(acc)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| {
                    handle
                        .join()
                        .unwrap_or_else(|_| Err("tree name scanner panicked".to_owned()))
                })
                .collect()
        });
        let mut merged = Self::default();
        for chunk in chunks {
            merged.merge(chunk?);
        }
        Ok(merged)
    }

    /// Reads and merges keystone and class names from every `tree-<game>-*.json` file in `dir`.
    ///
    /// # Errors
    ///
    /// Returns an error if `dir` cannot be read or any tree file fails to parse.
    pub fn from_dir(game: Game, dir: &Path) -> Result<Self, String> {
        let prefix = format!("tree-{game}-");
        let entries =
            fs::read_dir(dir).map_err(|err| format!("failed to read {}: {err}", dir.display()))?;
        let mut paths: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file()
                    && path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.starts_with(&prefix))
                    && path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            })
            .collect();
        paths.sort();
        Self::from_paths(&paths)
    }

    /// Merges `other` into `self`. A keystone that appears with a group on any tree stays in
    /// `keystones` rather than `cluster_keystones`.
    pub fn merge(&mut self, other: Self) {
        self.keystones.extend(other.keystones);
        self.cluster_keystones.extend(other.cluster_keystones);
        self.cluster_keystones
            .retain(|name| !self.keystones.contains(name));
        self.classes.extend(other.classes);
    }
}
