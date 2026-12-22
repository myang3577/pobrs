//! Tests of the draw list of the committed `PoE` 2 Atlas with its art: the sub-tree backgrounds,
//! the art of the start nodes, the frames and icons of each state, and the connectors that the
//! one Atlas image draws.

use std::error::Error;

use pob_core::Game;
use pob_data_gen::tree::orbit_radii;

use super::atlas::{Drawn, Layer};
use crate::draw::DrawList;
use crate::draw::items::DrawItem;
use crate::draw::test_items::sprites;
use crate::layout::{NodeStyle, TreeGraph};
use crate::test_support::{poe2_atlas_art, poe2_atlas_tree};

type TestResult = Result<(), Box<dyn Error>>;

/// The pixels of the art of a sub-tree background.
const SUBTREE_ART_PIXELS: f64 = 600.0;
/// The side of the connector image, in pixels and tree units.
const CONNECTOR_IMAGE: f64 = 1436.0;

fn drawn(allocated: &[u32], path: &[u32], layer: Layer) -> Result<Drawn, Box<dyn Error>> {
    Drawn::of(
        (poe2_atlas_tree()?, poe2_atlas_art()?),
        allocated,
        path,
        layer,
    )
}

/// The nodes from a start node to a small passive, without the start node, and a notable
/// further out next to it. On this Atlas, small passives link notables.
fn chain(graph: &TreeGraph) -> Result<(Vec<u32>, u32), &'static str> {
    let atlas = graph.atlas().ok_or("no atlas")?;
    let is = |id: u32, kind| graph.node(id).is_some_and(|node| node.kind == kind);
    let mut paths: Vec<Vec<u32>> = atlas.roots().map(|root| vec![root]).collect();
    while !paths.is_empty() {
        let mut next = Vec::new();
        for path in paths {
            let end = *path.last().ok_or("empty path")?;
            for neighbor in graph.neighbors(end).filter(|id| !path.contains(id)) {
                if is(end, NodeStyle::Normal) && is(neighbor, NodeStyle::Notable) {
                    return Ok((path[1..].to_vec(), neighbor));
                }
                next.push([path.as_slice(), &[neighbor]].concat());
            }
        }
        paths = next;
    }
    Err("no chain")
}

/// The first node of `kind` that is not in `except`.
fn other(graph: &TreeGraph, kind: NodeStyle, except: &[u32]) -> Result<u32, &'static str> {
    graph
        .nodes()
        .iter()
        .find(|node| node.kind == kind && !except.contains(&node.id))
        .map(|node| node.id)
        .ok_or("no node of the kind")
}

#[test]
fn draws_each_subtree_background_first_at_its_place_and_scale() -> TestResult {
    let drawn = drawn(&[], &[], DrawList::base)?;
    let atlas = drawn.graph.atlas().ok_or("no atlas")?;
    let drawn_sprites = sprites(&drawn.items);
    for (index, subtree) in atlas.subtrees.iter().enumerate() {
        let sprite = drawn_sprites.get(index).ok_or("too few sprites")?;
        assert_eq!(
            sprite.source,
            drawn.rect("subtreeBackground", &subtree.background)?
        );
        let center = drawn.camera.project(subtree.background_center);
        assert!(sprite.dest.center().distance(center) < 1e-6);
        let side = SUBTREE_ART_PIXELS * subtree.background_scale * drawn.camera.scale;
        assert!((sprite.dest.size.width - side).abs() < 1e-6);
    }
    Ok(())
}

#[test]
fn draws_the_art_of_each_start_node() -> TestResult {
    let drawn = drawn(&[], &[], DrawList::base)?;
    let roots: Vec<u32> = drawn.graph.atlas().ok_or("no atlas")?.roots().collect();
    assert_eq!(roots.len(), 7);
    for root in roots {
        assert!(drawn.draws("startNode", &root.to_string(), root)?);
    }
    Ok(())
}

#[test]
fn frames_nodes_by_kind_and_state() -> TestResult {
    let graph = TreeGraph::from_atlas(poe2_atlas_tree()?);
    let (path, on_path) = chain(&graph)?;
    let allocated = *path.last().ok_or("empty path")?;
    let drawn = drawn(&path, &[on_path], DrawList::tree)?;
    assert!(drawn.draws("frame", "AtlasSmallActive", allocated)?);
    assert!(drawn.draws("frame", "AtlasNotableCanAllocate", on_path)?);
    let marked = [path.as_slice(), &[on_path]].concat();
    let small = other(&drawn.graph, NodeStyle::Normal, &marked)?;
    assert!(drawn.draws("frame", "AtlasSmallNormal", small)?);
    let notable = other(&drawn.graph, NodeStyle::Notable, &marked)?;
    assert!(drawn.draws("frame", "AtlasNotableNormal", notable)?);
    let keystone = other(&drawn.graph, NodeStyle::Keystone, &[])?;
    assert!(drawn.draws("frame", "AtlasKeystoneNormal", keystone)?);
    // An allocated icon draws in full color, the others from the half-gray sheet.
    let icon = |id: u32| {
        drawn
            .graph
            .node(id)
            .and_then(|node| node.icon.clone())
            .ok_or("no icon")
    };
    assert!(drawn.draws("skills", &icon(allocated)?, allocated)?);
    assert!(drawn.draws("skillsDisabled", &icon(notable)?, notable)?);
    Ok(())
}

