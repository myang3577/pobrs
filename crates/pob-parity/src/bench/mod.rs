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
use std::time::Instant;

use pob_app::{AppState, GameBundle, PowerStat, evaluate_build};
use pob_core::Game;

use load::{CorpusBuild, Failed, LoadTimes, elapsed_ms, load_bundle, read_builds};
use node_power::{NodePowerBench, run_heatmap, run_node_power};
use summary::{Summary, Workload};
use sweep::{SweepResult, heaviest, run_sweep};
use timeless::{TimelessBench, run_timeless};

/// Inputs of [`run_bench`].
#[derive(Debug, Clone)]
pub struct BenchOptions {
    /// Root of the `pobrs-parity` checkout.
    pub corpus: PathBuf,
    /// Directory with the exported game data files.
    pub data: PathBuf,
    /// Games to measure, in report order.
    pub games: Vec<Game>,
    /// Measured passes over the builds, after one warmup pass. At least 1.
    pub iterations: usize,
    /// Most nodes of the preview sweep. 0 skips the sweep.
    pub sweep_nodes: usize,
    /// Also measure the builds in `<corpus>/synthetic/<game>`.
    pub include_synthetic: bool,
    /// Also measure the node power heatmap of the real builds.
    pub node_power: bool,
    /// Measure full desktop ranking and seed searches on the heaviest real build.
    pub interactive: bool,
    /// Stat of the node power measurement.
    pub power_stat: PowerStat,
}

/// Measurements of one game.
struct GameBench {
    game: Game,
    load: LoadTimes,
    /// Latency of one full calculation, over all builds and measured passes.
    recalc: Option<Summary>,
    /// Builds that calculated, and so count in `recalc` and `pass_ms`.
    builds: usize,
    /// Mean wall time of one measured pass over all builds, in milliseconds.
    pass_ms: f64,
    /// Preview sweep of the heaviest real build.
    sweep: Option<SweepResult>,
    /// Node power heatmap of the real builds, when requested.
    node_power: Option<NodePowerBench>,
    interactive: Option<InteractiveBench>,
    /// Builds that were left out, as `(id, message)`.
    skipped: Vec<Failed>,
}

struct InteractiveBench {
    build_id: String,
    heatmap: Workload,
    anoint: Workload,
    timeless: Option<TimelessBench>,
}

/// Measures every selected game and renders the Markdown report.
///
/// # Errors
///
/// Returns a message if inputs cannot be read or an interactive workload fails.
pub fn run_bench(options: &BenchOptions) -> Result<String, String> {
    let games = options
        .games
        .iter()
        .map(|&game| bench_game(game, options))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(render::render_markdown(options, &games))
}

/// Corpus builds of one game. `real` counts the first builds, which are not synthetic.
struct GameBuilds {
    builds: Vec<CorpusBuild>,
    real: usize,
    skipped: Vec<Failed>,
}

fn read_game_builds(game: Game, options: &BenchOptions) -> Result<GameBuilds, String> {
    let (mut builds, mut skipped) = read_builds(&options.corpus.join(game.as_str()))?;
    let real = builds.len();
    if options.include_synthetic {
        let root = options.corpus.join("synthetic").join(game.as_str());
        let (synthetic, failed) = read_builds(&root)?;
        builds.extend(synthetic);
        skipped.extend(failed);
    }
    Ok(GameBuilds {
        builds,
        real,
        skipped,
    })
}

fn bench_game(game: Game, options: &BenchOptions) -> Result<GameBench, String> {
    let (bundle, load) = load_bundle(game, &options.data)?;
    let GameBuilds {
        builds,
        real,
        mut skipped,
    } = read_game_builds(game, options)?;
    // The warmup pass also drops builds that the engine rejects.
    let mut valid = Vec::new();
    let mut real_valid = Vec::new();
    for (position, build) in builds.iter().enumerate() {
        match evaluate_build(&build.doc, &bundle) {
            Ok(_) => {
                valid.push(build);
                if position < real {
                    real_valid.push(build);
                }
            }
            Err(err) => skipped.push((build.id.clone(), err.to_string())),
        }
    }
    let (samples, pass_ms) = measure_passes(&valid, &bundle, options.iterations);
    let (sweep, interactive) = match heaviest(&real_valid) {
        Some(build) if options.sweep_nodes > 0 || options.interactive => {
            preview_build(build, &bundle, options)
                .map_err(|err| format!("{game} benchmark of {} failed: {err}", build.id))?
        }
        _ if options.interactive => return Err(format!("no valid real {game} build")),
        _ => (None, None),
    };
    Ok(GameBench {
        game,
        load,
        recalc: Summary::from_samples(&samples),
        builds: valid.len(),
        pass_ms,
        sweep,
        node_power: options
            .node_power
            .then(|| run_node_power(&real_valid, &bundle, options.power_stat, options.iterations)),
        interactive,
        skipped,
    })
}

fn preview_build(
    build: &CorpusBuild,
    bundle: &GameBundle,
    options: &BenchOptions,
) -> Result<(Option<SweepResult>, Option<InteractiveBench>), String> {
    let mut state = AppState::new();
    state.load_bundle(bundle.clone());
    state
        .import_build(&build.xml)
        .map_err(|err| err.to_string())?;
    let sweep = run_sweep(build, bundle, &state, options.sweep_nodes);
    let interactive = if options.interactive {
        Some(InteractiveBench {
            build_id: build.id.clone(),
            heatmap: run_heatmap(&mut state, options.iterations)?,
            anoint: anoint::run_anoint(&mut state, options.iterations)?,
            timeless: (bundle.game == Game::Poe1)
                .then(|| run_timeless(build, bundle, options.iterations))
                .transpose()?,
        })
    } else {
        None
    };
    Ok((sweep, interactive))
}

/// Runs `iterations` passes over the builds. It returns the time of every calculation and the
/// mean wall time of a pass, both in milliseconds.
fn measure_passes(
    builds: &[&CorpusBuild],
    bundle: &GameBundle,
    iterations: usize,
) -> (Vec<f64>, f64) {
    let mut samples = Vec::with_capacity(builds.len() * iterations);
    let mut pass_total = 0.0;
    for _ in 0..iterations {
        let pass_start = Instant::now();
        for build in builds {
            let start = Instant::now();
            // The warmup pass proved that the build calculates.
            let _ = evaluate_build(&build.doc, bundle);
            samples.push(elapsed_ms(start));
        }
        pass_total += elapsed_ms(pass_start);
    }
    (
        samples,
        pass_total / summary::count_to_f64(iterations.max(1)),
    )
}
