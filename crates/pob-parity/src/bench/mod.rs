//! Timing benchmark of the calculation engines on the parity corpus.
//!
//! Timing covers data loading, full build calculation, and desktop interactive calculations.
//! Build XML parsing is outside the timed calls.

mod anoint;
mod load;
mod node_power;
mod render;
mod summary;
mod sweep;
mod timeless;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use pob_build::{BuildState, GameData, evaluate_build};
use pob_core::Game;

use load::{CorpusBuild, Failed, LoadTimes, elapsed_ms, load_game_data, read_builds};
use node_power::{NodePowerBench, run_heatmap, run_node_power};
use summary::{Summary, Workload};
use sweep::{SweepResult, heaviest, run_sweep};
use timeless::{TimelessBench, run_timeless};

/// Measured passes over the builds, after one warmup pass.
const ITERATIONS: usize = 5;
/// Most nodes of the preview sweep.
const SWEEP_NODES: usize = 50;
/// Output stat of the node power measurement.
const POWER_STAT: &str = "TotalDPS";

/// Inputs of [`run_bench`].
#[derive(Debug, Clone)]
pub struct BenchOptions {
    /// Root of the `pobrs-parity` checkout.
    pub corpus: PathBuf,
    /// Directory with the exported game data files.
    pub data: PathBuf,
    /// Game to measure.
    pub game: Game,
}

/// Measurements of one game.
struct GameBench {
    game: Game,
    load: LoadTimes,
    /// Latency of one full calculation, over all builds and measured passes.
    recalc: Summary,
    /// Builds that calculated, and so count in `recalc` and `pass_ms`.
    builds: usize,
    /// Mean wall time of one measured pass over all builds, in milliseconds.
    pass_ms: f64,
    /// Preview sweep of the heaviest build.
    sweep: SweepResult,
    /// Node power heatmap of the builds.
    node_power: NodePowerBench,
    interactive: InteractiveBench,
    /// Builds that were left out, as `(id, message)`.
    skipped: Vec<Failed>,
}

struct InteractiveBench {
    build_id: String,
    heatmap: Workload,
    anoint: Workload,
    timeless: Option<TimelessBench>,
}

/// Measures the game and renders the Markdown report.
///
/// # Errors
///
/// Returns a message if inputs cannot be read or a workload fails.
pub fn run_bench(options: &BenchOptions) -> Result<String, String> {
    let game = options.game;
    let (game_data, load) = load_game_data(game, &options.data)?;
    let game_data = Arc::new(game_data);
    let (builds, mut skipped) = read_builds(&options.corpus.join(game.as_str()))?;
    // The warmup pass also drops builds that the engine rejects.
    let mut valid = Vec::new();
    for build in &builds {
        match evaluate_build(&build.doc, &game_data) {
            Ok(_) => valid.push(build),
            Err(err) => skipped.push((build.id.clone(), err.to_string())),
        }
    }
    let (samples, pass_ms) = measure_passes(&valid, &game_data);
    let recalc = Summary::from_samples(&samples).ok_or_else(|| format!("no valid {game} build"))?;
    let heaviest = heaviest(&valid).ok_or_else(|| format!("no valid {game} build"))?;
    let (sweep, interactive) = preview_build(heaviest, &game_data)
        .map_err(|err| format!("{game} benchmark of {} failed: {err}", heaviest.id))?;
    let bench = GameBench {
        game,
        load,
        recalc,
        builds: valid.len(),
        pass_ms,
        sweep,
        node_power: run_node_power(&valid, &game_data, POWER_STAT, ITERATIONS),
        interactive,
        skipped,
    };
    Ok(render::render_markdown(&bench))
}

fn preview_build(
    build: &CorpusBuild,
    game_data: &Arc<GameData>,
) -> Result<(SweepResult, InteractiveBench), String> {
    let mut state = BuildState::new();
    state.load_game_data(Arc::clone(game_data));
    state
        .import_build(&build.xml)
        .map_err(|err| err.to_string())?;
    let sweep = run_sweep(build, game_data, &state, SWEEP_NODES)
        .ok_or_else(|| "no passive node to sweep".to_owned())?;
    let interactive = InteractiveBench {
        build_id: build.id.clone(),
        heatmap: run_heatmap(&mut state, ITERATIONS)?,
        anoint: anoint::run_anoint(&mut state, ITERATIONS)?,
        timeless: (game_data.game == Game::Poe1)
            .then(|| run_timeless(build, game_data, ITERATIONS))
            .transpose()?,
    };
    Ok((sweep, interactive))
}

/// Runs [`ITERATIONS`] passes over the builds. It returns the time of every calculation and the
/// mean wall time of a pass, both in milliseconds.
fn measure_passes(builds: &[&CorpusBuild], game_data: &GameData) -> (Vec<f64>, f64) {
    let mut samples = Vec::with_capacity(builds.len() * ITERATIONS);
    let mut pass_total = 0.0;
    for _ in 0..ITERATIONS {
        let pass_start = Instant::now();
        for build in builds {
            let start = Instant::now();
            // The warmup pass proved that the build calculates.
            let _ = evaluate_build(&build.doc, game_data);
            samples.push(elapsed_ms(start));
        }
        pass_total += elapsed_ms(pass_start);
    }
    (samples, pass_total / summary::count_to_f64(ITERATIONS))
}
