//! Cold load timing of the game data and loading of the corpus builds.

use std::fs;
use std::path::Path;
use std::time::Instant;

use pob_app::GameBundle;
use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::default_tree_version;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use crate::verify::list_builds;

/// Elapsed milliseconds since `start`.
pub(super) fn elapsed_ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

/// Load times of one game, in milliseconds. The first read of each file happens in this process,
/// so the figures include parsing and the operating system file cache is the only warm part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LoadTimes {
    /// `GameDataBundle` of the game.
    pub(super) game_data: f64,
    /// `PassiveTreeData` of the default tree version.
    pub(super) tree: f64,
    /// `GameConstantsBundle`. `None` when the data directory has no constants file.
    pub(super) constants: Option<f64>,
    /// Whole `GameBundle`: the three files and every other tree version of the game.
    pub(super) bundle: f64,
}

fn timed<T>(load: impl FnOnce() -> Result<T, String>) -> Result<f64, String> {
    let start = Instant::now();
    let loaded = load()?;
    let ms = elapsed_ms(start);
    drop(loaded);
    Ok(ms)
}

/// Times each data file of the game, then the whole bundle. It returns the bundle.
pub(super) fn load_bundle(game: Game, dir: &Path) -> Result<(GameBundle, LoadTimes), String> {
    let tree_path = dir.join(format!("tree-{game}-{}.json", default_tree_version(game)));
    let constants_path = dir.join(format!("constants-{game}.json"));
    let game_data =
        timed(|| GameDataBundle::from_path(&dir.join(format!("game-data-{game}.json"))))?;
    let tree = timed(|| PassiveTreeData::from_path(&tree_path))?;
    let constants = if constants_path.is_file() {
        Some(timed(|| GameConstantsBundle::from_path(&constants_path))?)
    } else {
        None
    };
    let start = Instant::now();
    let loaded = GameBundle::load_from_dir(game, dir).map_err(|err| err.to_string())?;
    let bundle = elapsed_ms(start);
    Ok((
        loaded,
        LoadTimes {
            game_data,
            tree,
            constants,
            bundle,
        },
    ))
}

/// A corpus build that parsed.
pub(super) struct CorpusBuild {
    /// File stem of the build XML.
    pub(super) id: String,
    /// Build XML.
    pub(super) xml: String,
    /// Parsed build.
    pub(super) doc: BuildDocument,
}

/// The id of a build that was left out, and the reason.
pub(super) type Failed = (String, String);

/// The builds of `<root>/builds` and the ones that failed to parse, as `(id, message)`.
pub(super) fn read_builds(root: &Path) -> Result<(Vec<CorpusBuild>, Vec<Failed>), String> {
    let mut builds = Vec::new();
    let mut failed = Vec::new();
    for path in list_builds(&root.join("builds"))? {
        let id = path
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        let parsed = fs::read_to_string(&path)
            .map_err(|err| err.to_string())
            .and_then(|xml| {
                let doc = BuildDocument::parse(&xml).map_err(|err| err.to_string())?;
                Ok((xml, doc))
            });
        match parsed {
            Ok((xml, doc)) => builds.push(CorpusBuild { id, xml, doc }),
            Err(message) => failed.push((id, message)),
        }
    }
    Ok((builds, failed))
}
