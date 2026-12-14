//! Compiled game data for one game.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_data_gen::constants::GameConstants;
use pob_data_gen::default_tree_version;
use pob_data_gen::display::DisplayData;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use crate::AppError;

/// Passive tree, game data, and constants of one game.
#[derive(Debug, Clone)]
pub struct GameBundle {
    /// Game the data belongs to.
    pub game: Game,
    /// Passive tree of the target tree version.
    pub tree: PassiveTreeData,
    /// Loaded passive trees keyed by version string (for example `3_28`, `0_5`).
    pub trees: BTreeMap<String, PassiveTreeData>,
    /// Base items, gems, and skills.
    pub data: GameDataBundle,
    /// Character, monster, and skill stat constants.
    pub constants: GameConstants,
    /// Rows of the sidebar and sections of the Calcs tab.
    pub display: DisplayData,
}

/// `version` written as `3_29`, for `3_29` or `3.29`.
pub(crate) fn normalize_version(version: &str) -> String {
    version.trim().replace('.', "_")
}

fn validate_game(game: Game, actual: Game, dir: &Path) -> Result<(), AppError> {
    if actual != game {
        return Err(AppError::Bundle(format!(
            "{game} data directory {} contains {actual} data",
            dir.display()
        )));
    }
    Ok(())
}

fn extra_tree_paths(game: Game, dir: &Path, default_file: &str) -> Result<Vec<PathBuf>, AppError> {
    let prefix = format!("tree-{game}-");
    let entries = fs::read_dir(dir)
        .map_err(|err| AppError::Bundle(format!("failed to read {}: {err}", dir.display())))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            let is_json = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
            path.is_file()
                && is_json
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name != default_file && name.starts_with(&prefix))
        })
        .collect();
    paths.sort();
    Ok(paths)
}

impl GameBundle {
    /// Loads `tree-<game>-<version>.json`, `game-data-<game>.json`, `constants-<game>.json`, and
    /// `display-<game>.json` from `dir`.
    ///
    /// Also loads the other `tree-<game>-<version>.json` files in `dir`, for builds of other
    /// tree versions.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Bundle`] if a required file is missing or invalid, or if a file
    /// belongs to another game.
    pub fn load_from_dir(game: Game, dir: &Path) -> Result<Self, AppError> {
        let default_file = format!("tree-{game}-{}.json", default_tree_version(game));
        let tree_path = dir.join(&default_file);
        let data_path = dir.join(format!("game-data-{game}.json"));
        let constants_path = dir.join(format!("constants-{game}.json"));

        let tree = PassiveTreeData::from_path(&tree_path).map_err(AppError::Bundle)?;
        let data = GameDataBundle::from_path(&data_path).map_err(AppError::Bundle)?;
        let constants =
            GameConstants::from_path(game, &constants_path).map_err(AppError::Bundle)?;

        let display = DisplayData::from_path(&dir.join(format!("display-{game}.json")))
            .map_err(AppError::Bundle)?;

        for actual in [tree.game, data.game, display.game] {
            validate_game(game, actual, dir)?;
        }

        let mut trees = BTreeMap::new();
        trees.insert(normalize_version(&tree.tree_version), tree.clone());
        for path in extra_tree_paths(game, dir, &default_file)? {
            let extra = PassiveTreeData::from_path(&path).map_err(AppError::Bundle)?;
            validate_game(game, extra.game, dir)?;
            trees.insert(normalize_version(&extra.tree_version), extra);
        }

        Ok(Self {
            game,
            tree,
            trees,
            data,
            constants,
            display,
        })
    }

    /// Returns the passive tree of `version`, written as `3_29` or `3.29`. A build without a
    /// version uses the target tree.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::UnknownTreeVersion`] if the tree of `version` is not loaded.
    pub fn tree_for_version(&self, version: Option<&str>) -> Result<&PassiveTreeData, AppError> {
        let Some(version) = version.map(normalize_version).filter(|v| !v.is_empty()) else {
            return Ok(&self.tree);
        };
        self.trees
            .get(&version)
            .ok_or_else(|| AppError::UnknownTreeVersion {
                game: self.game,
                version,
                available: self.trees.keys().cloned().collect(),
            })
    }
}
