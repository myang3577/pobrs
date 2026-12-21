//! Tests of the `PoE` 2 node sprites, of the 1.0 tree and of a tree before 1.0.

use std::error::Error;

use pob_data_gen::tree::NodeOverlay;

use super::{POE2_ARRAY_ICON, POE2_ICON, icon_node, input, name_of, radius_of};
use crate::art::TreeArt;
use crate::art::nodes::{FrameState, NodeArtInput, NodePart};
use crate::layout::{GraphNode, NodeStyle};
use crate::test_support;

/// The category, the key, and the target size of `part`.
fn sized<'a>(art: &'a TreeArt, part: Option<NodePart<'_>>) -> Option<(&'a str, &'a str, f64)> {
    let (category, key) = name_of(art, part)?;
    Some((category, key, radius_of(part)?))
}

fn overlay(prefix: &str, unallocated: &str) -> NodeOverlay {
    NodeOverlay {
        alloc: format!("{prefix}Allocated"),
        path: format!("{prefix}CanAllocate"),
        unalloc: format!("{prefix}{unallocated}"),
    }
}

/// Checks the icons and frames of an allocated small passive and an unallocated notable with
/// `icon`, at the upstream target sizes.
fn assert_skill_art(art: &TreeArt, icon: &str) {
    let normal = icon_node(1, NodeStyle::Normal, icon);
    let allocated = art.pick_node_art(&input(&normal, FrameState::Alloc));
    assert!(allocated.clip_icon);
    assert_eq!(
        sized(art, allocated.frame),
        Some(("frame", "PSSkillFrameActive", 54.0))
    );
    assert_eq!(sized(art, allocated.icon), Some(("skills", icon, 37.0)));
    let notable = icon_node(2, NodeStyle::Notable, icon);
    let unallocated = art.pick_node_art(&input(&notable, FrameState::Unalloc));
    assert_eq!(
        sized(art, unallocated.frame),
        Some(("frame", "NotableFrameUnallocated", 80.0))
    );
    assert_eq!(
        sized(art, unallocated.icon),
        Some(("skillsDisabled", icon, 54.0))
    );
}

#[test]
fn uses_skills_or_half_gray_skills_icons_with_the_upstream_target_sizes()
-> Result<(), Box<dyn Error>> {
    assert_skill_art(&TreeArt::poe2_node_fixture()?, POE2_ICON);
    Ok(())
}

#[test]
fn draws_the_icon_in_full_color_only_when_the_input_asks_for_it() -> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe2_node_fixture()?;
    let normal = icon_node(1, NodeStyle::Normal, POE2_ICON);
    let category = |full_icon, state| {
        let input = NodeArtInput {
            full_icon,
            ..input(&normal, state)
        };
        name_of(&art, art.pick_node_art(&input).icon).map(|(category, _)| category)
    };
    assert_eq!(category(true, FrameState::Unalloc), Some("skills"));
    assert_eq!(category(false, FrameState::Alloc), Some("skillsDisabled"));
    Ok(())
}

#[test]
fn uses_the_frame_of_the_node_itself_before_the_frame_of_its_kind() -> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe2_node_fixture()?;
    let pathfinder = GraphNode {
        ascendancy_name: Some("Pathfinder".to_owned()),
        node_overlay: Some(overlay("AscendancyFrameNormal", "Unallocated")),
        ..icon_node(3, NodeStyle::Normal, POE2_ICON)
    };
    let frame = art
        .pick_node_art(&input(&pathfinder, FrameState::Alloc))
        .frame;
    assert_eq!(
        sized(&art, frame),
        Some(("frame", "AscendancyFrameNormalAllocated", 80.0))
    );
    let oracle = GraphNode {
        node_overlay: Some(overlay("OracleFrame", "Unallocated")),
        ..icon_node(7, NodeStyle::Normal, POE2_ICON)
    };
    let frame = art.pick_node_art(&input(&oracle, FrameState::Path)).frame;
    assert_eq!(
        sized(&art, frame),
        Some(("frame", "OracleFrameCanAllocate", 54.0))
    );
    Ok(())
}

