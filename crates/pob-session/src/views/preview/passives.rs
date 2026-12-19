//! The Passive Tree section of the Preview tab: the allocated keystones, ascendancy notables, and
//! notables of the active tree spec.

use std::collections::BTreeSet;

use crate::BuildView;
use crate::views::tree::nodes::{TreeNodeKind, TreeNodeView};

/// An allocated passive of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewPassive<'a> {
    /// Node ID.
    pub id: u32,
    /// The name that the tree shows for the node.
    pub name: &'a str,
}

/// The allocated passives of the Passive Tree section, each list sorted by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PreviewPassives<'a> {
    /// Keystones.
    pub keystones: Vec<PreviewPassive<'a>>,
    /// Notables of the ascendancy.
    pub ascendancy_notables: Vec<PreviewPassive<'a>>,
    /// The other notables.
    pub notables: Vec<PreviewPassive<'a>>,
}

impl PreviewPassives<'_> {
    /// Whether all lists are empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.keystones.is_empty() && self.ascendancy_notables.is_empty() && self.notables.is_empty()
    }
}

/// Whether the active tree spec allocates more than one node, so more than the class start.
#[must_use]
pub fn has_allocated_tree(build: &BuildView) -> bool {
    build.allocated_nodes.iter().collect::<BTreeSet<_>>().len() > 1
}

/// The name that the tree shows for `node`: the name of a Timeless Jewel that replaces the node,
/// else the name of its node override (a tattoo, runegraft, or variant), else its own name. A
/// Timeless Jewel that only adds stats keeps the node name, and so the name of its tattoo.
fn shown_name<'a>(build: &'a BuildView, node: &'a TreeNodeView) -> &'a str {
    let timeless = build
        .tree_annotations
        .timeless_nodes
        .iter()
        .find(|entry| entry.node_id == node.id && entry.replaced)
        .map(|entry| entry.display_name.as_str());
    let overridden = build
        .node_overrides
        .iter()
        .find(|entry| entry.node_id == node.id)
        .map(|entry| entry.name.as_str());
    [timeless, overridden]
        .into_iter()
        .flatten()
        .find(|name| !name.is_empty())
        .unwrap_or(&node.name)
}

fn sorted(mut passives: Vec<PreviewPassive<'_>>) -> Vec<PreviewPassive<'_>> {
    passives.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(right.name))
            .then_with(|| left.id.cmp(&right.id))
    });
    passives
}

/// The allocated keystones and notables of the active tree spec. `tree_node` finds a node of the
/// passive tree; the mounted cluster jewel nodes come from the build.
#[must_use]
pub fn preview_passives<'a>(
    build: &'a BuildView,
    tree_node: impl Fn(u32) -> Option<&'a TreeNodeView>,
) -> PreviewPassives<'a> {
    let node_of = |id: u32| {
        build
            .cluster_graph
            .nodes
            .iter()
            .find(|node| node.id == id)
            .or_else(|| tree_node(id))
    };
    let mut passives = PreviewPassives::default();
    let allocated: BTreeSet<u32> = build.allocated_nodes.iter().copied().collect();
    for node in allocated.into_iter().filter_map(node_of) {
        let list = match node.kind {
            TreeNodeKind::Keystone => &mut passives.keystones,
            TreeNodeKind::Notable if node.ascendancy => &mut passives.ascendancy_notables,
            TreeNodeKind::Notable => &mut passives.notables,
            TreeNodeKind::Normal
            | TreeNodeKind::Mastery
            | TreeNodeKind::Socket
            | TreeNodeKind::Start => continue,
        };
        list.push(PreviewPassive {
            id: node.id,
            name: shown_name(build, node),
        });
    }
    PreviewPassives {
        keystones: sorted(passives.keystones),
        ascendancy_notables: sorted(passives.ascendancy_notables),
        notables: sorted(passives.notables),
    }
}
