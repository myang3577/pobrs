//! Node power heatmap timing: uncached and cached node power of each corpus build.

use std::sync::Arc;
use std::time::Instant;

use pob_build::{
    BuildError, BuildState, CancelToken, GameData, NodePowerRequest, NodePowerResult, PowerMetric,
};

use super::load::{CorpusBuild, Failed, elapsed_ms};
use super::summary::{Summary, Workload, measure_passes};

/// Path distance of the measured nodes, as the `10` choice of the depth list.
const MAX_DEPTH: u32 = 10;

/// Node power request of `stat` on the main tree within [`MAX_DEPTH`].
pub(super) fn power_request(stat: &str) -> NodePowerRequest {
    NodePowerRequest {
        metric: PowerMetric::Stat(stat.to_owned()),
        max_depth: Some(MAX_DEPTH),
        weapon_set: 0,
    }
}

/// Times a new desktop heatmap request, including publishing the result to the result cache.
pub(super) fn run_heatmap(state: &mut BuildState, iterations: usize) -> Result<Workload, String> {
    let request = power_request("CombinedDPS");
    let app = |err: BuildError| err.to_string();
    let mut compute = || -> Result<usize, String> {
        let snapshot = state.node_power_snapshot().map_err(app)?;
        let result = snapshot
            .compute(&request, &CancelToken::new())
            .map_err(app)?;
        state.store_node_power(&snapshot, &result).map_err(app)?;
        Ok(result.entries.len())
    };
    let nodes = compute()?;
    if nodes == 0 {
        return Err("the heatmap measured no node".to_owned());
    }
    measure_passes(nodes, iterations, || compute().map(drop))
}

/// Node power timing of one game. Times are in milliseconds.
pub(super) struct NodePowerBench {
    /// Builds that measured their nodes, and so count in the summaries.
    pub(super) builds: usize,
    /// Smallest and largest count of measured nodes of the builds.
    pub(super) candidates: Option<(usize, usize)>,
    /// Build with the slowest uncached computation, and that time.
    pub(super) slowest: Option<(String, f64)>,
    /// First `BuildState::compute_node_power` of each build.
    pub(super) cold: Option<Summary>,
    /// `NodePowerSnapshot::compute` passes, which never use the cache.
    pub(super) warm: Option<Summary>,
    /// `BuildState::cached_node_power` hits of the measured stat.
    pub(super) cached: Option<Summary>,
    /// Builds that failed or measured no node, as `(id, reason)`.
    pub(super) skipped: Vec<Failed>,
}

/// Timings of one build.
struct BuildTimes {
    candidates: usize,
    cold: f64,
    warm: Vec<f64>,
    cached: Vec<f64>,
}

fn timed<T, E>(run: impl FnOnce() -> Result<T, E>) -> Result<f64, E> {
    let start = Instant::now();
    run()?;
    Ok(elapsed_ms(start))
}

/// Cached node power of `request`. A miss is an error, so a cached figure never includes a
/// computation.
fn cache_hit(
    state: &mut BuildState,
    request: &NodePowerRequest,
) -> Result<NodePowerResult, String> {
    state
        .cached_node_power(request)
        .map_err(|err| err.to_string())?
        .ok_or_else(|| format!("{:?} node power is not cached", request.metric))
}

/// Imports the build into `state` and times its node power of `stat`. A build without a
/// measured node is skipped.
fn time_build(
    state: &mut BuildState,
    xml: &str,
    stat: &str,
    iterations: usize,
) -> Result<BuildTimes, String> {
    let app = |err: BuildError| err.to_string();
    let request = power_request(stat);
    state.import_build(xml).map_err(app)?;
    let mut candidates = 0;
    let cold = timed(|| {
        state.compute_node_power(&request).map(|result| {
            candidates = result.entries.len();
        })
    })
    .map_err(app)?;
    if candidates == 0 {
        return Err(format!("no node power for {stat}"));
    }
    let snapshot = state.node_power_snapshot().map_err(app)?;
    let warm = (0..iterations)
        .map(|_| timed(|| snapshot.compute(&request, &CancelToken::new())))
        .collect::<Result<_, _>>()
        .map_err(app)?;
    let cached = (0..iterations)
        .map(|_| timed(|| cache_hit(state, &request)))
        .collect::<Result<_, _>>()?;
    Ok(BuildTimes {
        candidates,
        cold,
        warm,
        cached,
    })
}

