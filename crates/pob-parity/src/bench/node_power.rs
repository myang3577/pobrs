//! Node power heatmap timing: uncached and cached node power of each corpus build.

use std::time::Instant;

use pob_app::{AppError, AppState, GameBundle, NodePowerResult, PowerStat};

use super::load::{CorpusBuild, Failed, elapsed_ms};
use super::summary::{Summary, Workload, measure_passes};

/// Times a new desktop heatmap request, including publishing the batch to the result cache.
pub(super) fn run_heatmap(state: &mut AppState, iterations: usize) -> Result<Workload, String> {
    let stat = PowerStat::CombinedDps;
    let candidates = state
        .node_power_snapshot()
        .and_then(|snapshot| snapshot.candidate_count(0))
        .map_err(|err| err.to_string())?;
    let mut compute = || {
        let batch = state
            .node_power_snapshot()
            .and_then(|snapshot| snapshot.compute_batch(stat, 0))
            .map_err(|err| err.to_string())?;
        let result = batch
            .result(stat)
            .ok_or_else(|| "missing CombinedDps node power result".to_owned())?;
        if candidates == 0 || result.entries.len() != candidates {
            return Err(format!(
                "heatmap evaluated {} of {candidates} CombinedDps candidates",
                result.entries.len(),
            ));
        }
        state.store_node_power(&batch);
        Ok(())
    };
    compute()?;
    measure_passes(candidates, iterations, compute)
}

