//! Requests, results, and cache keys of node power (`CalcsTab:PowerBuilder`).

use pob_data_gen::tree::NodeKind;

use super::super::PassiveAttribute;

/// What node power measures: an entry of upstream `data.powerStatList` that nodes use.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PowerMetric {
    /// The `Offense/Defense` entry (`combinedOffDef`): the relative DPS gain and a weighted sum of
    /// the defenses (`CalculateCombinedOffDefStat`).
    OffenseDefense,
    /// One output stat, such as `FullDPS` or `MinionLife` (`powerStatList.GetFromOutput`).
    Stat(String),
}

/// One node power calculation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodePowerRequest {
    /// The measured stat.
    pub metric: PowerMetric,
    /// Largest path distance of an unallocated node that gets a power (`nodePowerMaxDepth`).
    /// `None` calculates every node.
    pub max_depth: Option<u32>,
    /// `0` for the main tree, or `1`/`2` for `PoE` 2 weapon-set points.
    pub weapon_set: u32,
}

/// Power of one node, or of one effect of a mastery.
#[derive(Debug, Clone, PartialEq)]
pub struct NodePowerEntry {
    /// Passive node ID.
    pub node_id: u32,
    /// Mastery effect that the entry measures. `None` for other nodes.
    pub mastery_effect: Option<u32>,
    /// Whether the node is allocated. The power of an allocated node is the change of removing it.
    pub allocated: bool,
    /// Change of the stat from allocating (or removing) only this node (`power.singleStat`), in
    /// the scale that the report shows. For `Offense/Defense` it is the offense.
    pub power: f64,
    /// Defense of `Offense/Defense` (`power.defence`). `None` for a stat.
    pub defense: Option<f64>,
    /// Points of the path: the path distance of an unallocated node, or the count of the nodes
    /// that depend on an allocated node. `None` when no path reaches the node.
    pub points: Option<u32>,
    /// Change of the stat from the whole path, divided by `points` (`pathPower / pathDist`).
    pub per_point: f64,
    /// `power` in the number format of the stat. Empty for `Offense/Defense`.
    pub power_text: String,
    /// `per_point` in the number format of the stat. Empty for `Offense/Defense`.
    pub per_point_text: String,
}

/// Power of a notable or keystone that only cluster jewels grant (`clusterNodeMap`). No path
/// reaches it, so the report shows `Cluster` for its points.
#[derive(Debug, Clone, PartialEq)]
pub struct ClusterNotablePower {
    /// Node ID of the template node in the tree data.
    pub node_id: u32,
    /// Name of the node.
    pub name: String,
    /// `Notable` or `Keystone`.
    pub kind: NodeKind,
    /// Stat lines of the node, for the tooltip of its row.
    pub stats: Vec<String>,
    /// Change of the stat from allocating the node, in the scale that the report shows.
    pub power: f64,
    /// `power` in the number format of the stat.
    pub power_text: String,
}

/// Node power of every node with a finite power.
#[derive(Debug, Clone, PartialEq)]
pub struct NodePowerResult {
    /// The request that the result answers.
    pub request: NodePowerRequest,
    /// Whether a decrease of the stat is an improvement (`lowerIsBetter` of the sidebar stat).
    pub lower_is_better: bool,
    /// The stat of the build, in the scale of the entries. `None` for `Offense/Defense`.
    pub base: Option<f64>,
    /// Entries sorted by node ID, then mastery effect.
    pub entries: Vec<NodePowerEntry>,
    /// Unallocated cluster notables, one for each name, sorted by node ID. Empty for
    /// `Offense/Defense`.
    pub clusters: Vec<ClusterNotablePower>,
}

/// Build state and allocation choices that a node power result belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::build_state) struct NodePowerCacheKey {
    pub(in crate::build_state::passive) build_generation: u64,
    pub(in crate::build_state::passive) revision: u64,
    pub(in crate::build_state::passive) tree_version: String,
    pub(in crate::build_state::passive) attribute: PassiveAttribute,
    pub(in crate::build_state::passive) request: NodePowerRequest,
}
