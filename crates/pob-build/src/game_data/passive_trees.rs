//! The passive trees of one game by version. A tree of a data file loads when a build first needs
//! it, as upstream `main:LoadTree` loads a version on demand, so that the many old trees cost no
//! time and memory until a build uses them.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

use pob_core::Game;
use pob_data_gen::tree::{AtlasTreeData, AtlasVariant, PassiveTreeData};

use super::atlas_trees::AtlasTrees;

/// A tree, or the file that it loads from.
#[derive(Debug, Clone)]
struct Entry {
    /// The game, the version, and the path of the data file.
    file: Option<(Game, String, PathBuf)>,
    tree: OnceLock<Result<PassiveTreeData, String>>,
}

impl Entry {
    fn loaded(tree: PassiveTreeData) -> Self {
        Self {
            file: None,
            tree: OnceLock::from(Ok(tree)),
        }
    }

    fn get(&self) -> Result<&PassiveTreeData, &str> {
        self.tree
            .get_or_init(|| {
                let (game, version, path) = self
                    .file
                    .as_ref()
                    .ok_or_else(|| "passive tree has no data file".to_owned())?;
                let tree = PassiveTreeData::from_path(path)?;
                if tree.game != *game || tree.tree_version != *version {
                    return Err(format!(
                        "{} contains the {} tree {}",
                        path.display(),
                        tree.game,
                        tree.tree_version
                    ));
                }
                Ok(tree)
            })
            .as_ref()
            .map_err(String::as_str)
    }
}

/// The passive trees of one game, keyed by version (for example `3_28` or `0_5`), and lazy
/// `PoE 1` Atlas trees keyed by `(version, variant)`.
#[derive(Debug, Clone, Default)]
pub struct PassiveTrees {
    entries: BTreeMap<String, Entry>,
    atlas: AtlasTrees,
}

impl PassiveTrees {
    /// Adds the tree of `version` from the data file at `path`. It loads on its first use.
    pub fn insert_file(&mut self, game: Game, version: String, path: PathBuf) {
        let entry = Entry {
            file: Some((game, version.clone(), path)),
            tree: OnceLock::new(),
        };
        self.entries.insert(version, entry);
    }

    /// Adds `tree` as the tree of `version`.
    pub fn insert(&mut self, version: String, tree: PassiveTreeData) {
        self.entries.insert(version, Entry::loaded(tree));
    }

    /// The tree of `version`, loaded from its file on the first call. `None` when there is no
    /// tree of `version`.
    ///
    /// # Errors
    ///
    /// The inner result is an error if the data file cannot be read, is not a valid tree, or
    /// belongs to another game.
    #[must_use]
    pub fn get(&self, version: &str) -> Option<Result<&PassiveTreeData, &str>> {
        self.entries.get(version).map(Entry::get)
    }

    /// Whether there is a tree of `version`. The tree does not load.
    #[must_use]
    pub fn contains(&self, version: &str) -> bool {
        self.entries.contains_key(version)
    }

    /// The versions, in key order.
    pub fn versions(&self) -> impl Iterator<Item = &String> {
        self.entries.keys()
    }

    /// The number of versions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there is no tree.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Removes every tree, including any Atlas trees.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.atlas.clear();
    }

    /// Registers an Atlas passive tree file for `(version, variant)`. It loads on first use.
    pub fn insert_atlas_file(
        &mut self,
        game: Game,
        version: String,
        variant: AtlasVariant,
        path: PathBuf,
    ) {
        self.atlas.insert_file(game, version, variant, path);
    }

    /// Inserts an already-loaded Atlas passive tree for `(version, variant)`.
    pub fn insert_atlas(&mut self, version: String, variant: AtlasVariant, tree: AtlasTreeData) {
        self.atlas.insert(version, variant, tree);
    }

    /// Returns the Atlas passive tree for `(version, variant)`, loading it on first access.
    ///
    /// # Errors
    ///
    /// The inner result is an error if the file cannot be read, is invalid JSON, or does not match
    /// the expected game, version, or variant.
    #[must_use]
    pub fn atlas(
        &self,
        version: &str,
        variant: AtlasVariant,
    ) -> Option<Result<&AtlasTreeData, &str>> {
        self.atlas.get(version, variant)
    }

    /// Returns whether an Atlas passive tree is registered for `(version, variant)` without
    /// loading it.
    #[must_use]
    pub fn contains_atlas(&self, version: &str, variant: AtlasVariant) -> bool {
        self.atlas.contains(version, variant)
    }

    /// Iterates over all registered Atlas `(version, variant)` keys in sorted order.
    pub fn atlas_versions(&self) -> impl Iterator<Item = (&str, AtlasVariant)> {
        self.atlas.versions()
    }

    /// The trees that have loaded, to change them.
    pub fn loaded_mut(&mut self) -> impl Iterator<Item = &mut PassiveTreeData> {
        self.entries
            .values_mut()
            .filter_map(|entry| entry.tree.get_mut()?.as_mut().ok())
    }
}

impl FromIterator<(String, PassiveTreeData)> for PassiveTrees {
    fn from_iter<I: IntoIterator<Item = (String, PassiveTreeData)>>(iter: I) -> Self {
        let mut trees = Self::default();
        trees.extend(iter);
        trees
    }
}

impl Extend<(String, PassiveTreeData)> for PassiveTrees {
    fn extend<I: IntoIterator<Item = (String, PassiveTreeData)>>(&mut self, iter: I) {
        for (version, tree) in iter {
            self.insert(version, tree);
        }
    }
}

impl IntoIterator for PassiveTrees {
    type Item = (String, PassiveTreeData);
    type IntoIter = std::vec::IntoIter<Self::Item>;

    /// The trees that have loaded.
    fn into_iter(self) -> Self::IntoIter {
        self.entries
            .into_iter()
            .filter_map(|(version, entry)| Some((version, entry.tree.into_inner()?.ok()?)))
            .collect::<Vec<_>>()
            .into_iter()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use pob_core::Game;

    use super::PassiveTrees;
    use crate::tests::{TempDir, tree_fixture};

    #[test]
    fn a_tree_file_loads_on_its_first_use() -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new("passive_trees_lazy")?;
        let path = dir.0.join("tree-poe1-3_10.json");
        let tree = tree_fixture(Game::Poe1, "3_10", "Witch", "+10 to Intelligence");
        fs::write(&path, serde_json::to_string(&tree)?)?;
        let mut trees = PassiveTrees::default();
        trees.insert_file(Game::Poe1, "3_10".to_owned(), path.clone());
        trees.insert_file(Game::Poe2, "0_1".to_owned(), path.clone());
        fs::remove_file(&path)?;
        assert!(
            trees.get("3_10").is_some_and(|tree| tree.is_err()),
            "the file loads on the first use, not when it is added"
        );

        let mut trees = PassiveTrees::default();
        fs::write(&path, serde_json::to_string(&tree)?)?;
        trees.insert_file(Game::Poe1, "3_10".to_owned(), path.clone());
        trees.insert_file(Game::Poe2, "0_1".to_owned(), path);
        let loaded = trees.get("3_10").ok_or("no 3_10")??;
        assert_eq!(loaded.tree_version, "3_10");
        let other_game = trees.get("0_1").ok_or("no 0_1")?.err().unwrap_or_default();
        assert!(
            other_game.ends_with("contains the poe1 tree 3_10"),
            "{other_game}"
        );
        assert!(trees.get("3_9").is_none());
        Ok(())
    }
}
