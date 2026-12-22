//! Compiled game data for one game.

mod atlas_trees;
mod keywords;
mod passive_trees;
pub(crate) mod tree_versions;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pob_core::Game;
use pob_core::keywords::KeywordGlossary;
use pob_data_gen::constants::GameConstants;
use pob_data_gen::display::DisplayData;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{AtlasTreeData, AtlasVariant, PassiveTreeData, TreeNames};
use pob_data_gen::{default_atlas_tree_version, default_tree_version};

use self::atlas_trees::atlas_tree_paths;
use self::keywords::load_keywords;
pub use self::passive_trees::PassiveTrees;
use crate::BuildError;

/// Game-specific modifier parser built from the loaded game data and passive tree names.
///
/// Cloning is cheap and shares the parser's name tables and parse cache.
#[derive(Debug, Clone)]
pub enum GameModParser {
    /// `PoE` 1 modifier parser.
    Poe1(pob_poe1::mod_parser::ModParser),
    /// `PoE` 2 modifier parser.
    Poe2(pob_poe2::mod_parser::ModParser),
}

impl GameModParser {
    /// Builds a modifier parser for `game` with no game-data names, for parsing item text before
    /// game data is loaded.
    #[must_use]
    pub fn empty(game: Game) -> Self {
        match game {
            Game::Poe1 => Self::Poe1(pob_poe1::mod_parser::ModParser::empty()),
            Game::Poe2 => Self::Poe2(pob_poe2::mod_parser::ModParser::empty()),
        }
    }

    /// Builds a modifier parser for the game of `constants` from `data`, merged passive tree names
    /// `trees`, and `constants`.
    #[must_use]
    pub fn new(data: &GameDataBundle, trees: &TreeNames, constants: &GameConstants) -> Self {
        match constants {
            GameConstants::Poe1(_) => Self::Poe1(pob_poe1::mod_parser::ModParser::new(data, trees)),
            GameConstants::Poe2(constants) => {
                Self::Poe2(pob_poe2::mod_parser::ModParser::new(data, trees, constants))
            }
        }
    }

    /// Builds a modifier parser for the game of `constants` from `data`, a single passive tree,
    /// and `constants`.
    #[must_use]
    pub fn from_tree(
        data: &GameDataBundle,
        tree: &PassiveTreeData,
        constants: &GameConstants,
    ) -> Self {
        Self::new(data, &tree.parser_names(), constants)
    }

    /// Game this parser belongs to.
    #[must_use]
    pub const fn game(&self) -> Game {
        match self {
            Self::Poe1(_) => Game::Poe1,
            Self::Poe2(_) => Game::Poe2,
        }
    }

    /// Returns the `PoE` 1 parser or a game mismatch error.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::GameData`] if this parser belongs to `PoE` 2.
    pub fn poe1(&self) -> Result<&pob_poe1::mod_parser::ModParser, BuildError> {
        match self {
            Self::Poe1(parser) => Ok(parser),
            Self::Poe2(_) => Err(BuildError::GameData(
                "expected PoE 1 modifier parser, found PoE 2".to_owned(),
            )),
        }
    }

    /// Returns the `PoE` 2 parser or a game mismatch error.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::GameData`] if this parser belongs to `PoE` 1.
    pub fn poe2(&self) -> Result<&pob_poe2::mod_parser::ModParser, BuildError> {
        match self {
            Self::Poe2(parser) => Ok(parser),
            Self::Poe1(_) => Err(BuildError::GameData(
                "expected PoE 2 modifier parser, found PoE 1".to_owned(),
            )),
        }
    }
}

