//! Node power heatmap timing: uncached and cached node power of each corpus build.

use std::time::Instant;

use pob_app::{AppError, AppState, GameBundle, PowerStat};

use super::load::{CorpusBuild, Failed, elapsed_ms};
use super::summary::Summary;

/// Node power timing of one game. Times are in milliseconds.
pub(super) struct NodePowerBench {
    /// Builds that computed, and so count in the summaries.
    pub(super) builds: usize,
    /// Smallest and largest candidate count of the builds.
    pub(super) candidates: Option<(usize, usize)>,
    /// Build with the slowest uncached computation, and that time.
    pub(super) slowest: Option<(String, f64)>,
    /// First `AppState::compute_node_power` of each build.
    pub(super) cold: Option<Summary>,
    /// `NodePowerSnapshot::compute_batch` passes, which never use the cache.
    pub(super) warm: Option<Summary>,
    /// `AppState::compute_node_power` of the measured stat again.
    pub(super) cached: Option<Summary>,
    /// `AppState::compute_node_power` of [`next_stat`] after the measured stat.
    pub(super) switched: Option<Summary>,
    /// Builds that failed, as `(id, message)`.
    pub(super) skipped: Vec<Failed>,
}

/// Stat that the cross-stat measurement switches to: the next stat of [`PowerStat::ALL`].
pub(super) fn next_stat(stat: PowerStat) -> PowerStat {
    let position = PowerStat::ALL
        .iter()
        .position(|&each| each == stat)
        .unwrap_or(0);
    PowerStat::ALL[(position + 1) % PowerStat::ALL.len()]
}

/// Timings of one build.
struct BuildTimes {
    candidates: usize,
    cold: f64,
    warm: Vec<f64>,
    cached: Vec<f64>,
    switched: Vec<f64>,
}

fn timed<T>(run: impl FnOnce() -> Result<T, AppError>) -> Result<f64, AppError> {
    let start = Instant::now();
    run()?;
    Ok(elapsed_ms(start))
}

/// Imports the build into `state` and times its node power for weapon set 0.
fn time_build(
    state: &mut AppState,
    build: &CorpusBuild,
    stat: PowerStat,
    iterations: usize,
) -> Result<BuildTimes, AppError> {
    state.import_build(&build.xml)?;
    let cold = timed(|| state.compute_node_power(stat, 0))?;
    let snapshot = state.node_power_snapshot()?;
    let warm = (0..iterations)
        .map(|_| timed(|| snapshot.compute_batch(stat, 0)))
        .collect::<Result<_, _>>()?;
    let cached = (0..iterations)
        .map(|_| timed(|| state.compute_node_power(stat, 0)))
        .collect::<Result<_, _>>()?;
    let switched = (0..iterations)
        .map(|_| {
            // A same-stat hit first, so each switch starts from the measured stat.
            state.compute_node_power(stat, 0)?;
            timed(|| state.compute_node_power(next_stat(stat), 0))
        })
        .collect::<Result<_, _>>()?;
    Ok(BuildTimes {
        candidates: snapshot.candidate_count(0)?,
        cold,
        warm,
        cached,
        switched,
    })
}

/// Measures the node power of `stat` on each build with `iterations` passes per figure.
pub(super) fn run_node_power(
    builds: &[&CorpusBuild],
    bundle: &GameBundle,
    stat: PowerStat,
    iterations: usize,
) -> NodePowerBench {
    let mut state = AppState::new();
    state.load_bundle(bundle.clone());
    let mut skipped = Vec::new();
    let mut times = Vec::new();
    for build in builds {
        match time_build(&mut state, build, stat, iterations) {
            Ok(build_times) => times.push((build.id.clone(), build_times)),
            Err(err) => skipped.push((build.id.clone(), err.to_string())),
        }
    }
    summarize(&times, skipped)
}

fn summarize(times: &[(String, BuildTimes)], skipped: Vec<Failed>) -> NodePowerBench {
    let all = |pick: fn(&BuildTimes) -> &[f64]| -> Vec<f64> {
        times.iter().flat_map(|(_, t)| pick(t)).copied().collect()
    };
    let cold: Vec<f64> = times.iter().map(|(_, t)| t.cold).collect();
    let counts = times.iter().map(|(_, t)| t.candidates);
    let slowest = times
        .iter()
        .map(|(id, t)| {
            let worst = t.warm.iter().copied().fold(t.cold, f64::max);
            (id.clone(), worst)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1));
    NodePowerBench {
        builds: times.len(),
        candidates: counts.clone().min().zip(counts.max()),
        slowest,
        cold: Summary::from_samples(&cold),
        warm: Summary::from_samples(&all(|t| &t.warm)),
        cached: Summary::from_samples(&all(|t| &t.cached)),
        switched: Summary::from_samples(&all(|t| &t.switched)),
        skipped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_stat_cycles_through_every_stat() {
        assert_eq!(next_stat(PowerStat::Dps), PowerStat::Life);
        assert_eq!(next_stat(PowerStat::Life), PowerStat::Es);
        assert_eq!(next_stat(PowerStat::Es), PowerStat::Ehp);
        assert_eq!(next_stat(PowerStat::Ehp), PowerStat::Dps);
    }

    #[test]
    fn summary_reports_the_candidate_range_and_the_slowest_build() {
        let build = |candidates, cold, warm: &[f64]| BuildTimes {
            candidates,
            cold,
            warm: warm.to_vec(),
            cached: vec![0.01],
            switched: vec![0.02],
        };
        let times = [
            ("a".to_owned(), build(12, 40.0, &[30.0, 90.0])),
            ("b".to_owned(), build(256, 80.0, &[50.0, 60.0])),
        ];
        let bench = summarize(&times, Vec::new());
        assert_eq!(bench.builds, 2);
        assert_eq!(bench.candidates, Some((12, 256)));
        assert_eq!(bench.slowest, Some(("a".to_owned(), 90.0)));
        assert_eq!(bench.cold.map(|s| s.count), Some(2));
        assert_eq!(bench.warm.map(|s| s.count), Some(4));
        assert_eq!(bench.cached.map(|s| s.max), Some(0.01));

        let empty = summarize(&[], Vec::new());
        assert_eq!(empty.candidates, None);
        assert_eq!(empty.slowest, None);
        assert!(empty.cold.is_none());
    }
}
