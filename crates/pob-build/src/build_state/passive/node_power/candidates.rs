//! Nodes and mastery effects that node power measures (`CalcsTab:PowerBuilder`).

use std::collections::HashSet;

use pob_core::Game;
use pob_core::build_xml::TreeSpec;
use pob_core::tree_annotations::UnconnectedNodes;
use pob_data_gen::tree::{NodeKind, TreeNode};

use super::paths::{NodeInfo, NodePaths, PowerGraph, depends};
use super::single_key::KeySource;

/// One node, or one effect of a mastery, and the changes that measure it.
#[derive(Debug, Clone)]
pub(super) struct Candidate {
    pub(super) node_id: u32,
    /// Mastery effect to select. `None` for other nodes.
    pub(super) effect: Option<u32>,
    /// Whether the node is allocated, so the changes remove it.
    pub(super) allocated: bool,
    /// Path points (`pathDist`), or the count of the dependent nodes of an allocated node.
    /// `None` when no path reaches the node.
    pub(super) points: Option<u32>,
    /// Whole change of the path power: the path to an unallocated node, with the node, or the
    /// dependent nodes of an allocated node. Empty when no path reaches the node.
    pub(super) path: Vec<u32>,
    /// Whether the power report lists the node (`TreeTab:IsPowerReportNode`, and masteries).
    pub(super) report: bool,
    /// Key of the change of the node alone. Candidates with the same key share a calculation.
    pub(super) key: String,
    /// Whether the node is a notable or keystone that only cluster jewels grant
    /// (`clusterNodeMap`). It has no path, and the report lists it as a cluster row.
    pub(super) cluster: bool,
}

/// Every node of the tree with a group, and of the mounted cluster jewels. Nodes without a group
/// are the templates of cluster jewel nodes.
fn node_ids(graph: &PowerGraph<'_>) -> Vec<u32> {
    let tree = graph
        .tree
        .nodes
        .iter()
        .filter(|node| node.group_id.is_some())
        .map(|node| node.id);
    let clusters = graph
        .subgraphs
        .into_iter()
        .flat_map(|subgraphs| subgraphs.nodes.iter().map(|node| node.id));
    tree.chain(clusters).collect()
}

/// Whether the report lists a node of `info`: a node outside the ascendancies that is a small
/// passive, a notable, a keystone, or a mastery.
const fn is_report_node(info: NodeInfo<'_>) -> bool {
    info.ascendancy.is_none()
        && matches!(
            info.kind,
            NodeKind::Normal | NodeKind::Notable | NodeKind::Keystone | NodeKind::Mastery
        )
}

/// Selected effect of an allocated mastery.
fn selected_effect(spec: &TreeSpec, node_id: u32) -> Option<u32> {
    spec.mastery_effects
        .iter()
        .find(|(node, _)| *node == node_id)
        .map(|&(_, effect)| effect)
}

/// Whether another allocated mastery uses `effect` (`masteryEffectCanBeAssignedToNode`).
fn effect_taken(spec: &TreeSpec, node_id: u32, effect: u32) -> bool {
    spec.mastery_effects
        .iter()
        .any(|&(node, each)| each == effect && node != node_id && spec.nodes.contains(&node))
}

/// Inputs of the candidate list.
pub(super) struct CandidateSource<'a> {
    pub(super) graph: &'a PowerGraph<'a>,
    pub(super) spec: &'a TreeSpec,
    pub(super) paths: &'a NodePaths,
    pub(super) keys: &'a KeySource,
    /// The nodes that jewels let the spec allocate without a path.
    pub(super) unconnected: &'a [UnconnectedNodes],
    pub(super) max_depth: Option<u32>,
    /// Whether allocated nodes get a power. Only a single stat measures them.
    pub(super) allocated: bool,
}