/// Passive tree, game data, constants, keyword glossary, and modifier parser of one game.
#[derive(Debug, Clone)]
pub struct GameData {
    /// Game the data belongs to.
    pub game: Game,
    /// Passive tree of the target tree version.
    pub tree: PassiveTreeData,
    /// Passive trees keyed by version string (for example `3_28`, `0_5`). Each tree loads when a
    /// build first needs it.
    pub trees: PassiveTrees,
    /// Base items, gems, and skills.
    pub data: GameDataBundle,
    /// Character, monster, and skill stat constants.
    pub constants: GameConstants,
    /// Rows of the sidebar and sections of the Calcs tab.
    pub display: DisplayData,
    /// Keyword definitions, and the aliases that mark keywords in text.
    pub keywords: Arc<KeywordGlossary>,
    /// Modifier parser built from `data` and all committed passive trees of `game`.
    pub mod_parser: GameModParser,
}

/// `version` written as `3_29`, for `3_29` or `3.29`.
pub(crate) fn normalize_version(version: &str) -> String {
    version.trim().replace('.', "_")
}

fn validate_game(game: Game, actual: Game, dir: &Path) -> Result<(), BuildError> {
    if actual != game {
        return Err(BuildError::GameData(format!(
            "{game} data directory {} contains {actual} data",
            dir.display()
        )));
    }
    Ok(())
}

/// Lists `<prefix><stem>.json` files in `dir`, returning sorted `(stem, path)` pairs.
pub(super) fn prefixed_json_files(
    dir: &Path,
    prefix: &str,
) -> Result<Vec<(String, PathBuf)>, BuildError> {
    let entries = fs::read_dir(dir)
        .map_err(|err| BuildError::GameData(format!("failed to read {}: {err}", dir.display())))?;
    let mut paths: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?;
            let stem = name.strip_prefix(prefix)?.strip_suffix(".json")?;
            Some((stem.to_owned(), path))
        })
        .collect();
    paths.sort();
    Ok(paths)
}

/// The version and path of each `tree-<game>-<version>.json` file in `dir` except `default_file`.
fn extra_tree_paths(
    game: Game,
    dir: &Path,
    default_file: &str,
) -> Result<Vec<(String, PathBuf)>, BuildError> {
    let prefix = format!("tree-{game}-");
    let mut paths: Vec<(String, PathBuf)> = prefixed_json_files(dir, &prefix)?
        .into_iter()
        .filter(|(_, path)| path.file_name().and_then(|n| n.to_str()) != Some(default_file))
        .map(|(version, path)| (normalize_version(&version), path))
        .collect();
    paths.sort();
    Ok(paths)
}

impl GameData {
    /// Loads `tree-<game>-<version>.json`, `game-data-<game>.json`, `constants-<game>.json`,
    /// `display-<game>.json`, and `keywords-<game>.json` from `dir`.
    ///
    /// The other `tree-<game>-<version>.json` files in `dir` are the trees of builds of other
    /// versions. Each loads when a build first needs it.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::GameData`] if a required file is missing or invalid, or if a file
    /// belongs to another game.
    pub fn load_from_dir(game: Game, dir: &Path) -> Result<Self, BuildError> {
        let default_file = format!("tree-{game}-{}.json", default_tree_version(game));
        let tree_path = dir.join(&default_file);
        let data_path = dir.join(format!("game-data-{game}.json"));
        let constants_path = dir.join(format!("constants-{game}.json"));

        let tree = PassiveTreeData::from_path(&tree_path).map_err(BuildError::GameData)?;
        let data = GameDataBundle::from_path(&data_path).map_err(BuildError::GameData)?;
        let constants =
            GameConstants::from_path(game, &constants_path).map_err(BuildError::GameData)?;

        let display = DisplayData::from_path(&dir.join(format!("display-{game}.json")))
            .map_err(BuildError::GameData)?;
        let keywords = load_keywords(game, dir)?;

        for actual in [tree.game, data.game, display.game, keywords.game()] {
            validate_game(game, actual, dir)?;
        }

        let extra_trees = extra_tree_paths(game, dir, &default_file)?;
        let extra_paths: Vec<PathBuf> = extra_trees.iter().map(|(_, path)| path.clone()).collect();
        let mut tree_names = tree.parser_names();
        tree_names.merge(TreeNames::from_paths(&extra_paths).map_err(BuildError::GameData)?);
        let mod_parser = GameModParser::new(&data, &tree_names, &constants);

        let mut trees = PassiveTrees::default();
        trees.insert(normalize_version(&tree.tree_version), tree.clone());
        for (version, path) in extra_trees {
            trees.insert_file(game, version, path);
        }
        for (version, variant, path) in atlas_tree_paths(game, dir)? {
            trees.insert_atlas_file(game, version, variant, path);
        }

        Ok(Self {
            game,
            tree,
            trees,
            data,
            constants,
            display,
            keywords: Arc::new(keywords),
            mod_parser,
        })
    }

