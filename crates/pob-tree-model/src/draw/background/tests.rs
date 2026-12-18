//! Tests of the art under the edges.

use std::error::Error;
use std::f64::consts::FRAC_PI_2;

use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::{Value, json};

use super::push_background;
use crate::art::TreeArt;
use crate::draw::items::{DrawItem, SpriteDraw};
use crate::draw::test_items::{camera, run, sprites};
use crate::geometry::{Point, Size};
use crate::layout::TreeGraph;
use crate::scene::{BuildMarks, PointerMarks};
use crate::test_support::{art, scene};

type TestResult = Result<(), Box<dyn Error>>;

const PATTERN: &str = "Art/MasteryLightningPattern.png";

/// A node of the tree data at the center of group `group`.
fn data_node(id: u32, (kind, name): (&str, &str), ascendancy: Option<&str>, group: u32) -> Value {
    json!({
        "id": id, "name": name, "kind": kind, "ascendancy_name": ascendancy,
        "class_start_index": null, "group_id": group, "orbit": 0, "orbit_index": 0,
        "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0,
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
    })
}

/// A group at `(x, y)` with `nodes` and an optional background.
fn group(id: u32, (x, y): (f64, f64), nodes: &[u32], background: &Value) -> Value {
    json!({"id": id, "x": x, "y": y, "orbits": [0], "nodes": nodes, "background": background})
}

/// The graph of tree data with `classes`, `groups`, `nodes`, and `image_nodes`.
fn tree(game: Game, parts: [Value; 4]) -> Result<TreeGraph, Box<dyn Error>> {
    let [classes, groups, nodes, image_nodes] = parts;
    let data: PassiveTreeData = serde_json::from_value(json!({
        "game": game, "tree_version": "test", "upstream_commit": "test",
        "classes": classes, "groups": groups, "nodes": nodes, "image_nodes": image_nodes,
        "mastery_effects": {},
    }))?;
    Ok(TreeGraph::from_tree(&data))
}

/// The background of `graph` at scale 0.1 with the tree origin at the view center.
fn background(
    graph: &TreeGraph,
    art: &TreeArt,
    build: &BuildMarks,
    pointer: &PointerMarks,
) -> Vec<DrawItem> {
    let mut drawn = scene(graph, Some(art), build, pointer);
    drawn.camera = camera(0.1, (400.0, 300.0));
    run(&drawn, push_background)
}

/// The image path of each sprite of `items`.
fn paths<'a>(art: &'a TreeArt, items: &[DrawItem]) -> Vec<&'a str> {
    sprites(items)
        .iter()
        .filter_map(|sprite| art.image_path(sprite.image))
        .collect()
}

fn image_node_tree(image_nodes: &Value) -> Result<TreeGraph, Box<dyn Error>> {
    let groups = json!([group(1, (100.0, 0.0), &[], &Value::Null)]);
    tree(
        Game::Poe2,
        [json!([]), groups, json!([]), image_nodes.clone()],
    )
}

fn image_node(id: u32, unlock_nodes: &[u32]) -> Value {
    json!({"id": id, "group_id": 1, "orbit": 0, "orbit_index": 0, "image": PATTERN, "unlock_nodes": unlock_nodes})
}

fn mastery_art() -> Result<TreeArt, Box<dyn Error>> {
    let sprites = json!({"masteryActiveEffect": {PATTERN: ["tree/mastery.webp", 244, 244]}});
    art(Game::Poe2, &sprites, &json!({}), Size::new(98.0, 98.0))
}

#[test]
fn draws_the_art_of_image_only_nodes_faintly_at_the_upstream_size() -> TestResult {
    let graph = image_node_tree(&json!([image_node(1, &[])]))?;
    let art = mastery_art()?;
    let items = background(
        &graph,
        &art,
        &BuildMarks::default(),
        &PointerMarks::default(),
    );
    let [sprite] = sprites(&items)[..] else {
        return Err("expected one sprite".into());
    };
    assert_eq!(art.image_path(sprite.image), Some("tree/mastery.webp"));
    assert!((sprite.alpha - 0.15).abs() < f32::EPSILON);
    assert!((sprite.dest.size.width - 760.0 * 0.1).abs() < 1e-9);
    assert!((sprite.dest.origin.x - (400.0 + 10.0 - 38.0)).abs() < 1e-9);
    Ok(())
}

#[test]
fn hides_the_art_of_an_image_only_node_until_it_unlocks() -> TestResult {
    let graph = image_node_tree(&json!([image_node(1, &[5571, 7])]))?;
    let art = mastery_art()?;
    let count = |allocated: &[u32]| {
        let build = BuildMarks {
            allocated: allocated.iter().copied().collect(),
            ..BuildMarks::default()
        };
        sprites(&background(&graph, &art, &build, &PointerMarks::default())).len()
    };
    assert_eq!(count(&[5571]), 0);
    assert_eq!(count(&[5571, 7]), 1);
    // The Unseen Path under the pointer shows the art that it unlocks first.
    let both = json!([image_node(1, &[5571]), image_node(2, &[7, 5571])]);
    let graph = image_node_tree(&both)?;
    let pointer = PointerMarks {
        hover: Some(5571),
        ..PointerMarks::default()
    };
    let items = background(&graph, &art, &BuildMarks::default(), &pointer);
    assert_eq!(sprites(&items).len(), 1);
    Ok(())
}