impl CandidateSource<'_> {
    /// Unallocated nodes within the depth, with each free effect of their masteries, and the
    /// allocated nodes outside the ascendancies.
    pub(super) fn candidates(&self) -> Vec<Candidate> {
        let mut candidates = Vec::new();
        let shown = node_ids(self.graph)
            .into_iter()
            .filter(|&id| !self.graph.hidden(self.spec, id));
        for id in shown {
            let Some(info) = self.graph.node(id) else {
                continue;
            };
            let effect = selected_effect(self.spec, id);
            let allocated = self.spec.nodes.contains(&id)
                && (info.kind != NodeKind::Mastery || effect.is_some());
            if allocated {
                if self.allocated && is_report_node(info) && (info.has_stats() || effect.is_some())
                {
                    candidates.push(self.allocated_candidate(id, info, effect));
                }
            } else if info.kind == NodeKind::Mastery {
                self.push_mastery(&mut candidates, id, info);
            } else if info.has_stats()
                && matches!(
                    info.kind,
                    NodeKind::Normal | NodeKind::Notable | NodeKind::Keystone
                )
            {
                candidates.extend(self.unallocated_candidate(id, info, None));
            }
        }
        candidates
    }

    fn allocated_candidate(&self, id: u32, info: NodeInfo<'_>, effect: Option<u32>) -> Candidate {
        let path = depends(self.graph, self.spec, self.unconnected, id);
        Candidate {
            node_id: id,
            effect,
            allocated: true,
            points: Some(u32::try_from(path.len()).unwrap_or(u32::MAX).max(1)),
            path,
            report: true,
            key: self.key(id, info, effect, true),
            cluster: false,
        }
    }

    /// The notables and keystones that only cluster jewels grant, one for each name
    /// (`clusterNodeMap`). Each depth measures them.
    pub(super) fn cluster_candidates(&self) -> Vec<Candidate> {
        let mut names = HashSet::new();
        let mut nodes: Vec<&TreeNode> = self
            .graph
            .tree
            .nodes
            .iter()
            .filter(|node| {
                node.group_id.is_none()
                    && node.ascendancy_name.is_none()
                    && matches!(node.kind, NodeKind::Notable | NodeKind::Keystone)
                    && !node.stats.is_empty()
            })
            .collect();
        nodes.sort_unstable_by_key(|node| node.id);
        nodes.retain(|node| names.insert(node.name.as_str()));
        nodes
            .into_iter()
            .filter_map(|node| {
                let info = self.graph.node(node.id)?;
                Some(Candidate {
                    node_id: node.id,
                    effect: None,
                    allocated: false,
                    points: None,
                    path: Vec::new(),
                    report: false,
                    key: self.key(node.id, info, None, false),
                    cluster: true,
                })
            })
            .collect()
    }

    fn key(&self, id: u32, info: NodeInfo<'_>, effect: Option<u32>, allocated: bool) -> String {
        let effect = effect.map(|effect| {
            self.graph
                .tree
                .mastery_effect_stats(effect)
                .unwrap_or_default()
        });
        self.keys.key(id, info, effect, allocated)
    }

    fn push_mastery(&self, candidates: &mut Vec<Candidate>, id: u32, info: NodeInfo<'_>) {
        let Some(node) = self.graph.tree.node(id) else {
            return;
        };
        for &effect in &node.mastery_effect_ids {
            if !effect_taken(self.spec, id, effect) {
                candidates.extend(self.unallocated_candidate(id, info, Some(effect)));
            }
        }
    }

    /// The candidate of an unallocated node, or `None` when it is deeper than the limit.
    fn unallocated_candidate(
        &self,
        id: u32,
        info: NodeInfo<'_>,
        effect: Option<u32>,
    ) -> Option<Candidate> {
        let path = self.paths.path(id).unwrap_or_default();
        let points = (!path.is_empty()).then(|| u32::try_from(path.len()).unwrap_or(u32::MAX));
        // An unreachable node has the distance 1000 upstream, so only `All` measures it.
        if let Some(depth) = self.max_depth
            && points.is_none_or(|points| points > depth)
        {
            return None;
        }
        // `PoE` 2 gives no power to an unreachable ascendancy node, also at the depth `All`.
        if points.is_none() && info.ascendancy.is_some() && self.graph.tree.game == Game::Poe2 {
            return None;
        }
        Some(Candidate {
            node_id: id,
            effect,
            allocated: false,
            points,
            path,
            report: is_report_node(info),
            key: self.key(id, info, effect, false),
            cluster: false,
        })
    }
}
