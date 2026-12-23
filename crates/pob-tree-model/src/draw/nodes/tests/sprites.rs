//! Tests of the nodes as sprites.

use std::error::Error;

use pob_core::Game;
use pob_core::tree_annotations::TimelessNodeAnnotation;

use super::{CENTER, Drawing, close, fills, icon_node, sprites, strokes};
use crate::art::{Tint, TreeArt};
use crate::color::Rgba;
use crate::draw::frame::Frame;
use crate::draw::items::{DrawItem, Segment, Shape};
use crate::draw::nodes::hovered_name_nodes;
use crate::draw::palette;
use crate::layout::{GraphNode, MasteryEffect, NodeStyle, TreeGraph};
use crate::overlay::{PowerHeatmap, WeaponSet};
use crate::path::locked::UNSEEN_PATH_ID;
use crate::scene::PointerMarks;
use crate::test_support;

const POE1_ICON: &str = "Art/2DArt/SkillIcons/passives/2handeddamage.png";
const POE2_ICON: &str = "Art/2DArt/SkillIcons/passives/LightningDamagenode.png";

fn poe1_icon_drawing(scale: f64) -> Result<Drawing, Box<dyn Error>> {
    let node = icon_node(1, NodeStyle::Normal, POE1_ICON);
    let art = TreeArt::poe1_node_fixture()?;
    let mut drawing = Drawing::new(Game::Poe1, vec![node], Some(art)).allocated(&[1]);
    drawing.scale = scale;
    Ok(drawing)
}

#[test]
fn draws_the_icon_clipped_to_a_circle_then_the_frame() -> Result<(), Box<dyn Error>> {
    let drawing = poe1_icon_drawing(0.5)?;
    let items = drawing.items();
    assert_eq!(
        drawing.sheets(&items),
        ["tree/skills-3.jpg", "tree/frame-3.png"]
    );
    let [icon, frame] = sprites(&items)[..] else {
        return Err("the node draws two sprites".into());
    };
    assert!(icon.clip_circle && !frame.clip_circle);
    // 26 sprite pixels are 26 * 2.66 tree units, drawn at scale 0.5 around the view center.
    assert!(close(icon.dest.size.width, 26.0 * 2.66 * 0.5));
    assert!(close(frame.dest.size.width, 39.0 * 2.66 * 0.5));
    assert!(close(frame.dest.origin.x, 400.0 - 39.0 * 2.66 * 0.5 / 2.0));
    assert_eq!(frame.dest.center(), CENTER);
    assert_eq!(frame.tint, None);
    Ok(())
}

#[test]
fn draws_node_sprites_at_wide_full_tree_zoom_scales() -> Result<(), Box<dyn Error>> {
    let mut drawing = poe1_icon_drawing(0.03)?;
    drawing.build.allocated.clear();
    let items = drawing.items();
    assert_eq!(
        drawing.sheets(&items),
        ["tree/skills-disabled-3.jpg", "tree/frame-3.png"]
    );
    Ok(())
}

#[test]
fn draws_a_small_framed_icon_inset_and_without_a_clip() -> Result<(), Box<dyn Error>> {
    let drawing = poe1_icon_drawing(0.2)?;
    let items = drawing.items();
    let [icon, frame] = sprites(&items)[..] else {
        return Err("the node draws two sprites".into());
    };
    // 26 sprite pixels are a radius of 6.9 pixels at scale 0.2.
    assert!(!icon.clip_circle);
    assert!(close(icon.dest.size.width, 26.0 * 2.66 * 0.2 * 0.84));
    assert_eq!(drawing.sheets(&items)[1], "tree/frame-3.png");
    assert!(!frame.clip_circle);
    Ok(())
}

#[test]
fn clips_an_icon_of_10_pixels_radius_or_more_to_its_circle() -> Result<(), Box<dyn Error>> {
    let drawing = poe1_icon_drawing(20.0 / (26.0 * 2.66))?;
    let items = drawing.items();
    let icon = sprites(&items).first().copied().ok_or("the node draws")?;
    assert!(icon.clip_circle);
    assert!(close(icon.dest.size.width, 20.0));
    Ok(())
}

