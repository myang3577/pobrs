//! The comparison of the active tree set with another one: the select of that tree set, and the
//! marks of the differences.

use gpui::{
    App, Context, Entity, IntoElement, ParentElement, Styled, Subscription, Task, div, prelude::*,
    px,
};
use pob_build::TreeSpecDiff;
use pob_session::BuildView;
use pob_session::views::tree::cluster::ClusterGraphView;
use pob_session::views::tree::nodes::{TreeNodeKind, TreeNodeView};
use pob_tree_model::layout::TreeGraph;
use pob_tree_model::overlay::SpecCompare;
use pob_tree_model::scene::NodeSet;
use rubigo::{Button, IconName, Select, SelectEvent};
use rustc_hash::FxHashMap;

use super::spec_select::{MANAGE_TREES_LABEL, spec_list_text};
use super::{empty_select, sync_select_labels};
use crate::session::SessionController;
use crate::tabs::tree::model::cluster_node;

/// Key identifying a `(base_spec, target_spec)` pair in a build generation.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PairKey {
    generation: u64,
    active_spec: u32,
    target_spec: u32,
}

/// Converts a [`TreeSpecDiff`] into the canvas [`SpecCompare`] marks and mastery diff map.
#[must_use]
pub(crate) fn spec_compare_overlay(diff: &TreeSpecDiff) -> (SpecCompare, FxHashMap<u32, u32>) {
    let added: NodeSet = diff.added_nodes.iter().copied().collect();
    let removed: NodeSet = diff.removed_nodes.iter().copied().collect();
    let mut moved: NodeSet = NodeSet::default();
    for ws in &diff.weapon_set_diffs {
        for &id in ws.added_nodes.iter().chain(&ws.removed_nodes) {
            if !added.contains(&id) && !removed.contains(&id) {
                moved.insert(id);
            }
        }
    }
    for &id in &diff.changed_overrides {
        if !added.contains(&id) && !removed.contains(&id) {
            moved.insert(id);
        }
    }
    let mut changed: NodeSet = diff.changed_jewels.iter().copied().collect();
    let mut compared_masteries = FxHashMap::default();
    for &(node_id, effect_id) in &diff.added_masteries {
        compared_masteries.insert(node_id, effect_id);
    }
    for change in &diff.changed_masteries {
        changed.insert(change.node_id);
        compared_masteries.insert(change.node_id, change.to_effect);
    }
    (
        SpecCompare {
            added,
            removed,
            moved,
            changed,
            compare_only_nodes: Vec::new(),
            compare_only_edges: Vec::new(),
        },
        compared_masteries,
    )
}

/// Populates `overlay.compare_only_nodes` and `overlay.compare_only_edges` from the compared
/// spec's cluster subgraph for allocated nodes outside `active_graph`, returning their tooltip
/// views (`PassiveTreeView.lua:325-338,1126-1166`).
#[must_use]
pub(crate) fn enrich_compare_only(
    overlay: &mut SpecCompare,
    compared_cluster: &ClusterGraphView,
    active_graph: &TreeGraph,
    active_allocated: &NodeSet,
) -> FxHashMap<u32, TreeNodeView> {
    let mut views = FxHashMap::default();
    let mut compare_only_ids = NodeSet::default();
    overlay.compare_only_nodes.clear();
    overlay.compare_only_edges.clear();
    for node in &compared_cluster.nodes {
        if !active_graph.contains(node.id)
            && overlay.added.contains(&node.id)
            && node.kind != TreeNodeKind::Start
        {
            compare_only_ids.insert(node.id);
            overlay.compare_only_nodes.push(cluster_node(node));
            views.insert(node.id, node.clone());
        }
    }
    if !compare_only_ids.is_empty() {
        let in_compared = |id: u32| {
            overlay.added.contains(&id)
                || (active_allocated.contains(&id) && !overlay.removed.contains(&id))
        };
        for &[from, to] in &compared_cluster.edges {
            if (compare_only_ids.contains(&from) || compare_only_ids.contains(&to))
                && in_compared(from)
                && in_compared(to)
            {
                overlay.compare_only_edges.push((from, to));
            }
        }
    }
    views
}

/// State of the `Compare:` spec control and its asynchronously loaded [`TreeSpecDiff`].
pub(crate) struct SpecCompareState {
    generation: u64,
    comparing: bool,
    compare_spec: u32,
    spec_ids: Vec<u32>,
    last_labels: Vec<String>,
    select: Entity<Select>,
    pair_key: Option<PairKey>,
    request_revision: Option<u64>,
    overlay: Option<SpecCompare>,
    compared_cluster: ClusterGraphView,
    compared_masteries: FxHashMap<u32, u32>,
    task: Option<Task<()>>,
    _subscription: Subscription,
}