#[test]
fn draws_bg_tree_active_turned_toward_the_class_start_before_bg_tree() -> TestResult {
    let class = json!({
        "id": 1, "name": "Ranger", "base_str": 0, "base_dex": 0, "base_int": 0, "start_node": 3,
        "ascendancies": [],
        "background": {"x": 0, "y": 0, "width": 1500, "height": 1500, "image": "classRanger:Class0"},
    });
    let groups = json!([group(1, (1000.0, 0.0), &[3], &Value::Null)]);
    let nodes = json!([data_node(3, ("class_start", "RANGER"), None, 1)]);
    let graph = tree(Game::Poe2, [json!([class]), groups, nodes, json!([])])?;
    let sprites_json = json!({
        "ascendancyBackground": {"classRanger:Class0": ["tree/background-ranger.webp", 1500, 1500]},
        "groupBackground": {
            "BGTree": ["tree/group-background.webp", 2000, 2000],
            "BGTreeActive": ["tree/group-background-active.webp", 2000, 2000],
        },
    });
    let art = art(Game::Poe2, &sprites_json, &json!({}), Size::new(98.0, 98.0))?;
    let build = BuildMarks {
        allocated: [3].into_iter().collect(),
        class_name: Some("Ranger".to_owned()),
        ..BuildMarks::default()
    };
    let items = background(&graph, &art, &build, &PointerMarks::default());
    let expected = [
        "tree/background-ranger.webp",
        "tree/group-background-active.webp",
        "tree/group-background.webp",
    ];
    assert_eq!(paths(&art, &items), expected);
    let active = sprites(&items).get(1).copied().ok_or("no wheel")?;
    assert!((active.rotation - FRAC_PI_2).abs() < 1e-9);
    assert!((active.dest.size.width - 4000.0 * 0.1).abs() < 1e-9);
    Ok(())
}

#[test]
fn tiles_the_background_and_leaves_out_tiny_tiles() -> TestResult {
    let graph = tree(Game::Poe1, [json!([]), json!([]), json!([]), json!([])])?;
    let sprites_json = json!({"background": {"Background2": ["tree/background-3.png", 98, 98]}});
    let art = art(Game::Poe1, &sprites_json, &json!({}), Size::new(98.0, 98.0))?;
    let (build, pointer) = (BuildMarks::default(), PointerMarks::default());
    let items = background(&graph, &art, &build, &pointer);
    let [DrawItem::Tile(tile)] = items.as_slice() else {
        return Err("expected one tile".into());
    };
    assert_eq!(tile.origin, Point::new(400.0, 300.0));
    assert!((tile.tile.width - 98.0 * 3.325 * 0.1).abs() < 1e-9);
    let mut far = scene(&graph, Some(&art), &build, &pointer);
    far.camera = camera(0.01, (0.0, 0.0));
    assert_eq!(run(&far, push_background), []);
    Ok(())
}

#[test]
fn mirrors_a_half_group_background_below_the_group_center() -> TestResult {
    let half = json!({"image": "PSGroupBackground3", "is_half_image": true});
    let groups = json!([group(1, (0.0, 0.0), &[1], &half)]);
    let nodes = json!([data_node(1, ("normal", "n1"), None, 1)]);
    let graph = tree(Game::Poe1, [json!([]), groups, nodes, json!([])])?;
    let sprites_json =
        json!({"groupBackground": {"PSGroupBackground3": ["tree/group-3.png", 283, 143]}});
    let art = art(Game::Poe1, &sprites_json, &json!({}), Size::new(98.0, 98.0))?;
    let items = background(
        &graph,
        &art,
        &BuildMarks::default(),
        &PointerMarks::default(),
    );
    let [upper, lower] = sprites(&items)[..] else {
        return Err("expected two halves".into());
    };
    let height = 143.0 * 2.66 * 0.1;
    assert!((upper.dest.origin.y - (300.0 - height)).abs() < 1e-9);
    assert!((lower.dest.origin.y - 300.0).abs() < 1e-9);
    assert_eq!((upper.flip_y, lower.flip_y), (false, true));
    Ok(())
}

#[test]
fn fades_the_poe1_art_of_the_ascendancies_that_the_build_does_not_have() -> TestResult {
    let groups = json!([
        group(1, (0.0, 0.0), &[1], &Value::Null),
        group(2, (500.0, 0.0), &[2], &Value::Null),
    ]);
    let nodes = json!([
        data_node(1, ("ascendancy_start", "Slayer"), Some("Slayer"), 1),
        data_node(
            2,
            ("ascendancy_start", "Trialmaster"),
            Some("Trialmaster"),
            2
        ),
    ]);
    let graph = tree(Game::Poe1, [json!([]), groups, nodes, json!([])])?;
    let sprites_json = json!({
        "ascendancy": {
            "ClassesSlayer": ["tree/ascendancy-3.webp", 498, 498],
            "ClassesTrialmaster": ["tree/ascendancy-3.webp", 498, 498],
        },
        "trialmasterBloodline": {"ClassesTrialmaster": ["tree/bloodline-3.webp", 498, 498]},
    });
    let art = art(Game::Poe1, &sprites_json, &json!({}), Size::new(98.0, 98.0))?;
    let build = BuildMarks {
        ascendancy_name: Some("Slayer".to_owned()),
        ..BuildMarks::default()
    };
    let items = background(&graph, &art, &build, &PointerMarks::default());
    let drawn: Vec<(Option<&str>, f32)> = sprites(&items)
        .iter()
        .map(|sprite: &&SpriteDraw| (art.image_path(sprite.image), sprite.alpha))
        .collect();
    let expected = [
        (Some("tree/ascendancy-3.webp"), 1.0),
        (Some("tree/bloodline-3.webp"), 0.5),
    ];
    assert_eq!(drawn, expected);
    Ok(())
}
