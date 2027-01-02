//! Which node is under the pointer.

use rustc_hash::FxHashMap;

use crate::camera::Camera;
use crate::geometry::Point;
use crate::layout::{GraphNode, TreeGraph};
use crate::overlay::CenterAscendancy;
use crate::path::locked::is_hit_target;
use crate::radii::NodeRadii;
use crate::scene::NodeSet;

/// The side of a grid cell, in tree units.
const CELL_SIZE: f64 = 400.0;
/// The smallest pointer distance, in view pixels, that selects a node.
const MIN_GRAB_PX: f64 = 8.0;

/// The node indexes of a graph by grid cell, in ascending order.
#[derive(Debug)]
pub(crate) struct NodeGrid {
    cells: FxHashMap<(i64, i64), Vec<usize>>,
    min: (i64, i64),
    max: (i64, i64),
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "tree coordinates are far inside the i64 range"
)]
fn cell_of(value: f64) -> i64 {
    (value / CELL_SIZE).floor() as i64
}

impl NodeGrid {
    pub(crate) fn new(nodes: &[GraphNode]) -> Self {
        let mut cells: FxHashMap<(i64, i64), Vec<usize>> = FxHashMap::default();
        let mut min = (i64::MAX, i64::MAX);
        let mut max = (i64::MIN, i64::MIN);
        for (index, node) in nodes.iter().enumerate() {
            let cell = (cell_of(node.position.x), cell_of(node.position.y));
            min = (min.0.min(cell.0), min.1.min(cell.1));
            max = (max.0.max(cell.0), max.1.max(cell.1));
            cells.entry(cell).or_default().push(index);
        }
        Self { cells, min, max }
    }

    /// The indexes of the nodes within `reach` of the point on each axis, and maybe some more,
    /// in ascending order. `None` when the range covers more cells than the grid has: then a
    /// scan of all nodes is faster.
    fn near(&self, at: Point, reach: f64) -> Option<Vec<usize>> {
        let x0 = self.min.0.max(cell_of(at.x - reach));
        let x1 = self.max.0.min(cell_of(at.x + reach));
        let y0 = self.min.1.max(cell_of(at.y - reach));
        let y1 = self.max.1.min(cell_of(at.y + reach));
        let span = (x1 - x0 + 1).max(0).saturating_mul((y1 - y0 + 1).max(0));
        if usize::try_from(span).map_or(true, |span| span > self.cells.len()) {
            return None;
        }
        let mut indexes: Vec<usize> = (x0..=x1)
            .flat_map(|x| (y0..=y1).map(move |y| (x, y)))
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .copied()
            .collect();
        indexes.sort_unstable();
        Some(indexes)
    }
}

/// A pointer position to test against the nodes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitQuery<'a> {
    /// The camera of the view.
    pub camera: Camera,
    /// The pointer, in view pixels.
    pub point: Point,
    /// The grab radius of each node kind, in tree units.
    pub radii: NodeRadii,
    /// Skips the `PoE` 2 base class starts, which sprite mode hides behind the class wheel.
    pub skip_class_starts: bool,
    /// The nodes whose unlock constraint is unmet. The pointer finds them only when allocated,
    /// so that a click can remove them.
    pub locked: &'a NodeSet,
    /// The allocated nodes.
    pub allocated: &'a NodeSet,
    /// The ascendancy in the center of the tree, whose nodes the pointer finds there too.
    pub center: Option<&'a CenterAscendancy>,
}

impl TreeGraph {
    /// The node nearest to the pointer, when the pointer is on or near it. Of equally near
    /// nodes, the first in graph order wins. The start node and the mastery markers of the
    /// Atlas are never under the pointer.
    #[must_use]
    pub fn node_at(&self, query: &HitQuery<'_>) -> Option<&GraphNode> {
        self.nearest(query, query.camera, None).or_else(|| {
            let center = query.center?;
            self.nearest(
                query,
                query.camera.shifted(center.offset),
                Some(&center.nodes),
            )
        })
    }

    /// The node nearest to the pointer as `camera` draws the nodes, or the nodes of `only`.
    fn nearest(
        &self,
        query: &HitQuery<'_>,
        camera: Camera,
        only: Option<&NodeSet>,
    ) -> Option<&GraphNode> {
        let world = camera.unproject(query.point);
        let min_reach = MIN_GRAB_PX / query.camera.scale;
        let reach_of = |node: &GraphNode| self.node_radius(&query.radii, node).max(min_reach);
        let distance = |node: &GraphNode| {
            if (query.skip_class_starts && node.is_class_start())
                || self.atlas().is_some_and(|atlas| atlas.is_inert(node.id))
                || !is_hit_target(node.id, query.locked, query.allocated)
                || only.is_some_and(|only| !only.contains(&node.id))
            {
                return None;
            }
            let distance = node.position.distance(world);
            (distance <= reach_of(node)).then_some(distance)
        };
        let nodes = self.nodes();
        let candidates = self.grid().near(world, query.radii.max().max(min_reach));
        let mut best: Option<(f64, usize)> = None;
        let mut consider = |index: usize| {
            let Some(found) = nodes.get(index).and_then(distance) else {
                return;
            };
            if best.is_none_or(|(nearest, _)| found < nearest) {
                best = Some((found, index));
            }
        };
        match candidates {
            Some(indexes) => indexes.into_iter().for_each(&mut consider),
            None => (0..nodes.len()).for_each(&mut consider),
        }
        best.and_then(|(_, index)| nodes.get(index))
    }
}

/// The node in `nodes` nearest to `point` (in view pixels), when the pointer is on or near it.
/// Used to hit-test compare-only nodes outside the active [`TreeGraph`].
#[must_use]
pub fn node_at_slice(
    nodes: &[GraphNode],
    camera: Camera,
    point: Point,
    radii: NodeRadii,
) -> Option<&GraphNode> {
    let world = camera.unproject(point);
    let min_reach = MIN_GRAB_PX / camera.scale;
    let mut best: Option<(f64, usize)> = None;
    for (index, node) in nodes.iter().enumerate() {
        let reach = radii.of(node.kind).max(min_reach);
        let distance = node.position.distance(world);
        if distance <= reach && best.is_none_or(|(nearest, _)| distance < nearest) {
            best = Some((distance, index));
        }
    }
    best.and_then(|(_, index)| nodes.get(index))
}

#[cfg(test)]
mod tests;
