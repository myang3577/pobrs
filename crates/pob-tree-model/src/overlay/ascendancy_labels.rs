//! The names of the ascendancies, at the centroids of their nodes.

use rustc_hash::FxHashSet;

use crate::geometry::Point;
use crate::layout::TreeGraph;

/// Centroids closer than this, in tree units, would draw their names over each other.
const OVERLAP_DISTANCE: f64 = 150.0;

/// The name of an ascendancy at the centroid of its nodes, in tree units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AscendancyLabel<'a> {
    pub(crate) name: &'a str,
    pub(crate) position: Point,
}

/// The centroid of the nodes of each ascendancy, in first-seen order.
fn centroids(graph: &TreeGraph) -> Vec<AscendancyLabel<'_>> {
    // A tree has a few dozen ascendancies, so a list is faster than a map.
    let mut sums: Vec<(&str, f64, f64, f64)> = Vec::new();
    for node in graph.nodes() {
        let Some(name) = node.ascendancy_name.as_deref() else {
            continue;
        };
        let (x, y) = (node.position.x, node.position.y);
        match sums.iter_mut().find(|sum| sum.0 == name) {
            Some(sum) => {
                sum.1 += 1.0;
                sum.2 += x;
                sum.3 += y;
            }
            None => sums.push((name, 1.0, x, y)),
        }
    }
    sums.into_iter()
        .map(|(name, count, x, y)| AscendancyLabel {
            name,
            position: Point::new(x / count, y / count),
        })
        .collect()
}

/// The name and the centroid of the nodes of each ascendancy, in first-seen order. Of names
/// that would overlap, one stays. The `PoE` 2 tree has replacement ascendancies, such as `Lich`
/// and `Abyssal Lich`, that share a centroid. An `active` ascendancy wins, then the shorter
/// (base) name, then the first-seen one.
pub(crate) fn ascendancy_labels<'a>(
    graph: &'a TreeGraph,
    active: &FxHashSet<&str>,
) -> Vec<AscendancyLabel<'a>> {
    let labels = centroids(graph);
    let mut ranked: Vec<usize> = (0..labels.len()).collect();
    ranked.sort_by_key(|&index| {
        let name = labels.get(index).map_or("", |label| label.name);
        (!active.contains(name), name.chars().count())
    });
    let mut kept = vec![false; labels.len()];
    let mut placed: Vec<Point> = Vec::new();
    for index in ranked {
        let Some(label) = labels.get(index) else {
            continue;
        };
        let overlaps = placed
            .iter()
            .any(|other| other.distance(label.position) < OVERLAP_DISTANCE);
        if !overlaps {
            placed.push(label.position);
            if let Some(keep) = kept.get_mut(index) {
                *keep = true;
            }
        }
    }
    labels
        .into_iter()
        .zip(kept)
        .filter_map(|(label, keep)| keep.then_some(label))
        .collect()
}
