//! Hover targeting, Shift trace stepping, and debounced hover diff synchronization for [`TreeTab`].

use std::sync::Arc;

use gpui::{Context, Pixels, Window};
use pob_tree_model::layout::NodeStyle;
use pob_tree_model::overlay::WeaponSet;
use pob_tree_model::path::{PathFinder, Trace, count_unallocated_nodes};
use pob_tree_model::scene::{NodeSet, PointerMarks};

use super::{Hover, weapon_set};
use crate::tabs::tree::TreeTab;
use crate::tabs::tree::canvas::{DeferredMove, resolve_deferred_move};
use crate::tabs::tree::overlay::tooltip::NodeTooltip;

struct TraceOutcome {
    tracing: bool,
    rejected: bool,
    path: Option<Vec<u32>>,
}

type HoverCompute = (
    Option<Hover>,
    PointerMarks,
    Option<(u32, NodeStyle, Option<Vec<u32>>, bool)>,
);

impl TreeTab {
    /// Ends the hover when the pointer leaves the window, which sends no move off the canvas.
    pub(crate) fn pointer_left_window(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.sync_tooltip_lock(window, cx) {
            self.pointer.deferred_move = Some(DeferredMove::Exited);
            return;
        }
        // The path to the node of the popup stays in view.
        if self.pointer.hover.is_some() && !self.choice_popup.is_open() {
            self.set_hover(None, cx);
        }
    }

    /// Applies the last pointer position observed while the tooltip was Alt-locked.
    pub(crate) fn follow_deferred_move(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !window.is_window_active() {
            self.pointer.deferred_move = None;
            if self.pointer.hover.is_some() {
                self.set_hover(None, cx);
            }
            return;
        }
        let Some(moved) = self.pointer.deferred_move.take() else {
            return;
        };
        let next = resolve_deferred_move(moved, self.pointer.origin, self.view.size, |at| {
            self.node_at(at)
        });
        self.set_hover(next, cx);
    }

    /// Hovers `hover` (a node and the window position of the pointer), or nothing.
    pub(crate) fn set_hover(
        &mut self,
        hover: Option<(u32, gpui::Point<Pixels>)>,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        let marks = &tree.build.marks;
        let mode = weapon_set(self.alloc_mode);
        let finder = tree.build.finder();
        let trace_out = match self.choice_popup.traced_path() {
            Some(path) => TraceOutcome {
                tracing: true,
                rejected: false,
                path: Some(path.to_vec()),
            },
            None => step_trace(&mut self.pointer.trace, hover, &tree.build.graph, |id| {
                finder.path_in(id, mode)
            }),
        };
        let effective_hover = (!trace_out.rejected).then_some(hover).flatten();
        let (next_hover, mut next, hover_meta) = compute_hover_marks(
            effective_hover,
            &trace_out,
            &tree.build.graph,
            &marks.allocated,
            &marks.annotations.anointed,
            &finder,
            mode,
            self.power_report.previewed_node(),
        );
        self.pointer.hover = next_hover;
        self.sync_hover_diff(hover_meta, &mut next, cx);
        self.apply_pointer_marks(next);
        cx.notify();
    }

    fn sync_hover_diff(
        &mut self,
        hover_meta: Option<(u32, NodeStyle, Option<Vec<u32>>, bool)>,
        next: &mut PointerMarks,
        cx: &mut Context<Self>,
    ) {
        let build = self.role.preview_build(cx);
        let (Some((node_id, kind, path_opt, granted)), Some(build)) = (hover_meta, build) else {
            self.diff.clear_preview();
            return;
        };
        let rev = self.shown_revision(cx);
        self.diff.request_into(
            self.session.clone(),
            (build, rev),
            self.alloc_mode,
            node_id,
            kind,
            path_opt.as_deref(),
            granted,
            |tab: &mut Self| &mut tab.diff,
            Self::on_diff_updated,
            cx,
        );
        if let Some(preview) = self.diff.preview()
            && !preview.allocated
            && !preview.granted
            && preview.node_id == node_id
        {
            next.refund = preview.removed_nodes.iter().copied().collect();
        }
    }