#[test]
fn shows_the_middle_emblem_of_an_ascendancy_start_and_hides_a_class_start()
-> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe2_node_fixture()?;
    let start = GraphNode {
        ascendancy_name: Some("Pathfinder".to_owned()),
        node_overlay: Some(overlay("AscendancyFrameNormal", "Unallocated")),
        ..test_support::node(4, NodeStyle::Start, 0.0, 0.0)
    };
    let frame = |state| name_of(&art, art.pick_node_art(&input(&start, state)).frame);
    assert_eq!(
        frame(FrameState::Alloc),
        Some(("frame", "AscendancyMiddle"))
    );
    // Upstream draws the emblem of an unallocated ascendancy start half gray.
    assert_eq!(
        frame(FrameState::Unalloc),
        Some(("frameDisabled", "AscendancyMiddle"))
    );
    let class_start = test_support::node(5, NodeStyle::Start, 0.0, 0.0);
    let hidden = art.pick_node_art(&input(&class_start, FrameState::Alloc));
    assert!(hidden.hidden);
    assert!(hidden.frame.is_none() && hidden.icon.is_none());
    Ok(())
}

#[test]
fn frames_a_socket_with_the_jewel_frame_and_the_1_0_tree_has_no_jewel_art()
-> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe2_node_fixture()?;
    let socket = test_support::node(6, NodeStyle::Socket, 0.0, 0.0);
    let picked = art.pick_node_art(&NodeArtInput {
        jewel: Some("Megalomaniac\nDiamond"),
        ..input(&socket, FrameState::Alloc)
    });
    assert!(!picked.clip_icon);
    assert_eq!(
        sized(&art, picked.frame),
        Some(("frame", "JewelFrameAllocated", 76.0))
    );
    assert!(picked.icon.is_none() && picked.jewel.is_none() && picked.effect.is_none());
    Ok(())
}

#[test]
fn draws_a_notable_that_holds_a_jewel_as_a_socket_without_an_icon() -> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe2_node_fixture()?;
    let phylactery = GraphNode {
        name: "Crystalline Phylactery".to_owned(),
        ascendancy_name: Some("Lich".to_owned()),
        contain_jewel_socket: true,
        node_overlay: Some(overlay("JewelSocketAlt", "Normal")),
        ..icon_node(17_788, NodeStyle::Notable, POE2_ICON)
    };
    let path = input(&phylactery, FrameState::Path);
    let picked = art.pick_node_art(&path);
    // Upstream draws its frame as the icon of the node: half gray unless the icon is full.
    assert_eq!(
        sized(&art, picked.frame),
        Some(("frameDisabled", "JewelSocketAltCanAllocate", 80.0))
    );
    assert!(!picked.clip_icon && picked.icon.is_none());
    let full = art.pick_node_art(&NodeArtInput {
        full_icon: true,
        ..path
    });
    assert_eq!(
        name_of(&art, full.frame).map(|(category, _)| category),
        Some("frame")
    );
    Ok(())
}

#[test]
fn sizes_the_art_behind_an_allocated_mastery() -> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe2_node_fixture()?;
    let mastery = GraphNode {
        active_effect_image: Some("Art/MasteryLightningPattern.png".to_owned()),
        ..test_support::node(8, NodeStyle::Mastery, 0.0, 0.0)
    };
    let effect = |state| sized(&art, art.pick_node_art(&input(&mastery, state)).effect);
    assert_eq!(
        effect(FrameState::Alloc),
        Some((
            "masteryActiveEffect",
            "Art/MasteryLightningPattern.png",
            380.0
        ))
    );
    assert_eq!(effect(FrameState::Path), None);
    Ok(())
}