/// Measures the node power of `stat` on each build with `iterations` passes per figure.
pub(super) fn run_node_power(
    builds: &[&CorpusBuild],
    game_data: &Arc<GameData>,
    stat: &str,
    iterations: usize,
) -> NodePowerBench {
    let mut state = BuildState::new();
    state.load_game_data(Arc::clone(game_data));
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
        skipped,
    }
}

#[cfg(test)]
mod tests {

    use pob_core::Game;
    use pob_core::build_xml::BuildDocument;
    use pob_data_gen::tree::PassiveTreeData;
    use serde_json::{Value, json};

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// Level 20 Marauder with only the start node allocated and no skill, so no `TotalDPS`.
    const XML: &str = "<PathOfBuilding><Build level=\"20\" className=\"Marauder\"/>\
        <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>";

    fn tree_node(id: u32, kind: &str, out: &[u32], stats: &[&str]) -> Value {
        json!({
            "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
            "id": id, "name": kind, "kind": kind, "ascendancy_name": null,
            "class_start_index": null, "group_id": 1, "orbit": null, "orbit_index": null,
            "out_edges": out, "in_edges": [], "stats": stats, "grant_passive_points": 0
        })
    }

    /// `PoE` 1 test data: start node 1 next to life notable 2, and no skill data.
    fn life_data() -> Result<GameData, Box<dyn std::error::Error>> {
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
        let data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game": Game::Poe1, "upstream_commit": "test", "bases": [], "gems": [], "skills": []
        })))?;
        let constants = pob_fixtures::constants(Game::Poe1)?;
        let mod_parser = pob_build::GameModParser::from_tree(&data, &tree, &constants);
        Ok(GameData {
            game: Game::Poe1,
            trees: [("test".to_owned(), tree.clone())].into_iter().collect(),
            tree,
            data,
            constants,
            display: pob_fixtures::display(Game::Poe1)?,
            keywords: Arc::new(pob_fixtures::keywords(Game::Poe1)?),
            mod_parser,
        })
    }

    #[test]
    fn builds_without_a_measured_node_are_skipped() -> TestResult {
        let build = CorpusBuild {
            id: "bare".to_owned(),
            xml: XML.to_owned(),
            doc: BuildDocument::parse(XML)?,
        };
        let game_data = Arc::new(life_data()?);

        // The notable gives no damage, but a finite change of zero still counts.
        let dps = run_node_power(&[&build], &game_data, "TotalDPS", 2);
        assert_eq!(dps.builds, 1);

        let life = run_node_power(&[&build], &game_data, "Life", 2);
        assert_eq!(life.builds, 1);
        assert_eq!(life.skipped, Vec::<Failed>::new());
        assert_eq!(life.candidates, Some((1, 1)));
        assert_eq!(life.cached.map(|s| s.count), Some(2));

        let mut empty = life_data()?;
        empty.tree.nodes.truncate(1);
        empty.trees.insert("test".to_owned(), empty.tree.clone());
        let none = run_node_power(&[&build], &Arc::new(empty), "Life", 2);
        assert_eq!(none.builds, 0);
        assert_eq!(
            none.skipped,
            vec![("bare".to_owned(), "no node power for Life".to_owned())]
        );
        Ok(())
    }

    #[test]
    fn cache_misses_fail_without_computing() -> TestResult {
        let mut state = BuildState::new();
        state.load_game_data(life_data()?);
        state.import_build(XML)?;
        let life = power_request("Life");

        assert!(cache_hit(&mut state, &life).is_err());
        assert_eq!(state.cached_node_power(&life)?, None);

        state.compute_node_power(&life)?;
        assert!(cache_hit(&mut state, &life).is_ok());
        assert!(cache_hit(&mut state, &power_request("TotalDPS")).is_err());
        Ok(())
    }

    #[test]
    fn summary_reports_the_candidate_range_and_the_slowest_build() {
        let build = |candidates, cold, warm: &[f64]| BuildTimes {
            candidates,
            cold,
            warm: warm.to_vec(),
            cached: vec![0.01],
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