    pub(crate) fn on_diff_updated(&mut self, cx: &mut Context<Self>) {
        let mut next = (*self.marks).clone();
        let refund: NodeSet = self
            .diff
            .preview()
            .filter(|p| !p.allocated && !p.granted && Some(p.node_id) == next.hover)
            .map_or_default(|p| p.removed_nodes.iter().copied().collect());
        if next.refund != refund {
            next.refund = refund;
            self.apply_pointer_marks(next);
        }
        cx.notify();
    }

    fn apply_pointer_marks(&mut self, next: PointerMarks) {
        if *self.marks != next {
            let base_pointer = self.base_pointer();
            self.marks = Arc::new(next);
            self.overlay_revision += 1;
            if self.base_pointer() != base_pointer {
                self.base_revision += 1;
            }
        }
    }

    /// Computes the hover again, as after a change of the build or of the allocation mode.
    pub(crate) fn refresh_hover(&mut self, cx: &mut Context<Self>) {
        let hover = self
            .pointer
            .hover
            .as_ref()
            .map(|hover| (hover.node, hover.window_position));
        let still = hover.filter(|(node, _)| {
            self.tree.as_ref().is_some_and(|tree| {
                tree.build.graph.contains(*node) || tree.build.compare_only_nodes.contains_key(node)
            })
        });
        self.set_hover(still, cx);
    }
}

/// The path that the list of the best passives counts to passive `id`. No path leads to a mastery
/// before a passive next to it is allocated, so its path goes through the closest of them.
pub(super) fn list_path(
    finder: &PathFinder<'_>,
    id: u32,
    mode: Option<WeaponSet>,
) -> Option<Vec<u32>> {
    finder.path_in(id, mode).or_else(|| {
        let node = finder.graph().node(id)?;
        if node.kind != NodeStyle::Mastery {
            return None;
        }
        let mut path = finder
            .neighbors(id)
            .filter_map(|next| finder.path_in(next, mode))
            .filter(|path| !path.is_empty())
            .min_by_key(Vec::len)?;
        path.push(id);
        Some(path)
    })
}

fn step_trace(
    trace_slot: &mut Option<Trace>,
    hover: Option<(u32, gpui::Point<Pixels>)>,
    graph: &pob_tree_model::layout::TreeGraph,
    path_of: impl Fn(u32) -> Option<Vec<u32>>,
) -> TraceOutcome {
    let Some(trace) = trace_slot else {
        return TraceOutcome {
            tracing: false,
            rejected: false,
            path: None,
        };
    };
    trace.step(hover.map(|(id, _)| id), graph, path_of);
    TraceOutcome {
        tracing: true,
        rejected: trace.rejected,
        path: (!trace.nodes.is_empty()).then(|| trace.nodes.clone()),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Hover marks combine graph, allocation, granted annotations, path finder, and the row of the list."
)]
fn compute_hover_marks(
    effective_hover: Option<(u32, gpui::Point<Pixels>)>,
    trace_out: &TraceOutcome,
    graph: &pob_tree_model::layout::TreeGraph,
    allocated: &NodeSet,
    anointed: &NodeSet,
    finder: &PathFinder<'_>,
    mode: Option<WeaponSet>,
    previewed_row: Option<u32>,
) -> HoverCompute {
    let mut next = PointerMarks {
        tracing: trace_out.tracing,
        ..PointerMarks::default()
    };
    let mut hover_meta = None;
    let next_hover = effective_hover.map(|(node, window_position)| {
        let path_opt = trace_out
            .path
            .as_ref()
            .filter(|t| t.last() == Some(&node))
            .cloned()
            .or_else(|| finder.path_in(node, mode));
        let path = path_opt.clone().unwrap_or_default();
        let path_length = count_unallocated_nodes(&path, allocated);
        let traced_nodes = trace_out
            .path
            .as_ref()
            .filter(|t| t.contains(&node))
            .map(Vec::len);
        next.hover = Some(node);
        next.path = trace_out.path.clone().unwrap_or(path);
        if let Some(gnode) = graph.node(node) {
            let granted = !allocated.contains(&node) && anointed.contains(&node);
            hover_meta = Some((node, gnode.kind, path_opt, granted));
        }
        Hover {
            node,
            window_position,
            path_length,
            traced_nodes,
        }
    });

    if next.path.is_empty()
        && let Some(row_id) = previewed_row
        && let Some(row_path) = list_path(finder, row_id, mode)
        && !row_path.is_empty()
    {
        next.path = row_path;
    }

    (next_hover, next, hover_meta)
}