#[test]
fn draws_the_plain_node_while_a_sheet_of_its_art_still_loads() -> Result<(), Box<dyn Error>> {
    let mut drawing = poe1_icon_drawing(0.5)?;
    if let Some(art) = drawing.art.as_mut() {
        art.unload("tree/frame-3.png");
    }
    let items = drawing.items();
    assert_eq!(sprites(&items).len(), 0);
    assert_ne!(fills(&items).len(), 0);
    Ok(())
}

#[test]
fn skips_nodes_off_the_view() -> Result<(), Box<dyn Error>> {
    let node = GraphNode {
        icon: Some(POE1_ICON.to_owned()),
        ..test_support::node(1, NodeStyle::Normal, 50_000.0, 0.0)
    };
    let drawing = Drawing::new(Game::Poe1, vec![node], Some(TreeArt::poe1_node_fixture()?));
    assert_eq!(drawing.items().len(), 0);
    Ok(())
}

#[test]
fn draws_the_effect_of_an_allocated_mastery_before_the_nodes() -> Result<(), Box<dyn Error>> {
    let mastery = GraphNode {
        active_effect_image: Some("Art/Effect.png".to_owned()),
        active_icon: Some("Art/Active.png".to_owned()),
        mastery_effects: vec![MasteryEffect {
            id: 1,
            stats: Vec::new(),
        }],
        ..test_support::node(2, NodeStyle::Mastery, 0.0, 0.0)
    };
    let nodes = vec![
        GraphNode {
            icon: Some(POE1_ICON.to_owned()),
            ..test_support::node(1, NodeStyle::Normal, 10.0, 0.0)
        },
        mastery,
    ];
    let art = TreeArt::poe1_node_fixture()?;
    let drawing = Drawing::new(Game::Poe1, nodes, Some(art)).allocated(&[2]);
    let items = drawing.items();
    let sheets = drawing.sheets(&items);
    assert_eq!(sheets.first(), Some(&"tree/mastery-active-effect-3.png"));
    assert_eq!(sheets.last(), Some(&"tree/mastery-active-selected-3.png"));
    // A locked node draws no effect.
    let mut locked = drawing;
    if let Some(node) = locked.graph.node(2).cloned() {
        let nodes = vec![GraphNode {
            unlock_nodes: vec![99],
            ..node
        }];
        locked.graph = test_support::graph(Game::Poe1, nodes, &[]);
    }
    assert_eq!(locked.items().len(), 0);
    Ok(())
}

#[test]
fn fills_a_dark_disc_inside_iconless_skill_frames() -> Result<(), Box<dyn Error>> {
    let small = test_support::node(3, NodeStyle::Normal, 0.0, 0.0);
    let art = TreeArt::poe1_node_fixture()?;
    let drawing = Drawing::new(Game::Poe1, vec![small], Some(art)).allocated(&[3]);
    let items = drawing.items();
    assert_eq!(drawing.sheets(&items), ["tree/frame-3.png"]);
    let [disc] = fills(&items)[..] else {
        return Err("the node fills one disc".into());
    };
    assert_eq!(disc.color, Rgba::rgb(0x16, 0x1a, 0x22));
    let Shape::Circle { radius, .. } = disc.shape else {
        return Err("the disc is a circle".into());
    };
    assert!(close(radius, 39.0 * 2.66 * 0.5 * 0.36));
    assert!(matches!(items.first(), Some(DrawItem::Fill(_))));
    Ok(())
}

#[test]
fn draws_nothing_for_a_hidden_poe2_class_start() -> Result<(), Box<dyn Error>> {
    let class_start = GraphNode {
        name: "SIX".to_owned(),
        ..test_support::node(1, NodeStyle::Start, 0.0, 0.0)
    };
    let art = TreeArt::poe2_node_fixture()?;
    let mut drawing = Drawing::new(Game::Poe2, vec![class_start], Some(art)).allocated(&[1]);
    drawing.pointer.hover = Some(1);
    assert_eq!(drawing.items().len(), 0);
    Ok(())
}

