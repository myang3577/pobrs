//! Tests of the edges: connector art, the buckets and their order, culling, and the layers.

mod art;
mod geometry;
mod layers;
mod pass;

use std::collections::BTreeMap;
use std::error::Error;

use pob_core::Game;
use pob_data_gen::assets::{GameAssetManifest, SpriteRect, TreeVersionArt};

use super::super::frame::Frame;
use super::super::items::{DrawItem, OrbitConnector, Segment, StraightConnector, Stroke};
use crate::art::TreeArt;
use crate::camera::Camera;
use crate::color::Rgba;
use crate::geometry::{Point, Size};
use crate::layout::{Edge, GraphNode, NodeStyle, OrbitArc, TreeGraph};
use crate::scene::{BuildMarks, PointerMarks, TreeScene};
use crate::test_support::{VERSION, node, scene};

type TestResult = Result<(), Box<dyn Error>>;

/// The sheet of the `PoE` 1 connector sprites.
const LINE_SHEET: &str = "tree/line-3.png";

/// The art of a tree version for the tests.
struct ArtFixture<'s> {
    game: Game,
    /// Sprites of the `line` sheet: key, origin, and size in pixels.
    line: &'s [(&'s str, [u32; 2], [u32; 2])],
    /// Standalone images: name and path.
    images: &'s [(&'s str, &'s str)],
    /// The connector art names of the tree, by `default` and `ascendancy`.
    connection_art: &'s [(&'s str, &'s str)],
    /// The pixel size of every image. `None` while no image has loaded.
    loaded: Option<Size>,
}

impl ArtFixture<'_> {
    const fn new(game: Game) -> Self {
        Self {
            game,
            line: &[],
            images: &[],
            connection_art: &[],
            loaded: Some(Size::new(160.0, 160.0)),
        }
    }

    fn build(&self) -> Result<TreeArt, Box<dyn Error>> {
        self.build_with(|_| {})
    }

    /// The art, after `edit` changes the `line` sprites.
    fn build_with(
        &self,
        edit: impl FnOnce(&mut BTreeMap<String, SpriteRect>),
    ) -> Result<TreeArt, Box<dyn Error>> {
        let pairs = |list: &[(&str, &str)]| -> BTreeMap<String, String> {
            list.iter()
                .map(|&(key, value)| (key.to_owned(), value.to_owned()))
                .collect()
        };
        let mut line: BTreeMap<String, SpriteRect> = self
            .line
            .iter()
            .map(|&(key, [x, y], [w, h])| {
                let sheet = LINE_SHEET.to_owned();
                let rect = SpriteRect {
                    sheet,
                    x,
                    y,
                    w,
                    h,
                    orig_w: None,
                    orig_h: None,
                };
                (key.to_owned(), rect)
            })
            .collect();
        edit(&mut line);
        let version = TreeVersionArt {
            sprites: BTreeMap::from([("line".to_owned(), line)]),
            extra_images: Vec::new(),
            images: BTreeMap::new(),
            connection_art: pairs(self.connection_art),
        };
        let manifest = GameAssetManifest {
            game: self.game,
            upstream_commit: "test".to_owned(),
            trees: [(VERSION.to_owned(), version)].into_iter().collect(),
            atlas_trees: BTreeMap::new(),
            ui_icons: pairs(self.images),
            ascendancy_portraits: BTreeMap::new(),
            gem_icons: BTreeMap::new(),
            gem_backgrounds: BTreeMap::new(),
            skill_icons: BTreeMap::new(),
            export_hash: None,
        };
        let mut art = TreeArt::new(&manifest, VERSION).ok_or("the fixture has no art")?;
        if let Some(size) = self.loaded {
            let ids: Vec<_> = art.images().map(|(id, _)| id).collect();
            for id in ids {
                art.set_loaded(id, size);
            }
        }
        Ok(art)
    }
}

/// The `PoE` 1 connector sprites of the straight lines and of orbit 2, one row per state.
const POE1_LINE: &[(&str, [u32; 2], [u32; 2])] = &[
    ("LineConnectorActive", [0, 12], [550, 13]),
    ("LineConnectorIntermediate", [0, 1112], [550, 13]),
    ("LineConnectorNormal", [0, 562], [550, 13]),
    ("Orbit2Active", [479, 479], [70, 70]),
    ("Orbit2Intermediate", [479, 1580], [70, 70]),
    ("Orbit2Normal", [479, 1029], [70, 70]),
];

