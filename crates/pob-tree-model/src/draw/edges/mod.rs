//! The edges: connector art, plain strokes, and the marks of paths on them.

mod connector;
mod route;
#[cfg(test)]
mod tests;

use rustc_hash::FxHashSet;

use self::connector::{ConnectorEdge, ConnectorState, Connectors};
use self::route::{Overlay, Tints};
use super::frame::Frame;
use super::items::{DrawItem, Segment, Stroke};
use super::palette;
use crate::color::Rgba;
use crate::geometry::Point;
use crate::layout::{Edge, GraphNode, OrbitArc};
use crate::overlay::WeaponSet;

/// The width of the edges of the Split Personality paths.
const CLASS_START_WIDTH: f64 = 4.0;
const PLAIN_WIDTH: f64 = 1.0;
const ALLOCATED_WIDTH: f64 = 2.5;
const PATH_WIDTH: f64 = 3.0;
const WEAPON_SETS: [WeaponSet; 3] = [WeaponSet::First, WeaponSet::Second, WeaponSet::Third];

/// Pushes every visible edge.
pub(super) fn push_edges(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    let mut pass = EdgePass::new(frame, Layer::All);
    pass.add_all(out, frame.graph.edges());
    pass.finish(out);
}

/// Pushes the edges of the previewed path only, and returns their end nodes.
pub(super) fn push_path_edges(out: &mut Vec<DrawItem>, frame: &Frame<'_>) -> FxHashSet<u32> {
    if frame.path.is_empty() {
        return FxHashSet::default();
    }
    let graph = frame.graph;
    // Only the edges of the path nodes, in graph order, so that the first edge that joins the
    // path to the allocated nodes is the same as in a draw of all edges.
    let mut positions: Vec<usize> = frame
        .path
        .iter()
        .flat_map(|&id| graph.edges_of(id))
        .copied()
        .collect();
    positions.sort_unstable();
    positions.dedup();
    let all = graph.edges();
    let mut pass = EdgePass::new(frame, Layer::Path);
    pass.add_all(
        out,
        positions.iter().filter_map(|&position| all.get(position)),
    );
    pass.finish(out)
}

/// Pushes the edges between the Split Personality sockets and the class start.
pub(super) fn push_class_start_path(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    let nodes = &frame.build.annotations.class_start_nodes;
    if nodes.is_empty() {
        return;
    }
    let graph = frame.graph;
    let segments = graph
        .edges()
        .iter()
        .filter(|edge| nodes.contains(&edge.from) && nodes.contains(&edge.to))
        .filter_map(|edge| {
            let from = graph.node(edge.from)?;
            let to = graph.node(edge.to)?;
            Some(route::segment(
                frame.camera,
                ends(frame, from, to),
                edge.arc,
            ))
        })
        .collect();
    push_stroke(out, segments, palette::CLASS_START_PATH, CLASS_START_WIDTH);
}

/// Which edges a pass draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// Every edge.
    All,
    /// Only the edges of the previewed path, over a base layer that has the others.
    Path,
}

/// An edge with a part in the view.
struct VisibleEdge<'a> {
    from: &'a GraphNode,
    to: &'a GraphNode,
    ends: (Point, Point),
    arc: Option<OrbitArc>,
}

/// One pass over the edges. Connector art of `Normal` edges draws at once; the strokes and the
/// art above them wait in buckets until [`EdgePass::finish`].
struct EdgePass<'f, 'a> {
    frame: &'f Frame<'a>,
    layer: Layer,
    tints: Tints<'a>,
    /// The connector art. `None` strokes every edge.
    connectors: Option<Connectors<'a>>,
    plain: Vec<Segment>,
    lit: Vec<Segment>,
    sets: [Vec<Segment>; 3],
    path: Vec<Segment>,
    active: Vec<DrawItem>,
    intermediate: Vec<DrawItem>,
    /// The end nodes of the drawn edges of the path.
    path_ends: FxHashSet<u32>,
}

impl<'f, 'a> EdgePass<'f, 'a> {
    fn new(frame: &'f Frame<'a>, layer: Layer) -> Self {
        Self {
            frame,
            layer,
            tints: Tints::new(frame),
            connectors: frame.art.map(|art| Connectors::new(art, frame.camera)),
            plain: Vec::new(),
            lit: Vec::new(),
            sets: Default::default(),
            path: Vec::new(),
            active: Vec::new(),
            intermediate: Vec::new(),
            path_ends: FxHashSet::default(),
        }
    }