#[test]
fn draws_a_node_of_each_tree_version_with_its_own_sheets() -> Result<(), Box<dyn Error>> {
    let node = icon_node(
        1,
        NodeStyle::Normal,
        "Art/2DArt/SkillIcons/passives/LightningDamagenode.dds",
    );
    let older = TreeArt::poe2_array_node_fixture()?;
    let drawing = Drawing::new(Game::Poe2, vec![node.clone()], Some(older)).allocated(&[1]);
    let items = drawing.items();
    assert_eq!(
        drawing.sheets(&items),
        [
            "tree/arrays/skills_64_64.png",
            "tree/arrays/group-background_112_112.png"
        ]
    );
    let current = TreeArt::poe2_node_fixture()?;
    let drawing = Drawing::new(Game::Poe2, vec![node], Some(current)).allocated(&[1]);
    let items = drawing.items();
    assert_eq!(drawing.sheets(&items), ["tree/frame.webp"]);
    Ok(())
}

#[test]
fn draws_the_weapon_set_ring_the_conquered_mark_and_the_path_and_hover_rings()
-> Result<(), Box<dyn Error>> {
    let mut drawing = poe1_icon_drawing(0.5)?;
    drawing.build.weapon_sets.second.insert(1);
    drawing.build.annotations.timeless.insert(
        1,
        TimelessNodeAnnotation {
            node_id: 1,
            original_name: String::new(),
            display_name: String::new(),
            stats: Vec::new(),
            replaced: true,
            jewel_name: String::new(),
        },
    );
    drawing.pointer.hover = Some(1);
    let items = drawing.items();
    let rings: Vec<_> = strokes(&items)
        .iter()
        .map(|stroke| {
            let radius = match stroke.segments[..] {
                [Segment::Circle { radius, .. }] => radius,
                _ => f64::NAN,
            };
            (stroke.color, radius, stroke.glow.is_some())
        })
        .collect();
    // The ring radius of a `PoE` 1 normal sprite node is 40 tree units.
    let radius = 40.0 * 0.5;
    assert_eq!(rings.len(), 3);
    assert_eq!(rings[0].0, WeaponSet::Second.edge_color());
    assert!(close(rings[0].1, radius) && !rings[0].2);
    assert_eq!(rings[1].0, Rgba::from_rgba8(214, 48, 49, 0.9));
    assert!(close(rings[1].1, radius * 0.9) && rings[1].2);
    assert_eq!(rings[2].0, palette::HOVER);
    assert!(close(rings[2].1, radius + 3.0));
    Ok(())
}

#[test]
fn unallocated_weapon_set_node_does_not_get_weapon_set_ring() -> Result<(), Box<dyn Error>> {
    let node = icon_node(1, NodeStyle::Normal, POE2_ICON);
    let art = TreeArt::poe2_node_fixture()?;
    let mut drawing = Drawing::new(Game::Poe2, vec![node], Some(art));
    // Stale weapon-set membership on an unallocated node (e.g. after undo, upstream 191a0aea1).
    drawing.build.weapon_sets.first.insert(1);
    let items = drawing.items();
    assert_eq!(strokes(&items).len(), 0);
    Ok(())
}

#[test]
fn quest_node_draws_frame_below_icon_and_golden_number_above() -> Result<(), Box<dyn Error>> {
    let quest = GraphNode {
        quest_reward: true,
        variant_index: Some(2),
        node_overlay: Some(pob_data_gen::tree::NodeOverlay {
            alloc: "art/bonusbg_active.dds".to_owned(),
            path: "art/bonusbg_active.dds".to_owned(),
            unalloc: "art/bonusbg_active.dds".to_owned(),
        }),
        ..icon_node(
            22_820,
            NodeStyle::Normal,
            "Art/2DArt/SkillIcons/passives/LightningDamagenode.dds",
        )
    };
    let art = TreeArt::poe2_array_node_fixture()?;
    let drawing = Drawing::new(Game::Poe2, vec![quest], Some(art)).allocated(&[22_820]);
    let items = drawing.items();
    assert_eq!(
        drawing.sheets(&items),
        [
            "tree/arrays/group-background_188_188.png",
            "tree/arrays/skills_64_64.png",
            "tree/arrays/group-background_108_108.png",
        ]
    );
    Ok(())
}

