//! Tests of the draw list of the committed `PoE` 1 Atlas tree with its art: the background, the
//! node and connector states, the gateways, the mastery markers, and the search marks.

use std::error::Error;

use pob_core::Game;
use pob_data_gen::tree::atlas::AtlasTreeData;

use crate::art::{PixelRect, TreeArt};
use crate::camera::Camera;
use crate::draw::items::DrawItem;
use crate::draw::test_items::{circles_in, sprites};
use crate::draw::{DrawList, palette};
use crate::geometry::{Point, Size};
use crate::layout::{NodeStyle, TreeGraph};
use crate::scene::{BuildMarks, PointerMarks, TreeScene};
use crate::test_support::{self, atlas_art, atlas_tree};

type TestResult = Result<(), Box<dyn Error>>;

const START: u32 = 29_045;
const VIEW: Size = Size::new(1600.0, 1200.0);

/// A layer of the draw list.
pub(super) type Layer = fn(&TreeScene<'_>) -> DrawList;

/// The draw list of a whole Atlas in a view of [`VIEW`], with its art.
pub(super) struct Drawn {
    pub(super) graph: TreeGraph,
    pub(super) art: &'static TreeArt,
    pub(super) camera: Camera,
    pub(super) items: Vec<DrawItem>,
}

impl Drawn {
    /// The `layer` of the `PoE` 1 Atlas with `allocated` nodes, the start node too, and the path
    /// `path`.
    fn new(allocated: &[u32], path: &[u32], layer: Layer) -> Result<Self, Box<dyn Error>> {
        Self::of((atlas_tree()?, atlas_art()?), allocated, path, layer)
    }

    /// The `layer` of the Atlas `tree` in its `art` with `allocated` nodes, the start nodes of
    /// its trees too, and the path `path`.
    pub(super) fn of(
        (tree, art): (&AtlasTreeData, &'static TreeArt),
        allocated: &[u32],
        path: &[u32],
        layer: Layer,
    ) -> Result<Self, Box<dyn Error>> {
        let graph = TreeGraph::from_atlas(tree);
        let roots: Vec<u32> = graph.atlas().ok_or("no atlas")?.roots().collect();
        let build = BuildMarks {
            allocated: allocated.iter().copied().chain(roots).collect(),
            ..BuildMarks::default()
        };
        Ok(Self::with_marks((graph, art), &build, path, layer))
    }

    pub(super) fn with_marks(
        (graph, art): (TreeGraph, &'static TreeArt),
        build: &BuildMarks,
        path: &[u32],
        layer: Layer,
    ) -> Self {
        let camera = Camera::fit(graph.nodes().iter().map(|node| node.position), VIEW, 0.0);
        let pointer = PointerMarks {
            path: path.to_vec(),
            ..PointerMarks::default()
        };
        let scene = TreeScene {
            graph: &graph,
            art: Some(art),
            camera,
            size: VIEW,
            build,
            pointer: &pointer,
            ring_clock: 0.0,
        };
        let items = layer(&scene).items;
        Self {
            graph,
            art,
            camera,
            items,
        }
    }

    /// The view point of node `id`.
    pub(super) fn at(&self, id: u32) -> Result<Point, String> {
        let node = self.graph.node(id).ok_or_else(|| format!("no node {id}"))?;
        Ok(self.camera.project(node.position))
    }

    /// The part of the sheet of sprite `key` of `category`.
    pub(super) fn rect(&self, category: &str, key: &str) -> Result<PixelRect, String> {
        self.art
            .sprite(category, key)
            .map(|sprite| sprite.rect)
            .ok_or_else(|| format!("no sprite {category}/{key}"))
    }

    /// Whether the list draws sprite `key` of `category` centered on node `id`.
    pub(super) fn draws(&self, category: &str, key: &str, id: u32) -> Result<bool, String> {
        let (source, center) = (self.rect(category, key)?, self.at(id)?);
        Ok(sprites(&self.items)
            .iter()
            .any(|sprite| sprite.source == source && sprite.dest.center().distance(center) < 1e-6))
    }
}

/// Whether node `id` is a small passive, not a gateway.
fn is_small_passive(graph: &TreeGraph, id: u32) -> bool {
    let gateway = graph.atlas().is_some_and(|atlas| atlas.is_gateway(id));
    !gateway
        && graph
            .node(id)
            .is_some_and(|node| node.kind == NodeStyle::Normal)
}

/// A small passive next to the start node, and a small passive next to it that is not.
fn chain() -> Result<(u32, u32), Box<dyn Error>> {
    let graph = TreeGraph::from_atlas(atlas_tree()?);
    let normal = |id: u32| is_small_passive(&graph, id);
    let found = graph
        .neighbors(START)
        .filter(|&first| normal(first))
        .find_map(|first| {
            let second = graph
                .neighbors(first)
                .find(|&next| next != START && normal(next))?;
            Some((first, second))
        });
    Ok(found.ok_or("no chain of small passives")?)
}

#[test]
fn draws_the_atlas_background_first_centered_on_the_start() -> TestResult {
    let drawn = Drawn::new(&[], &[], DrawList::base)?;
    let first = sprites(&drawn.items)
        .into_iter()
        .next()
        .ok_or("no sprite")?;
    let background = drawn.rect("atlasBackground", "AtlasPassiveBackground")?;
    assert_eq!(first.source, background);
    assert!(first.dest.center().distance(drawn.at(START)?) < 1e-6);
    let expected_side = background.width * (1.5 / 0.3835) * drawn.camera.scale;
    assert!((first.dest.size.width - expected_side).abs() < 1e-3);
    assert!((first.dest.size.height - expected_side).abs() < 1e-3);
    // The scaled background radius covers the outer keystones (~6,910 units from start).
    let start_pos = drawn.graph.node(START).ok_or("no start")?.position;
    let max_keystone = drawn
        .graph
        .nodes()
        .iter()
        .filter(|node| node.kind == NodeStyle::Keystone)
        .map(|node| node.position.distance(start_pos))
        .fold(0.0_f64, f64::max);
    let bg_radius = (background.width * (1.5 / 0.3835)) / 2.0;
    assert!(
        bg_radius > max_keystone,
        "background radius {bg_radius} must cover outer keystones at {max_keystone}"
    );
    assert!(drawn.draws("startNode", "AtlasPassiveSkillScreenStart", START)?);
    Ok(())
}

#[test]
fn frames_nodes_by_allocation_and_path_state() -> TestResult {
    let (allocated, on_path) = chain()?;
    let drawn = Drawn::new(&[allocated], &[on_path], DrawList::tree)?;
    assert!(drawn.draws("frame", "PSSkillFrameActive", allocated)?);
    assert!(drawn.draws("frame", "PSSkillFrameHighlighted", on_path)?);
    let unallocated = drawn
        .graph
        .nodes()
        .iter()
        .map(|node| node.id)
        .find(|&id| is_small_passive(&drawn.graph, id) && ![allocated, on_path].contains(&id))
        .ok_or("no other small passive")?;
    assert!(drawn.draws("frame", "PSSkillFrame", unallocated)?);
    Ok(())
}

#[test]
fn draws_connectors_by_allocation_and_path_state() -> TestResult {
    let (allocated, on_path) = chain()?;
    let drawn = Drawn::new(&[allocated], &[on_path], DrawList::tree)?;
    let sources: Vec<PixelRect> = drawn
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::StraightConnector(line) => Some(line.source),
            DrawItem::OrbitConnector(orbit) => Some(orbit.source),
            _ => None,
        })
        .collect();
    for state in ["Active", "Intermediate", "Normal"] {
        let keys = std::iter::once(format!("LineConnector{state}"))
            .chain((1..=6).map(|orbit| format!("Orbit{orbit}{state}")));
        let found = keys
            .filter_map(|key| drawn.rect("line", &key).ok())
            .any(|rect| sources.contains(&rect));
        assert!(found, "no {state} connector");
    }
    Ok(())
}

#[test]
fn draws_both_gateways_of_a_pair_without_a_line_between_them() -> TestResult {
    let drawn = Drawn::new(&[2017], &[], DrawList::tree)?;
    assert!(drawn.draws("wormholeActive", "Wormhole", 2017)?);
    assert!(drawn.draws("frame", "WormholeFrameAllocated", 2017)?);
    assert!(drawn.draws("wormholeInactive", "Wormhole", 54_197)?);
    assert!(drawn.draws("frame", "WormholeFrameUnallocated", 54_197)?);
    let ends = [drawn.at(2017)?, drawn.at(54_197)?];
    let touches = |point: Point| ends.iter().any(|end| end.distance(point) < 1e-6);
    let joins = drawn.items.iter().any(|item| match item {
        DrawItem::StraightConnector(line) => touches(line.from) && touches(line.to),
        _ => false,
    });
    assert!(!joins, "a connector joins the gateways");
    Ok(())
}

#[test]
fn draws_mastery_markers_as_their_icon() -> TestResult {
    let drawn = Drawn::new(&[], &[], DrawList::base)?;
    let mastery = drawn
        .graph
        .nodes()
        .iter()
        .find(|node| node.kind == NodeStyle::Mastery)
        .ok_or("no mastery")?;
    let icon = mastery.icon.as_deref().ok_or("no mastery icon")?;
    assert!(drawn.draws("mastery", icon, mastery.id)?);
    Ok(())
}

#[test]
fn rings_the_search_matches() -> TestResult {
    let (_, matched) = chain()?;
    let build = BuildMarks {
        allocated: [START].into_iter().collect(),
        matches: vec![matched],
        current_match: Some(matched),
        ..BuildMarks::default()
    };
    let graph = TreeGraph::from_atlas(atlas_tree()?);
    let drawn = Drawn::with_marks((graph, atlas_art()?), &build, &[], DrawList::overlay);
    let x = drawn.at(matched)?.x;
    let rings = circles_in(&drawn.items, palette::MATCH);
    assert!(rings.iter().any(|&(center, _)| (center - x).abs() < 1e-6));
    Ok(())
}

#[test]
fn keeps_character_art_and_atlas_art_apart() -> TestResult {
    let atlas = TreeGraph::from_atlas(atlas_tree()?);
    let character = test_support::art(
        Game::Poe1,
        &serde_json::json!({"frame": {"PSSkillFrame": ["sheet.png", 4, 4]}}),
        &serde_json::json!({}),
        Size::new(4.0, 4.0),
    )?;
    let row = crate::draw::test_items::row();
    let (build, pointer) = (BuildMarks::default(), PointerMarks::default());
    for (graph, art) in [(&atlas, &character), (&row, atlas_art()?)] {
        let scene = TreeScene {
            camera: Camera::fit(graph.nodes().iter().map(|node| node.position), VIEW, 0.0),
            size: VIEW,
            ..test_support::scene(graph, Some(art), &build, &pointer)
        };
        let items = DrawList::tree(&scene).items;
        assert_eq!(sprites(&items).len(), 0);
        assert!(items.iter().any(|item| matches!(item, DrawItem::Fill(_))));
    }
    Ok(())
}