impl SpecCompareState {
    /// Creates the spec compare control.
    pub(crate) fn new<V: 'static>(
        access: fn(&mut V) -> &mut Self,
        on_changed: fn(&mut V, &mut Context<V>),
        on_manage: fn(&mut V, &mut Context<V>),
        cx: &mut Context<V>,
    ) -> Self {
        let select = empty_select("tree-spec-compare-select", "Compared tree", cx);
        let select_ref = select.clone();
        let subscription = cx.subscribe(&select, move |view, _, event, cx| {
            if let SelectEvent::Change(index) = *event {
                let state = access(view);
                if index == state.spec_ids.len() {
                    let current_ix = state
                        .spec_ids
                        .iter()
                        .position(|&id| id == state.compare_spec);
                    select_ref.update(cx, |s, cx| s.set_selected(current_ix, cx));
                    on_manage(view, cx);
                } else if let Some(&id) = state.spec_ids.get(index) {
                    state.compare_spec = id;
                    on_changed(view, cx);
                }
            }
        });
        Self {
            generation: 0,
            comparing: false,
            compare_spec: 1,
            spec_ids: Vec::new(),
            last_labels: Vec::new(),
            select,
            pair_key: None,
            request_revision: None,
            overlay: None,
            compared_cluster: ClusterGraphView::default(),
            compared_masteries: FxHashMap::default(),
            task: None,
            _subscription: subscription,
        }
    }

    #[must_use]
    pub(crate) fn overlay(&self) -> Option<&SpecCompare> {
        self.overlay.as_ref()
    }

    #[must_use]
    pub(crate) const fn compared_cluster(&self) -> &ClusterGraphView {
        &self.compared_cluster
    }

    #[must_use]
    pub(crate) fn compared_mastery(&self, node_id: u32) -> Option<u32> {
        self.compared_masteries.get(&node_id).copied()
    }

    pub(crate) fn set_comparing(&mut self, comparing: bool) {
        self.comparing = comparing;
        if !comparing {
            self.clear_diff();
        }
    }

    #[cfg(test)]
    pub(crate) fn set_compare_spec(&mut self, spec: u32) {
        self.compare_spec = spec;
    }

    fn clear_diff(&mut self) {
        self.pair_key = None;
        self.request_revision = None;
        self.overlay = None;
        self.compared_cluster = ClusterGraphView::default();
        self.compared_masteries.clear();
        self.task = None;
    }

    /// Synchronizes available specs and fetches the spec diff when comparing two distinct specs.
    pub(crate) fn sync<V: 'static>(
        &mut self,
        session: &Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        on_done: fn(&mut V, &mut Context<V>),
        cx: &mut Context<V>,
    ) {
        let (generation, revision, build) = {
            let session = session.read(cx);
            (
                session.build_generation(),
                session.build_revision(),
                session.build().cloned(),
            )
        };
        if self.generation != generation {
            self.generation = generation;
            self.comparing = false;
            self.compare_spec = 1;
            self.clear_diff();
        }
        let Some(build) = build else {
            self.spec_ids.clear();
            self.clear_diff();
            return;
        };
        self.sync_select(&build, cx);

        if !self.comparing || self.compare_spec == build.sets.active_spec {
            self.clear_diff();
            return;
        }
        let next_pair = PairKey {
            generation,
            active_spec: build.sets.active_spec,
            target_spec: self.compare_spec,
        };
        if self.pair_key.as_ref() == Some(&next_pair) && self.request_revision == Some(revision) {
            return;
        }
        // Keep the previous overlay visible while refetching the same pair after a build edit.
        if self.pair_key.as_ref() != Some(&next_pair) {
            self.overlay = None;
            self.compared_cluster = ClusterGraphView::default();
            self.compared_masteries.clear();
        }
        self.pair_key = Some(next_pair.clone());
        self.request_revision = Some(revision);

        let base = build.sets.active_spec;
        let target = self.compare_spec;
        let query = session.read(cx).query(
            move |session| {
                let diff = session.compare_tree_specs(base, target)?;
                let cluster = session.spec_cluster_graph(target)?;
                Ok((diff, cluster))
            },
            cx,
        );
        self.task = Some(cx.spawn(async move |this, cx| {
            let diff_result = query.await;
            let _ = this.update(cx, |view, cx| {
                let state = access(view);
                if state.pair_key.as_ref() != Some(&next_pair)
                    || state.request_revision != Some(revision)
                {
                    return;
                }
                if let Ok((diff, cluster)) = diff_result {
                    let (overlay, masteries) = spec_compare_overlay(&diff);
                    state.overlay = Some(overlay);
                    state.compared_cluster = cluster;
                    state.compared_masteries = masteries;
                } else {
                    state.overlay = None;
                    state.compared_cluster = ClusterGraphView::default();
                    state.compared_masteries.clear();
                }
                on_done(view, cx);
            });
        }));
    }

    fn sync_select(&mut self, build: &BuildView, cx: &mut App) {
        let max_spec = u32::try_from(build.sets.tree_specs.len())
            .unwrap_or(1)
            .max(1);
        self.compare_spec = self.compare_spec.clamp(1, max_spec);
        let ids: Vec<u32> = build.sets.tree_specs.iter().map(|s| s.id).collect();
        let mut labels: Vec<String> = build.sets.tree_specs.iter().map(spec_list_text).collect();
        labels.push(MANAGE_TREES_LABEL.to_owned());
        let selected = ids.iter().position(|&id| id == self.compare_spec);
        self.spec_ids = ids;
        self.comparing &= self.has_another();
        sync_select_labels(&self.select, &mut self.last_labels, labels, selected, cx);
    }

    /// Whether the tree shows the differences from the compared tree set.
    #[must_use]
    pub(crate) const fn is_comparing(&self) -> bool {
        self.comparing
    }

    /// Whether there is another tree set to compare with.
    #[must_use]
    pub(crate) const fn has_another(&self) -> bool {
        self.spec_ids.len() > 1
    }

    /// Starts to compare with a tree set other than `active`.
    pub(crate) fn compare_with_another(&mut self, active: u32) {
        if self.compare_spec == active
            && let Some(&other) = self.spec_ids.iter().find(|&&id| id != active)
        {
            self.compare_spec = other;
        }
        self.comparing = true;
    }

    /// The select of the compared tree set and the button that ends the comparison, while there
    /// is one.
    pub(crate) fn render<V: 'static>(
        &self,
        on_end: fn(&mut V, &mut Context<V>),
        cx: &Context<V>,
    ) -> Option<impl IntoElement + use<V>> {
        self.comparing.then(|| {
            div()
                .debug_selector(|| "tree-compare".to_owned())
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .child("Compared with")
                .child(div().w(px(150.)).child(self.select.clone()))
                .child(
                    Button::new("tree-compare-end", "End the comparison")
                        .icon_only(IconName::X)
                        .on_click(cx.listener(move |view, _, _, cx| on_end(view, cx))),
                )
        })
    }
}

