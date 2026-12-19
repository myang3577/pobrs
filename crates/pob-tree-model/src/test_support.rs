//! Fixtures of the tests: small graphs, art with loaded sheets, and scenes.

use std::error::Error;

use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use serde_json::{Value, json};

use crate::art::TreeArt;
use crate::camera::Camera;
use crate::geometry::{Point, Size};
use crate::layout::{Edge, GraphNode, NodeStyle, TreeGraph};
use crate::scene::{BuildMarks, PointerMarks, TreeScene};

/// The tree version of the art fixtures.
pub(crate) const VERSION: &str = "3_30";

/// A node of `kind` at `x`, `y`, named `n{id}`.
pub(crate) fn node(id: u32, kind: NodeStyle, x: f64, y: f64) -> GraphNode {
    GraphNode {
        name: format!("n{id}"),
        ..GraphNode::new(id, kind, Point::new(x, y))
    }
}

/// A graph of `nodes` with straight `edges`.
pub(crate) fn graph(game: Game, nodes: Vec<GraphNode>, edges: &[(u32, u32)]) -> TreeGraph {
    let edges = edges
        .iter()
        .map(|&(from, to)| Edge {
            from,
            to,
            arc: None,
        })
        .collect();
    TreeGraph::from_parts(game, nodes, edges)
}

/// The art of a manifest with `sprites` (category to key to `[sheet, w, h]`) and `images`
/// (name to path) for [`VERSION`], with every image loaded at `image_size` pixels.
pub(crate) fn art(
    game: Game,
    sprites: &Value,
    images: &Value,
    image_size: Size,
) -> Result<TreeArt, Box<dyn Error>> {
    let mut table = serde_json::Map::new();
    if let Some(categories) = sprites.as_object() {
        for (category, keys) in categories {
            let mut rects = serde_json::Map::new();
            for (key, spec) in keys.as_object().into_iter().flatten() {
                rects.insert(
                    key.clone(),
                    json!({"sheet": spec[0], "x": 0, "y": 0, "w": spec[1], "h": spec[2]}),
                );
            }
            table.insert(category.clone(), Value::Object(rects));
        }
    }
    let manifest: GameAssetManifest = serde_json::from_value(json!({
        "game": game,
        "upstream_commit": "test",
        "trees": {VERSION: {"sprites": table, "images": images}},
        "ui_icons": {},
        "ascendancy_portraits": {},
    }))?;
    let mut art = TreeArt::new(&manifest, VERSION).ok_or("the fixture has no art of VERSION")?;
    let ids: Vec<_> = art.images().map(|(id, _)| id).collect();
    for id in ids {
        art.set_loaded(id, image_size);
    }
    Ok(art)
}

/// A scene of `graph` at scale 1 with the tree origin at the view origin, 800 by 600 pixels.
pub(crate) fn scene<'a>(
    graph: &'a TreeGraph,
    art: Option<&'a TreeArt>,
    build: &'a BuildMarks,
    pointer: &'a PointerMarks,
) -> TreeScene<'a> {
    TreeScene {
        graph,
        art,
        camera: Camera {
            scale: 1.0,
            offset: Point::default(),
        },
        size: Size::new(800.0, 600.0),
        build,
        pointer,
        ring_clock: 0.0,
    }
}