#[test]
fn tints_green_the_frames_of_the_nodes_that_the_hovered_unseen_path_unlocks()
-> Result<(), Box<dyn Error>> {
    let unseen_path = icon_node(UNSEEN_PATH_ID, NodeStyle::Notable, POE2_ICON);
    let oracle = GraphNode {
        unlock_nodes: vec![UNSEEN_PATH_ID],
        ..icon_node(2, NodeStyle::Normal, POE2_ICON)
    };
    let art = TreeArt::poe2_node_fixture()?;
    let mut drawing =
        Drawing::new(Game::Poe2, vec![unseen_path, oracle], Some(art)).allocated(&[2]);
    drawing.pointer.hover = Some(UNSEEN_PATH_ID);
    drawing.pointer.path = vec![UNSEEN_PATH_ID];
    let items = drawing.items();
    let tints: Vec<_> = sprites(&items).iter().map(|draw| draw.tint).collect();
    // The Unseen Path draws its icon, the Oracle node its icon and green frame.
    assert_eq!(tints, [None, None, Some(Tint::BrightGreen)]);
    Ok(())
}

#[test]
fn lists_and_redraws_in_full_color_the_poe2_nodes_named_as_the_hover() -> Result<(), Box<dyn Error>>
{
    let names = ["Shock Chance", "Shock Chance", "Lightning Damage"];
    let nodes = (1..).zip(names).map(|(id, name)| {
        let mut node = icon_node(id, NodeStyle::Normal, POE2_ICON);
        node.name = name.to_owned();
        node.position.x = f64::from(id) * 100.0;
        node
    });
    let nodes = nodes.collect();
    let art = TreeArt::poe2_node_fixture()?;
    let mut drawing = Drawing::new(Game::Poe2, nodes, Some(art)).allocated(&[3]);
    drawing.pointer.hover = Some(2);
    let items = drawing.items();
    let full = drawing
        .sheets(&items)
        .into_iter()
        .filter(|sheet| *sheet == "tree/skills.webp")
        .count();
    assert_eq!(full, 3);
    let hovered = |graph: &TreeGraph, hover| {
        let pointer = PointerMarks {
            hover,
            ..PointerMarks::default()
        };
        let scene = test_support::scene(graph, None, &drawing.build, &pointer);
        hovered_name_nodes(&Frame::new(&scene, true))
    };
    assert_eq!(hovered(&drawing.graph, Some(2)), [1, 2]);
    assert_eq!(hovered(&drawing.graph, None).len(), 0);
    // `PoE` 1 icons do not change with the hover.
    let poe1 = test_support::graph(Game::Poe1, drawing.graph.nodes().to_vec(), &[]);
    assert_eq!(hovered(&poe1, Some(2)).len(), 0);
    Ok(())
}

#[test]
fn the_power_heatmap_tints_the_icon_and_the_allocated_frame() -> Result<(), Box<dyn Error>> {
    let mut drawing = poe1_icon_drawing(0.5)?;
    let allocated = drawing.items();
    drawing.build.power = Some(PowerHeatmap::default());
    // An allocated node keeps its look.
    assert_eq!(drawing.items(), allocated);

    drawing.build.allocated.clear();
    let black = Some(Tint::Recolor(Rgba::rgb(0, 0, 0)));
    let items = drawing.items();
    let [icon, frame] = sprites(&items)[..] else {
        return Err("the node draws two sprites".into());
    };
    assert_eq!((icon.tint, frame.tint), (black, black));
    assert_eq!(sprites(&allocated)[1].source, frame.source);
    assert_eq!(strokes(&items).len(), 0, "the heatmap draws no ring");

    // The hover and the path add their rings and keep the color.
    drawing.pointer.hover = Some(1);
    drawing.pointer.path = vec![1];
    let hovered = drawing.items();
    assert!(sprites(&hovered).iter().all(|sprite| sprite.tint == black));
    assert_eq!(strokes(&hovered).len(), 2);
    Ok(())
}

#[test]
fn the_power_heatmap_leaves_anointed_nodes_and_starts() -> Result<(), Box<dyn Error>> {
    let mut drawing = poe1_icon_drawing(0.5)?;
    drawing.build.allocated.clear();
    drawing.build.power = Some(PowerHeatmap::default());
    drawing.build.annotations.anointed.insert(1);
    let items = drawing.items();
    assert!(sprites(&items).iter().all(|sprite| sprite.tint.is_none()));
    let start = test_support::node(2, NodeStyle::Start, 0.0, 0.0);
    assert_eq!(drawing.build.power_color(&start), None);
    Ok(())
}