#[test]
fn draws_the_icons_and_frames_of_a_tree_before_1_0() -> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe2_array_node_fixture()?;
    assert_skill_art(&art, POE2_ARRAY_ICON);
    let lich = GraphNode {
        ascendancy_name: Some("Abyssal Lich".to_owned()),
        node_overlay: Some(overlay("Abyssal LichFrameSmall", "Normal")),
        ..icon_node(3, NodeStyle::Normal, POE2_ARRAY_ICON)
    };
    let frame = art.pick_node_art(&input(&lich, FrameState::Alloc)).frame;
    assert_eq!(
        sized(&art, frame),
        Some(("frame", "Abyssal LichFrameSmallAllocated", 80.0))
    );
    let start = GraphNode {
        ascendancy_name: Some("Deadeye".to_owned()),
        ..test_support::node(4, NodeStyle::Start, 0.0, 0.0)
    };
    let frame = art.pick_node_art(&input(&start, FrameState::Alloc)).frame;
    assert_eq!(name_of(&art, frame), Some(("frame", "AscendancyMiddle")));
    Ok(())
}

#[test]
fn draws_the_art_of_the_jewel_in_an_allocated_socket_of_a_tree_before_1_0()
-> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe2_array_node_fixture()?;
    let socket = test_support::node(5, NodeStyle::Socket, 0.0, 0.0);
    let jewel = |text, allocated| {
        let input = NodeArtInput {
            allocated,
            jewel: Some(text),
            ..input(&socket, FrameState::Alloc)
        };
        sized(&art, art.pick_node_art(&input).jewel)
    };
    assert_eq!(jewel("Ruby", true), Some(("jewelSockets", "Ruby", 76.0)));
    assert_eq!(
        jewel("Rarity: Rare\nGloom Spark\nTime-Lost Ruby", true),
        Some(("jewelSockets", "Time-Lost Ruby", 76.0))
    );
    assert_eq!(
        jewel("Rarity: Unique\nUndying Hate\nDiamond", true),
        Some(("jewelSockets", "Undying Hate", 76.0))
    );
    // A base inside a longer title picks the longest key that it holds.
    assert_eq!(
        jewel("Rarity: Magic\nGleaming Time-Lost Ruby of Haste", true),
        Some(("jewelSockets", "Time-Lost Ruby", 76.0))
    );
    assert_eq!(jewel("Ruby", false), None);
    Ok(())
}

#[test]
fn quest_nodes_use_quest_sizes_draw_frame_under_icon_and_show_variant_badge()
-> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe2_array_node_fixture()?;
    let quest = GraphNode {
        quest_reward: true,
        variant_index: Some(2),
        node_overlay: Some(NodeOverlay {
            alloc: "art/bonusbg_active.dds".to_owned(),
            path: "art/bonusbg_active.dds".to_owned(),
            unalloc: "art/bonusbg_active.dds".to_owned(),
        }),
        ..icon_node(22_820, NodeStyle::Normal, POE2_ARRAY_ICON)
    };
    let allocated = art.pick_node_art(&input(&quest, FrameState::Alloc));
    assert!(allocated.frame_under_icon);
    assert!(!allocated.clip_icon);
    assert_eq!(
        sized(&art, allocated.icon),
        Some(("skills", POE2_ARRAY_ICON, 72.0))
    );
    assert_eq!(
        sized(&art, allocated.frame),
        Some(("frame", "art/bonusbg_active.dds", 80.0))
    );
    assert_eq!(
        sized(&art, allocated.badge),
        Some(("frame", "GoldenNumber2", 46.0))
    );
    let unallocated = art.pick_node_art(&input(&quest, FrameState::Unalloc));
    assert!(unallocated.badge.is_none());
    Ok(())
}

#[test]
fn replacement_ascendancy_swaps_per_ascendancy_frame_prefix() -> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe2_array_node_fixture()?;
    let lich_node = GraphNode {
        ascendancy_name: Some("Lich".to_owned()),
        node_overlay: Some(overlay("LichFrameSmall", "Normal")),
        ..icon_node(2995, NodeStyle::Normal, POE2_ARRAY_ICON)
    };
    let swapped = art.pick_node_art(&NodeArtInput {
        ascendancy_override: Some("Abyssal Lich"),
        ..input(&lich_node, FrameState::Alloc)
    });
    assert_eq!(
        sized(&art, swapped.frame),
        Some(("frame", "Abyssal LichFrameSmallAllocated", 80.0))
    );
    Ok(())
}
