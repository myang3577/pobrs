//! The parity corpus and the exported game data, found as `tools/parity/check.sh` finds them.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use pob_app::{AppState, GameBundle};
use pob_core::Game;

/// Data directory relative to a checkout.
const DATA: &str = "src-tauri/resources/data";

/// The corpus root and the data directory, or `None` when one of them is missing.
fn inputs() -> Option<&'static (PathBuf, PathBuf)> {
    static INPUTS: OnceLock<Option<(PathBuf, PathBuf)>> = OnceLock::new();
    INPUTS
        .get_or_init(|| {
            let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let output = Command::new("git")
                .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
                .current_dir(&repository)
                .output()
                .ok()?;
            let common = PathBuf::from(String::from_utf8(output.stdout).ok()?.trim());
            let main = common.parent()?;
            let corpus = main.parent()?.join("pobrs-parity");
            let data = [repository.join(DATA), main.join(DATA)]
                .into_iter()
                .find(|dir| dir.is_dir())?;
            corpus.is_dir().then_some((corpus, data))
        })
        .as_ref()
}

/// The game data of `game`, loaded once for all tests.
fn bundle(game: Game, data: &Path) -> Result<&'static GameBundle, String> {
    static BUNDLES: [OnceLock<Result<GameBundle, String>>; 2] = [OnceLock::new(), OnceLock::new()];
    let index = usize::from(game == Game::Poe2);
    BUNDLES[index]
        .get_or_init(|| GameBundle::load_from_dir(game, data).map_err(|error| error.to_string()))
        .as_ref()
        .map_err(Clone::clone)
}

/// A state with the corpus build `name` of `game` imported, or `None` without the corpus or the
/// data.
pub(crate) fn build(
    game: Game,
    name: &str,
) -> Result<Option<AppState>, Box<dyn std::error::Error>> {
    let Some((corpus, data)) = inputs() else {
        return Ok(None);
    };
    let xml = std::fs::read_to_string(corpus.join(format!("{game}/builds/{name}.xml")))?;
    let mut state = AppState::new();
    state.load_bundle(bundle(game, data)?.clone());
    state.import_build(&xml)?;
    Ok(Some(state))
}
