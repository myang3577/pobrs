//! Node power: the stat change of each passive node of the tree (`CalcsTab:PowerBuilder`).

use std::cmp::Ordering;

use pob_build::{
    ClusterNotablePower, NodePowerEntry, NodePowerRequest, NodePowerResult, PowerMetric,
};
use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::tools::{SessionRead, ToolError, ToolResult, Tools, result_limit};

/// The `stat` of the `Offense/Defense` measure of upstream.
const OFFENSE_DEFENSE: &str = "Offense/Defense";

/// The arguments of `node_power`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct NodePowerParams {
    /// ID of the session, for example `w1`.
    pub(crate) session: String,
    /// The measured stat: `Offense/Defense`, or a stat as `get_stats` names it, such as `Life`
    /// or `FullDPS`. `Minion` before a stat name, such as `MinionLife`, measures the stat of
    /// the minion. Damage stats include the damage of the minion.
    pub(crate) stat: String,
    /// Largest count of nodes in each list: 20 when absent, at most 100.
    #[serde(default)]
    pub(crate) top_n: Option<usize>,
}

/// The node power of a build.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct NodePower {
    /// The measured stat.
    pub(crate) stat: String,
    /// Whether a decrease of the stat is an improvement.
    pub(crate) lower_is_better: bool,
    /// Unallocated nodes whose allocation improves the stat, the best first.
    pub(crate) unallocated: Vec<NodePowerRow>,
    /// Allocated nodes, the node whose removal costs the least first.
    pub(crate) allocated: Vec<NodePowerRow>,
    /// Notables and keystones that only cluster jewels grant and that improve the stat, the
    /// best first.
    pub(crate) cluster_notables: Vec<ClusterNotable>,
}

/// The power of a passive node.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct NodePowerRow {
    /// ID of the node.
    pub(crate) node_id: u32,
    /// Name of the node.
    pub(crate) name: String,
    /// ID of the mastery effect that the row measures. `null` for a node that is not a mastery.
    pub(crate) mastery_effect: Option<u32>,
    /// Stat lines of the node, or of the mastery effect.
    pub(crate) stats: Vec<String>,
    /// Change of the stat from allocating only this node, or from removing it when it is
    /// allocated. For `Offense/Defense`, the relative change of the damage.
    pub(crate) power: f64,
    /// For `Offense/Defense`, the weighted change of the defenses. `null` for a stat.
    pub(crate) defense: Option<f64>,
    /// Points of the path: the path length to an unallocated node, or the count of the nodes
    /// that need an allocated node. `null` when no path reaches the node.
    pub(crate) points: Option<u32>,
    /// Change of the stat from the whole path, divided by `points`.
    pub(crate) per_point: f64,
}

/// The power of a notable or keystone that only cluster jewels grant.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct ClusterNotable {
    /// Name of the node.
    pub(crate) name: String,
    /// Stat lines of the node.
    pub(crate) stats: Vec<String>,
    /// Change of the stat from allocating the node.
    pub(crate) power: f64,
}

impl Tools {
    /// The node power of `params.stat` in the build of the session of `params`.
    pub(crate) fn node_power(
        &self,
        params: &NodePowerParams,
    ) -> ToolResult<SessionRead<NodePower>> {
        let top_n = result_limit(params.top_n);
        self.analyze(&params.session, |session, cancel| {
            let game = session.status()?.session_status.active_game;
            let request = NodePowerRequest {
                metric: metric(&params.stat),
                max_depth: default_depth(game),
                weapon_set: 0,
            };
            let result = session.compute_node_power(&request, cancel)?;
            session
                .with_game_tree(game, |_, tree| {
                    node_power(&params.stat, &result, tree, top_n)
                })?
                .ok_or(ToolError::NoGameData(game))
        })
    }
}

fn metric(stat: &str) -> PowerMetric {
    if stat == OFFENSE_DEFENSE {
        PowerMetric::OffenseDefense
    } else {
        PowerMetric::Stat(stat.to_owned())
    }
}

/// The path length of the nodes that get a power, as the Tree tab of pobrs and upstream
/// `nodePowerMaxDepth` default to: every node in `PoE` 1, 5 points in `PoE` 2.
const fn default_depth(game: Game) -> Option<u32> {
    match game {
        Game::Poe1 => None,
        Game::Poe2 => Some(5),
    }
}

fn node_power(
    stat: &str,
    result: &NodePowerResult,
    tree: &PassiveTreeData,
    top_n: usize,
) -> NodePower {
    let lower_is_better = result.lower_is_better;
    let improves = |power: f64| {
        if lower_is_better {
            power < 0.0
        } else {
            power > 0.0
        }
    };
    let best_first = |left: f64, right: f64| {
        let order = right.partial_cmp(&left).unwrap_or(Ordering::Equal);
        if lower_is_better {
            order.reverse()
        } else {
            order
        }
    };
    let rows = |allocated: bool| {
        let mut entries: Vec<&NodePowerEntry> = result
            .entries
            .iter()
            .filter(|entry| entry.allocated == allocated && (allocated || improves(entry.power)))
            .collect();
        entries.sort_by(|left, right| best_first(left.power, right.power));
        entries
            .into_iter()
            .filter_map(|entry| row(entry, tree))
            .take(top_n)
            .collect()
    };
    let mut clusters: Vec<&ClusterNotablePower> = result
        .clusters
        .iter()
        .filter(|cluster| improves(cluster.power))
        .collect();
    clusters.sort_by(|left, right| best_first(left.power, right.power));
    NodePower {
        stat: stat.to_owned(),
        lower_is_better,
        unallocated: rows(false),
        allocated: rows(true),
        cluster_notables: clusters
            .into_iter()
            .take(top_n)
            .map(|cluster| ClusterNotable {
                name: cluster.name.clone(),
                stats: cluster.stats.clone(),
                power: cluster.power,
            })
            .collect(),
    }
}

/// The row of `entry`. `None` for a node that the tree does not have, such as a node of a
/// cluster jewel.
fn row(entry: &NodePowerEntry, tree: &PassiveTreeData) -> Option<NodePowerRow> {
    let node = tree.node(entry.node_id)?;
    let stats = entry
        .mastery_effect
        .and_then(|effect| tree.mastery_effect_stats(effect))
        .map_or_else(|| node.stats.clone(), <[String]>::to_vec);
    Some(NodePowerRow {
        node_id: entry.node_id,
        name: node.name.clone(),
        mastery_effect: entry.mastery_effect,
        stats,
        power: entry.power,
        defense: entry.defense,
        points: entry.points,
        per_point: entry.per_point,
    })
}