/// Node power timing of one game. Times are in milliseconds.
pub(super) struct NodePowerBench {
    /// Builds that evaluated their candidates, and so count in the summaries.
    pub(super) builds: usize,
    /// Smallest and largest candidate count of the builds.
    pub(super) candidates: Option<(usize, usize)>,
    /// Build with the slowest uncached computation, and that time.
    pub(super) slowest: Option<(String, f64)>,
    /// First `AppState::compute_node_power` of each build.
    pub(super) cold: Option<Summary>,
    /// `NodePowerSnapshot::compute_batch` passes, which never use the cache.
    pub(super) warm: Option<Summary>,
    /// `AppState::cached_node_power` hits of the measured stat.
    pub(super) cached: Option<Summary>,
    /// `AppState::cached_node_power` hits of [`next_stat`] after the measured stat.
    pub(super) switched: Option<Summary>,
    /// Builds that failed or have no finite baseline of the measured stat, as `(id, reason)`.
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

fn timed<T, E>(run: impl FnOnce() -> Result<T, E>) -> Result<f64, E> {
    let start = Instant::now();
    run()?;
    Ok(elapsed_ms(start))
}

/// Cached node power of `stat` for weapon set 0. A miss is an error, so a cached figure never
/// includes a computation.
fn cache_hit(state: &mut AppState, stat: PowerStat) -> Result<NodePowerResult, String> {
    state
        .cached_node_power(stat, 0)
        .map_err(|err| err.to_string())?
        .ok_or_else(|| format!("{stat:?} node power is not cached"))
}

/// Imports the build into `state` and times its node power for weapon set 0. A build without a
/// finite baseline of `stat` evaluates no candidate, so it is skipped.
fn time_build(
    state: &mut AppState,
    xml: &str,
    stat: PowerStat,
    iterations: usize,
) -> Result<BuildTimes, String> {
    let app = |err: AppError| err.to_string();
    state.import_build(xml).map_err(app)?;
    let cold = timed(|| state.compute_node_power(stat, 0)).map_err(app)?;
    // The batch holds every stat only when the baseline of `stat` is finite.
    if state
        .cached_node_power(next_stat(stat), 0)
        .map_err(app)?
        .is_none()
    {
        return Err(format!("missing finite baseline for {stat:?}"));
    }
    let snapshot = state.node_power_snapshot().map_err(app)?;
    let warm = (0..iterations)
        .map(|_| timed(|| snapshot.compute_batch(stat, 0)))
        .collect::<Result<_, _>>()
        .map_err(app)?;
    let cached = (0..iterations)
        .map(|_| timed(|| cache_hit(state, stat)))
        .collect::<Result<_, _>>()?;
    let switched = (0..iterations)
        .map(|_| {
            // A same-stat hit first, so each switch starts from the measured stat.
            cache_hit(state, stat)?;
            timed(|| cache_hit(state, next_stat(stat)))
        })
        .collect::<Result<_, _>>()?;
    Ok(BuildTimes {
        candidates: snapshot.candidate_count(0).map_err(app)?,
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
        match time_build(&mut state, &build.xml, stat, iterations) {
            Ok(build_times) => times.push((build.id.clone(), build_times)),
            Err(reason) => skipped.push((build.id.clone(), reason)),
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
    use std::collections::BTreeMap;

    use pob_core::Game;
    use pob_core::build_xml::BuildDocument;
    use pob_data_gen::tree::PassiveTreeData;
    use serde_json::{Value, json};

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// Level 20 Marauder with only the start node allocated and no skill, so no `TotalDPS`.
    const XML: &str = "<PathOfBuilding><Build level=\"20\" className=\"Marauder\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>";

    fn tree_node(id: u32, kind: &str, out: &[u32], stats: &[&str]) -> Value {
        json!({
            "mastery_effect_ids": [], "free_allocate": false,
            "id": id, "name": kind, "kind": kind, "ascendancy_name": null,
            "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
            "out_edges": out, "in_edges": [], "stats": stats, "grant_passive_points": 0
        })
    }

    /// `PoE` 1 bundle: start node 1 next to life notable 2, and no skill data.
    fn life_bundle() -> Result<GameBundle, Box<dyn std::error::Error>> {
        let tree: PassiveTreeData = serde_json::from_value(json!({
            "game": Game::Poe1, "tree_version": "test", "upstream_commit": "test",
            "classes": [{"id": 1, "name": "Marauder", "base_str": 15, "base_dex": 15,
                         "base_int": 15, "start_node": 1, "ascendancies": []}],
            "groups": [], "mastery_effects": {},
            "nodes": [
                tree_node(1, "class_start", &[2], &[]),
                tree_node(2, "notable", &[], &["+30 to maximum Life"]),
            ],
        }))?;
        Ok(GameBundle {
            game: Game::Poe1,
            trees: BTreeMap::from([("test".to_owned(), tree.clone())]),
            tree,
            data: serde_json::from_value(pob_fixtures::complete_game_data(json!({
                "game": Game::Poe1, "upstream_commit": "test", "bases": [], "gems": [], "skills": []
            })))?,
            constants: pob_fixtures::constants(Game::Poe1)?,
            display: pob_fixtures::display(Game::Poe1)?,
        })
    }

    #[test]
    fn builds_without_a_finite_baseline_are_skipped() -> TestResult {
        let build = CorpusBuild {
            id: "bare".to_owned(),
            xml: XML.to_owned(),
            doc: BuildDocument::parse(XML)?,
        };
        let bundle = life_bundle()?;

        let dps = run_node_power(&[&build], &bundle, PowerStat::Dps, 2);
        assert_eq!(dps.builds, 0);
        assert_eq!(
            dps.skipped,
            vec![(
                "bare".to_owned(),
                "missing finite baseline for Dps".to_owned()
            )]
        );
        assert!(dps.cold.is_none() && dps.cached.is_none() && dps.switched.is_none());

        let life = run_node_power(&[&build], &bundle, PowerStat::Life, 2);
        assert_eq!(life.builds, 1);
        assert_eq!(life.skipped, Vec::<Failed>::new());
        assert_eq!(life.candidates, Some((1, 1)));
        assert_eq!(life.cached.map(|s| s.count), Some(2));
        assert_eq!(life.switched.map(|s| s.count), Some(2));
        Ok(())
    }

    #[test]
    fn cache_misses_fail_without_computing() -> TestResult {
        let mut state = AppState::new();
        state.load_bundle(life_bundle()?);
        state.import_build(XML)?;

        assert!(cache_hit(&mut state, PowerStat::Life).is_err());
        assert_eq!(state.cached_node_power(PowerStat::Life, 0)?, None);

        // A missing baseline caches only the requested stat, so the switch misses.
        state.compute_node_power(PowerStat::Dps, 0)?;
        assert!(cache_hit(&mut state, PowerStat::Dps).is_ok());
        assert!(cache_hit(&mut state, next_stat(PowerStat::Dps)).is_err());
        Ok(())
    }

    #[test]
    fn next_stat_cycles_through_every_stat() {
        assert_eq!(next_stat(PowerStat::Dps), PowerStat::CombinedDps);
        assert_eq!(next_stat(PowerStat::CombinedDps), PowerStat::FullDps);
        assert_eq!(next_stat(PowerStat::FullDps), PowerStat::Life);
        assert_eq!(next_stat(PowerStat::Life), PowerStat::Es);
        assert_eq!(next_stat(PowerStat::Es), PowerStat::Ehp);
        assert_eq!(next_stat(PowerStat::Ehp), PowerStat::PhysicalMaxHit);
        assert_eq!(next_stat(PowerStat::ChaosMaxHit), PowerStat::Dps);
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