/// The `PoE` 1 art with the connector sprites of [`POE1_LINE`].
fn poe1_art() -> Result<TreeArt, Box<dyn Error>> {
    ArtFixture {
        line: POE1_LINE,
        ..ArtFixture::new(Game::Poe1)
    }
    .build()
}

/// An edge between `from` and `to`, along the orbit `arc` when given.
fn edge(from: u32, to: u32, arc: Option<(Point, f64)>) -> Edge {
    Edge {
        from,
        to,
        arc: arc.map(|(center, radius)| OrbitArc { center, radius }),
    }
}

/// A node of an ascendancy.
fn ascendancy_node(id: u32, name: &str, x: f64) -> GraphNode {
    GraphNode {
        ascendancy_name: Some(name.to_owned()),
        ..node(id, NodeStyle::Normal, x, 0.0)
    }
}

/// A `PoE` 1 graph: an orbit 2 edge from node 1 to node 2, a straight edge from node 2 to node
/// 3, and `extra` nodes and edges.
fn connected(extra_nodes: Vec<GraphNode>, extra_edges: &[Edge]) -> TreeGraph {
    let mut nodes = vec![
        node(1, NodeStyle::Normal, 0.0, -162.0),
        node(2, NodeStyle::Normal, 162.0, 0.0),
        node(3, NodeStyle::Normal, 320.0, 0.0),
    ];
    nodes.extend(extra_nodes);
    let mut edges = vec![
        edge(1, 2, Some((Point::default(), 162.0))),
        edge(2, 3, None),
    ];
    edges.extend_from_slice(extra_edges);
    TreeGraph::from_parts(Game::Poe1, nodes, edges)
}

/// The marks of a drawing, and its camera.
struct Marks {
    build: BuildMarks,
    pointer: PointerMarks,
    camera: Camera,
}

impl Marks {
    /// The marks with `allocated` nodes, at scale 0.5 with the tree origin at the view center.
    fn new(allocated: &[u32]) -> Self {
        Self {
            build: BuildMarks {
                allocated: allocated.iter().copied().collect(),
                ..BuildMarks::default()
            },
            pointer: PointerMarks::default(),
            camera: Camera {
                scale: 0.5,
                offset: Point::new(400.0, 300.0),
            },
        }
    }

    /// The marks with the previewed `path`.
    fn with_path(mut self, path: &[u32]) -> Self {
        self.pointer.path = path.to_vec();
        self
    }

    fn scene<'a>(&'a self, graph: &'a TreeGraph, art: Option<&'a TreeArt>) -> TreeScene<'a> {
        TreeScene {
            camera: self.camera,
            ..scene(graph, art, &self.build, &self.pointer)
        }
    }

    /// The items of [`super::push_edges`] with the marks of the pointer.
    fn edges(&self, graph: &TreeGraph, art: Option<&TreeArt>) -> Vec<DrawItem> {
        let mut out = Vec::new();
        super::push_edges(&mut out, &Frame::new(&self.scene(graph, art), true));
        out
    }
}

/// The straight connector items.
fn straights(items: &[DrawItem]) -> Vec<&StraightConnector> {
    items
        .iter()
        .filter_map(|item| match item {
            DrawItem::StraightConnector(connector) => Some(connector),
            _ => None,
        })
        .collect()
}

/// The orbit connector items.
fn orbits(items: &[DrawItem]) -> Vec<&OrbitConnector> {
    items
        .iter()
        .filter_map(|item| match item {
            DrawItem::OrbitConnector(connector) => Some(connector),
            _ => None,
        })
        .collect()
}

/// The top of the source of each connector item, in painting order.
fn source_rows(items: &[DrawItem]) -> Vec<f64> {
    items
        .iter()
        .filter_map(|item| match item {
            DrawItem::StraightConnector(connector) => Some(connector.source.y),
            DrawItem::OrbitConnector(connector) => Some(connector.source.y),
            _ => None,
        })
        .collect()
}

/// The color, width, and the number of lines and arcs of each stroke, in painting order.
fn stroke_shapes(items: &[DrawItem]) -> Vec<(Rgba, f64, usize, usize)> {
    items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Stroke(stroke) => Some(shape_of(stroke)),
            _ => None,
        })
        .collect()
}

fn shape_of(stroke: &Stroke) -> (Rgba, f64, usize, usize) {
    let count = |arc: bool| {
        stroke
            .segments
            .iter()
            .filter(|segment| matches!(segment, Segment::Arc { .. }) == arc)
            .count()
    };
    (stroke.color, stroke.width, count(false), count(true))
}

/// Whether `actual` is `expected` up to rounding.
fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-9
}