#[test]
fn draws_the_chosen_option_icon_for_a_choice_node() -> TestResult {
    const CHOSEN_PATH: u32 = 55_675;
    const STRONGBOX_ICON: &str = "Art/2DArt/SkillIcons/passives/AtlasTrees/StrongboxNotable1.dds";
    let tree = poe2_atlas_tree()?;
    let art = poe2_atlas_art()?;
    let graph = TreeGraph::from_atlas(tree);
    let default_icon = graph
        .node(CHOSEN_PATH)
        .and_then(|node| node.icon.clone())
        .ok_or("no default icon")?;
    assert_ne!(default_icon, STRONGBOX_ICON);

    // Without an override, the choice node draws its own icon.
    let without = drawn(&[CHOSEN_PATH], &[], DrawList::tree)?;
    assert!(without.draws("skills", &default_icon, CHOSEN_PATH)?);
    assert!(!without.draws("skills", STRONGBOX_ICON, CHOSEN_PATH)?);

    // With an option icon override, the choice node draws the chosen option's icon instead.
    let mut build = crate::scene::BuildMarks {
        allocated: [CHOSEN_PATH].into_iter().collect(),
        ..crate::scene::BuildMarks::default()
    };
    build
        .icon_overrides
        .insert(CHOSEN_PATH, STRONGBOX_ICON.to_owned());
    let with_choice = Drawn::with_marks((graph, art), &build, &[], DrawList::tree);
    assert!(with_choice.draws("skills", STRONGBOX_ICON, CHOSEN_PATH)?);
    assert!(!with_choice.draws("skills", &default_icon, CHOSEN_PATH)?);
    Ok(())
}

/// The images and sources of the connectors of `items`, and whether each follows an orbit.
fn connectors(items: &[DrawItem]) -> Vec<(crate::art::ImageId, crate::art::PixelRect, bool)> {
    items
        .iter()
        .filter_map(|item| match item {
            DrawItem::StraightConnector(line) => Some((line.image, line.source, false)),
            DrawItem::OrbitConnector(orbit) => Some((orbit.image, orbit.source, true)),
            _ => None,
        })
        .collect()
}

#[test]
fn cuts_straight_and_orbit_connectors_from_the_one_atlas_image() -> TestResult {
    let drawn = drawn(&[], &[], DrawList::base)?;
    let normal = drawn.art.named_image("AtlasNormal").ok_or("no image")?;
    let found = connectors(&drawn.items);
    assert!(found.iter().any(|&(_, _, orbit)| orbit));
    assert!(found.iter().any(|&(_, _, orbit)| !orbit));
    let radii = orbit_radii(Game::Poe2);
    for (image, source, orbit) in found {
        assert_eq!(image, normal);
        if orbit {
            // A square in the bottom-right corner, out to the band of one ring.
            assert!((source.x + source.width - CONNECTOR_IMAGE).abs() < 1e-6);
            assert!((source.y + source.height - CONNECTOR_IMAGE).abs() < 1e-6);
            let ring = source.width - 30.0;
            assert!(radii.iter().any(|&radius| (radius - ring).abs() < 1e-6));
        } else {
            assert_eq!((source.y, source.height), (24.0, 40.0));
            assert!((source.width - CONNECTOR_IMAGE).abs() < 1e-6);
        }
    }
    Ok(())
}

#[test]
fn draws_connectors_by_allocation_and_path_state() -> TestResult {
    let graph = TreeGraph::from_atlas(poe2_atlas_tree()?);
    let (path, on_path) = chain(&graph)?;
    let drawn = drawn(&path, &[on_path], DrawList::tree)?;
    let found = connectors(&drawn.items);
    for key in [
        "AtlasNormal",
        "AtlasIntermediate",
        "AtlasIntermediateActive",
    ] {
        let image = drawn.art.named_image(key).ok_or("no image")?;
        assert!(found.iter().any(|&(used, _, _)| used == image), "{key}");
    }
    Ok(())
}
