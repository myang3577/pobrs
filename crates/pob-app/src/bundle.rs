//! Compiled game data for one game.

use std::path::Path;

use pob_core::Game;
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::default_tree_version;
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
    /// Base items, gems, and skills.
    pub data: GameDataBundle,
    /// Character, monster, and skill stat constants. Absent when the file is not exported.
    pub constants: Option<GameConstantsBundle>,
}

impl GameBundle {
    /// Loads `tree-<game>-<version>.json`, `game-data-<game>.json`, and, if it exists,
    /// `constants-<game>.json` from `dir`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Bundle`] if a required file is missing or invalid, or if a file
    /// belongs to another game.
    pub fn load_from_dir(game: Game, dir: &Path) -> Result<Self, AppError> {
        let tree_path = dir.join(format!("tree-{game}-{}.json", default_tree_version(game)));
        let data_path = dir.join(format!("game-data-{game}.json"));
        let constants_path = dir.join(format!("constants-{game}.json"));

        let tree = PassiveTreeData::from_path(&tree_path).map_err(AppError::Bundle)?;
        let data = GameDataBundle::from_path(&data_path).map_err(AppError::Bundle)?;
        let constants = constants_path
            .is_file()
            .then(|| GameConstantsBundle::from_path(&constants_path).map_err(AppError::Bundle))
            .transpose()?;

        let games = [tree.game, data.game]
            .into_iter()
            .chain(constants.as_ref().map(|c| c.game));
        if let Some(other) = games.into_iter().find(|&g| g != game) {
            return Err(AppError::Bundle(format!(
                "{game} data directory {} contains {other} data",
                dir.display()
            )));
        }
        Ok(Self {
            game,
            tree,
            data,
            constants,
        })
    }
}
