use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::json;

use crate::desktop_tree;

/// Returns synthetic game tables for desktop session tests.
///
/// # Errors
///
/// Returns an error if the data fixture fails to deserialize.
pub fn desktop_game_data(game: Game) -> Result<GameDataBundle, serde_json::Error> {
    serde_json::from_value(crate::complete_game_data(json!({
        "timeless_index": {"size": 0, "size_notable": 0, "local_to_global": [], "nodes": [{"id": 1, "index": 0, "size": 0}]},
        "bases": [], "gems": [], "skills": [], "upstream_commit": "test", "game": game
    })))
}

static FIXTURE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Temporary files for a desktop test. Drop removes the directory.
pub struct DesktopFixture {
    root: PathBuf,
}

impl DesktopFixture {
    /// Creates a temporary directory for a desktop test.
    ///
    /// # Errors
    ///
    /// Returns an error if the directory cannot be created.
    pub fn new(label: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let seq = FIXTURE_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "pobrs_desktop_test_{label}_{}_{seq}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    /// Returns the root of the temporary test directory.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Writes synthetic game data under the named subdirectory.
    ///
    /// # Errors
    ///
    /// Returns an error if the data cannot be written.
    pub fn write_game_data(
        &self,
        game: Game,
        name: &str,
    ) -> Result<PathBuf, Box<dyn std::error::Error>> {
        self.write_game_data_with_tree(name, &desktop_tree(game)?, &desktop_game_data(game)?)
    }

    /// Writes the supplied tree and game data under the named subdirectory.
    ///
    /// # Errors
    ///
    /// Returns an error if the data cannot be written.
    pub fn write_game_data_with_tree(
        &self,
        name: &str,
        tree: &PassiveTreeData,
        data: &GameDataBundle,
    ) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let game = tree.game;
        let dir = self.root.join(name);
        std::fs::create_dir_all(&dir)?;
        let tree_file = format!("tree-{game}-{}.json", tree.tree_version);
        let data_file = format!("game-data-{game}.json");
        std::fs::write(dir.join(tree_file), serde_json::to_vec(tree)?)?;
        std::fs::write(dir.join(data_file), serde_json::to_vec(data)?)?;
        crate::write_data_files(game, &dir)?;
        Ok(dir)
    }
}

impl Drop for DesktopFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Writes an asset file under the fixture's game asset directory.
///
/// # Errors
///
/// Returns an error if the directories or file cannot be written.
pub fn write_desktop_asset(
    data_dir: &Path,
    game: Game,
    rel_path: &str,
    bytes: &[u8],
) -> std::io::Result<()> {
    let target = data_dir
        .join("assets")
        .join(game.to_string())
        .join(rel_path);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(target, bytes)
}