#[cfg(test)]
mod tests {
    use pob_build::{MasteryChange, TreeSpecDiff, WeaponSetDiff};

    use super::spec_compare_overlay;

    #[test]
    fn excludes_added_and_removed_nodes_from_moved_set() {
        let diff = TreeSpecDiff {
            added_nodes: vec![10],
            removed_nodes: vec![20],
            changed_overrides: vec![10, 20, 30],
            changed_jewels: vec![40],
            added_masteries: vec![(50, 500)],
            changed_masteries: vec![MasteryChange {
                node_id: 60,
                from_effect: 600,
                to_effect: 601,
            }],
            weapon_set_diffs: vec![WeaponSetDiff {
                set_number: 1,
                added_nodes: vec![10, 31],
                removed_nodes: vec![20, 32],
            }],
            ..TreeSpecDiff::default()
        };
        let (overlay, masteries) = spec_compare_overlay(&diff);
        assert!(overlay.added.contains(&10));
        assert!(overlay.removed.contains(&20));
        assert!(overlay.moved.contains(&30));
        assert!(overlay.moved.contains(&31));
        assert!(overlay.moved.contains(&32));
        assert!(!overlay.moved.contains(&10));
        assert!(!overlay.moved.contains(&20));
        assert!(overlay.changed.contains(&40));
        assert!(overlay.changed.contains(&60));
        assert_eq!(masteries.get(&50), Some(&500));
        assert_eq!(masteries.get(&60), Some(&601));
    }

    #[test]
    fn enrich_compare_only_collects_allocated_cluster_nodes_outside_active_graph() {
        use pob_core::Game;
        use pob_session::views::tree::cluster::ClusterGraphView;
        use pob_session::views::tree::nodes::TreeNodeKind;
        use pob_tree_model::geometry::Point;
        use pob_tree_model::layout::{GraphNode, NodeStyle, TreeGraph};
        use pob_tree_model::scene::NodeSet;

        use super::enrich_compare_only;
        use crate::tabs::tree::model::test_tree_node;

        let active_graph = TreeGraph::from_parts(
            Game::Poe1,
            vec![GraphNode::new(5, NodeStyle::Socket, Point::new(0.0, 0.0))],
            Vec::new(),
        );
        let active_allocated: NodeSet = [5].into_iter().collect();
        let diff = TreeSpecDiff {
            added_nodes: vec![70_000],
            ..TreeSpecDiff::default()
        };
        let (mut overlay, _) = spec_compare_overlay(&diff);
        let mut notable = test_tree_node(70_000, TreeNodeKind::Notable, "Feed the Fury");
        notable.x = 40.0;
        let unalloc_cluster = test_tree_node(70_001, TreeNodeKind::Normal, "Unallocated");
        let cluster = ClusterGraphView {
            nodes: vec![notable, unalloc_cluster],
            edges: vec![[5, 70_000], [70_000, 70_001]],
        };

        let views = enrich_compare_only(&mut overlay, &cluster, &active_graph, &active_allocated);
        assert_eq!(overlay.compare_only_nodes.len(), 1);
        assert_eq!(overlay.compare_only_nodes[0].id, 70_000);
        assert_eq!(overlay.compare_only_edges, vec![(5, 70_000)]);
        assert_eq!(
            views.get(&70_000).map(|n| n.name.as_str()),
            Some("Feed the Fury")
        );
        assert!(!views.contains_key(&70_001));
    }
}