    /// Returns the `PoE` 1 modifier parser or a game mismatch error.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::GameData`] if this bundle belongs to `PoE` 2.
    pub fn poe1_parser(&self) -> Result<&pob_poe1::mod_parser::ModParser, BuildError> {
        self.mod_parser.poe1()
    }

    /// Returns the `PoE` 2 modifier parser or a game mismatch error.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::GameData`] if this bundle belongs to `PoE` 1.
    pub fn poe2_parser(&self) -> Result<&pob_poe2::mod_parser::ModParser, BuildError> {
        self.mod_parser.poe2()
    }

    /// Returns the passive tree of `version`, written as `3_29` or `3.29`. A build without a
    /// version uses the target tree.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::UnknownTreeVersion`] if there is no tree of `version`, and
    /// [`BuildError::GameData`] if its data file does not load.
    pub fn tree_for_version(&self, version: Option<&str>) -> Result<&PassiveTreeData, BuildError> {
        let Some(version) = version.map(normalize_version).filter(|v| !v.is_empty()) else {
            return Ok(&self.tree);
        };
        match self.trees.get(&version) {
            Some(tree) => tree.map_err(|err| BuildError::GameData(err.to_owned())),
            None => Err(BuildError::UnknownTreeVersion {
                game: self.game,
                version,
                available: self.trees.versions().cloned().collect(),
            }),
        }
    }

    /// Returns the Atlas passive tree for `version` (written as `3_30` or `3.30`) and `variant`,
    /// loading it lazily on first access. When `version` is `None` or empty, uses the game's
    /// default Atlas tree version.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::UnknownTreeVersion`] if no matching Atlas tree exists, and
    /// [`BuildError::GameData`] if its data file fails to load.
    pub fn atlas_tree(
        &self,
        version: Option<&str>,
        variant: AtlasVariant,
    ) -> Result<&AtlasTreeData, BuildError> {
        let resolved = match version.map(normalize_version).filter(|v| !v.is_empty()) {
            Some(version) => version,
            None => default_atlas_tree_version(self.game)
                .map(str::to_owned)
                .ok_or_else(|| BuildError::UnknownTreeVersion {
                    game: self.game,
                    version: format!("default{}", variant.file_suffix()),
                    available: Vec::new(),
                })?,
        };
        match self.trees.atlas(&resolved, variant) {
            Some(tree) => tree.map_err(|err| BuildError::GameData(err.to_owned())),
            None => Err(BuildError::UnknownTreeVersion {
                game: self.game,
                version: format!("{resolved}{}", variant.file_suffix()),
                available: self
                    .trees
                    .atlas_versions()
                    .map(|(v, var)| format!("{v}{}", var.file_suffix()))
                    .collect(),
            }),
        }
    }

    /// Returns all discovered Atlas passive tree `(version, variant)` keys in sorted order.
    #[must_use]
    pub fn atlas_tree_versions(&self) -> Vec<(String, AtlasVariant)> {
        self.trees
            .atlas_versions()
            .map(|(version, variant)| (version.to_owned(), variant))
            .collect()
    }
}
