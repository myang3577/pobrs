//! The `PoE` 2 ascendancy of the build in the center of the tree. Its art and its nodes show
//! there too, besides their place at the edge of the tree.

use rustc_hash::FxHashSet;

use crate::geometry::Point;
use crate::layout::{AscendancyOwner, ClassBackground, TreeGraph};
use crate::scene::{BuildMarks, NodeSet};

/// Ascendancy names that mean no ascendancy.
const UNASCENDED_NAMES: [&str; 3] = ["", "none", "unascended"];

/// The ascendancy that the build selects, unless it selects none.
pub(crate) fn explicit_ascendancy(build: &BuildMarks) -> Option<&str> {
    let name = build.ascendancy_name.as_deref()?.trim();
    let unascended = UNASCENDED_NAMES
        .iter()
        .any(|none| name.eq_ignore_ascii_case(none));
    (!unascended).then_some(name)
}

/// The ascendancies that have an allocated node.
pub(crate) fn allocated_ascendancies<'a>(
    graph: &'a TreeGraph,
    build: &BuildMarks,
) -> FxHashSet<&'a str> {
    build
        .allocated
        .iter()
        .filter_map(|&id| graph.node(id)?.ascendancy_name.as_deref())
        .collect()
}

/// The background of the ascendancy of the build: the selected ascendancy, else one with an
/// allocated node.
pub(crate) fn ascendancy_background<'a>(
    graph: &'a TreeGraph,
    build: &BuildMarks,
) -> Option<&'a ClassBackground> {
    let find = |matches: &dyn Fn(&str) -> bool| {
        graph
            .class_backgrounds()
            .iter()
            .find(|bg| bg.ascendancy_name.as_deref().is_some_and(matches))
    };
    explicit_ascendancy(build)
        .and_then(|selected| find(&|name| name.eq_ignore_ascii_case(selected)))
        .or_else(|| {
            let allocated = allocated_ascendancies(graph, build);
            find(&|name| allocated.contains(name))
        })
}

/// The nodes of the ascendancy of the build that show a second time in the center of the tree.
#[derive(Debug, Clone, PartialEq)]
pub struct CenterAscendancy {
    /// The nodes of the ascendancy.
    pub nodes: NodeSet,
    /// The way from a node to its copy in the center, in tree units.
    pub offset: Point,
}

impl CenterAscendancy {
    /// The ascendancy of `build` in the center of `graph`. `None` without an ascendancy, and in
    /// `PoE` 1, whose tree data has no class backgrounds.
    #[must_use]
    pub fn of(graph: &TreeGraph, build: &BuildMarks) -> Option<Self> {
        let background = ascendancy_background(graph, build)?;
        let display_name = background.ascendancy_name.as_deref()?;
        let class = graph
            .class_backgrounds()
            .iter()
            .find(|bg| bg.ascendancy_name.is_none() && bg.class_name == background.class_name)?;
        // An ascendancy can use the nodes of another one.
        let node_name = graph
            .ascendancies()
            .iter()
            .find(|asc| {
                asc.name == display_name
                    && asc.owner == AscendancyOwner::Class(background.class_name.clone())
            })
            .map(|asc| asc.node_name.as_str())?;
        let nodes = graph
            .nodes()
            .iter()
            .filter(|node| node.ascendancy_name.as_deref() == Some(node_name))
            .map(|node| node.id)
            .collect();
        Some(Self {
            nodes,
            offset: Point::new(
                class.center.x - background.center.x,
                class.center.y - background.center.y,
            ),
        })
    }
}

#[cfg(test)]
mod tests;