    fn add_all<'e>(&mut self, out: &mut Vec<DrawItem>, edges: impl IntoIterator<Item = &'e Edge>) {
        let graph: &'a _ = self.frame.graph;
        let mut joined = false;
        for edge in edges {
            let (Some(from), Some(to)) = (graph.node(edge.from), graph.node(edge.to)) else {
                continue;
            };
            if !route::is_shown(self.frame, from, to) {
                continue;
            }
            let ends = ends(self.frame, from, to);
            // An edge off the view still counts for the join, as the edges after it depend on it.
            if route::is_visible(self.frame.camera, self.frame.size, ends, edge.arc) {
                let visible = VisibleEdge {
                    from,
                    to,
                    ends,
                    arc: edge.arc,
                };
                self.place(out, &visible, joined);
            }
            joined = joined || route::joins_path_start(self.frame, from.id, to.id);
        }
    }

    fn place(&mut self, out: &mut Vec<DrawItem>, edge: &VisibleEdge<'a>, joined: bool) {
        let overlay = route::overlay(self.frame, edge.from.id, edge.to.id, joined);
        match (overlay, self.layer) {
            (Overlay::Path, _) => self.place_path(edge),
            // The base layer already has the edges that are not on the path.
            (_, Layer::Path) => {}
            (Overlay::WeaponSet(set), Layer::All) => {
                let segment = self.segment(edge);
                self.sets[set_index(set)].push(segment);
            }
            (Overlay::None, Layer::All) => self.place_standard(out, edge),
        }
    }

    /// An edge in its allocation state: `Normal` art draws at once, `Active` art waits above
    /// the plain strokes.
    fn place_standard(&mut self, out: &mut Vec<DrawItem>, edge: &VisibleEdge<'a>) {
        let frame = self.frame;
        let state = ConnectorState::of(
            frame.is_allocated(edge.from.id),
            frame.is_allocated(edge.to.id),
        );
        let drawn = match state {
            ConnectorState::Active => self.push_connector(None, edge, state),
            _ => self.push_connector(Some(out), edge, state),
        };
        if !drawn {
            let segment = self.segment(edge);
            match state {
                ConnectorState::Active => self.lit.push(segment),
                _ => self.plain.push(segment),
            }
        }
    }

    fn place_path(&mut self, edge: &VisibleEdge<'a>) {
        self.path_ends.extend([edge.from.id, edge.to.id]);
        if !self.push_connector(None, edge, ConnectorState::Intermediate) {
            let segment = self.segment(edge);
            self.path.push(segment);
        }
    }

    /// Pushes the connector art of the edge to `out`, else to the bucket of `state`. False when
    /// the edge must draw as a stroke.
    fn push_connector(
        &mut self,
        out: Option<&mut Vec<DrawItem>>,
        edge: &VisibleEdge<'a>,
        state: ConnectorState,
    ) -> bool {
        let frame = self.frame;
        let (Some(art), Some(connectors)) = (frame.art, self.connectors.as_mut()) else {
            return false;
        };
        if route::must_stroke(frame, edge.from.id, edge.to.id) {
            return false;
        }
        let input = ConnectorEdge {
            from: edge.ends.0,
            to: edge.ends.1,
            arc: edge.arc,
            art: art.connector_art_name(edge.from, edge.to),
            state,
            tint: self.tints.of(edge.from, edge.to),
        };
        let bucket = match (out, state) {
            (Some(out), _) => out,
            (None, ConnectorState::Active) => &mut self.active,
            (None, _) => &mut self.intermediate,
        };
        connectors.push(bucket, &input)
    }

    fn segment(&self, edge: &VisibleEdge<'a>) -> Segment {
        route::segment(self.frame.camera, edge.ends, edge.arc)
    }

    /// Pushes the waiting strokes and art in painting order, and returns the end nodes of the
    /// drawn edges of the path.
    fn finish(self, out: &mut Vec<DrawItem>) -> FxHashSet<u32> {
        push_stroke(out, self.plain, palette::EDGE, PLAIN_WIDTH);
        out.extend(self.active);
        push_stroke(out, self.lit, palette::ALLOCATED_EDGE, ALLOCATED_WIDTH);
        for (set, segments) in WEAPON_SETS.into_iter().zip(self.sets) {
            push_stroke(out, segments, set.edge_color(), ALLOCATED_WIDTH);
        }
        out.extend(self.intermediate);
        push_stroke(out, self.path, palette::PATH, PATH_WIDTH);
        self.path_ends
    }
}

/// The view points of the ends of an edge.
fn ends(frame: &Frame<'_>, from: &GraphNode, to: &GraphNode) -> (Point, Point) {
    (frame.project(from.position), frame.project(to.position))
}

const fn set_index(set: WeaponSet) -> usize {
    match set {
        WeaponSet::First => 0,
        WeaponSet::Second => 1,
        WeaponSet::Third => 2,
    }
}

/// Pushes one stroke of `segments`, unless there are none.
fn push_stroke(out: &mut Vec<DrawItem>, segments: Vec<Segment>, color: Rgba, width: f64) {
    if !segments.is_empty() {
        out.push(DrawItem::Stroke(Stroke::solid(segments, color, width)));
    }
}
