//! Tests of the `PoE` 1 node sprites.

use std::error::Error;

use super::{POE1_ICON, icon_node, input, name_of};
use crate::art::TreeArt;
use crate::art::nodes::jewels::poe1_jewel_socket;
use crate::art::nodes::{FrameState, NodeArtInput};
use crate::layout::{GraphNode, MasteryEffect, NodeStyle};
use crate::test_support;

/// The frame of the node of `input`, as its category and key.
fn frame_of<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> Option<(&'a str, &'a str)> {
    name_of(art, art.pick_node_art(input).frame)
}

fn ascendancy_node(id: u32, ascendancy: &str) -> GraphNode {
    GraphNode {
        ascendancy_name: Some(ascendancy.to_owned()),
        ..icon_node(id, NodeStyle::Normal, POE1_ICON)
    }
}

#[test]
fn picks_active_or_inactive_icons_and_the_frame_of_each_state() -> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe1_node_fixture()?;
    let normal = icon_node(1, NodeStyle::Normal, POE1_ICON);
    let allocated = art.pick_node_art(&input(&normal, FrameState::Alloc));
    assert!(allocated.clip_icon);
    assert_eq!(
        name_of(&art, allocated.frame),
        Some(("frame", "PSSkillFrameActive"))
    );
    assert_eq!(
        name_of(&art, allocated.icon),
        Some(("normalActive", POE1_ICON))
    );
    let path = art.pick_node_art(&input(&normal, FrameState::Path));
    assert_eq!(
        name_of(&art, path.frame),
        Some(("frame", "PSSkillFrameHighlighted"))
    );
    assert_eq!(
        name_of(&art, path.icon),
        Some(("normalInactive", POE1_ICON))
    );
    assert_eq!(
        frame_of(&art, &input(&normal, FrameState::Unalloc)),
        Some(("frame", "PSSkillFrame"))
    );
    Ok(())
}

#[test]
fn uses_notable_keystone_and_anointed_notable_frames() -> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe1_node_fixture()?;
    let notable = icon_node(2, NodeStyle::Notable, POE1_ICON);
    assert_eq!(
        frame_of(&art, &input(&notable, FrameState::Unalloc)),
        Some(("frame", "NotableFrameUnallocated"))
    );
    let anointed = NodeArtInput {
        anointed: true,
        ..input(&notable, FrameState::Alloc)
    };
    assert_eq!(
        frame_of(&art, &anointed),
        Some(("frame", "BlightedNotableFrameAllocated"))
    );
    // Without blighted art of the state, an anointed notable keeps its own frame.
    let anointed_unallocated = NodeArtInput {
        state: FrameState::Unalloc,
        ..anointed
    };
    assert_eq!(
        frame_of(&art, &anointed_unallocated),
        Some(("frame", "NotableFrameUnallocated"))
    );
    let keystone = icon_node(3, NodeStyle::Keystone, POE1_ICON);
    let path = art.pick_node_art(&input(&keystone, FrameState::Path));
    assert_eq!(
        name_of(&art, path.frame),
        Some(("frame", "KeystoneFrameCanAllocate"))
    );
    assert_eq!(
        name_of(&art, path.icon),
        Some(("keystoneInactive", POE1_ICON))
    );
    Ok(())
}

#[test]
fn uses_the_ascendancy_frames_from_a_bloodline_sheet_with_the_ascendancy()
-> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe1_node_fixture()?;
    let slayer = ascendancy_node(4, "Slayer");
    assert_eq!(
        frame_of(&art, &input(&slayer, FrameState::Path)),
        Some(("ascendancy", "AscendancyFrameSmallCanAllocate"))
    );
    let trialmaster = ascendancy_node(5, "Trialmaster");
    assert_eq!(
        frame_of(&art, &input(&trialmaster, FrameState::Alloc)),
        Some(("trialmasterBloodline", "AscendancyFrameSmallAllocated"))
    );
    // Warden, Warlock, and Primalist use the standard ascendancy frames, though
    // `azmeriBloodline` holds their `Classes*` art.
    for class in ["Warden", "Warlock", "Primalist"] {
        let node = ascendancy_node(12, class);
        assert_eq!(
            frame_of(&art, &input(&node, FrameState::Alloc)),
            Some(("ascendancy", "AscendancyFrameSmallAllocated"))
        );
        let classes = art.poe1_ascendancy_art(class).ok_or("the class art")?;
        let expected = art
            .sprite("azmeriBloodline", &format!("Classes{class}"))
            .ok_or("the fixture has the class art")?;
        assert!(std::ptr::eq(classes, expected));
    }
    let azmeri = ascendancy_node(14, "Azmeri");
    assert_eq!(
        frame_of(&art, &input(&azmeri, FrameState::Alloc)),
        Some(("azmeriBloodline", "AscendancyFrameSmallAllocated"))
    );
    let large = GraphNode {
        kind: NodeStyle::Notable,
        ..ascendancy_node(15, "Slayer")
    };
    assert_eq!(
        frame_of(&art, &input(&large, FrameState::Alloc)),
        Some(("ascendancy", "AscendancyFrameLargeAllocated"))
    );
    Ok(())
}

#[test]
fn picks_the_mastery_icon_of_each_state_and_the_effect_of_an_allocated_mastery()
-> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe1_node_fixture()?;
    let mastery = GraphNode {
        active_effect_image: Some("Art/Effect.png".to_owned()),
        active_icon: Some("Art/Active.png".to_owned()),
        inactive_icon: Some("Art/Inactive.png".to_owned()),
        mastery_effects: vec![MasteryEffect {
            id: 1,
            stats: Vec::new(),
        }],
        ..test_support::node(6, NodeStyle::Mastery, 0.0, 0.0)
    };
    let allocated = art.pick_node_art(&input(&mastery, FrameState::Alloc));
    assert!(!allocated.clip_icon);
    assert_eq!(
        name_of(&art, allocated.effect),
        Some(("masteryActiveEffect", "Art/Effect.png"))
    );
    assert_eq!(
        name_of(&art, allocated.icon),
        Some(("masteryActiveSelected", "Art/Active.png"))
    );
    let connected = NodeArtInput {
        connected: true,
        ..input(&mastery, FrameState::Unalloc)
    };
    let icon_category = |input: &NodeArtInput<'_>| {
        name_of(&art, art.pick_node_art(input).icon).map(|(category, _)| category)
    };
    assert_eq!(icon_category(&connected), Some("masteryConnected"));
    assert_eq!(
        icon_category(&input(&mastery, FrameState::Path)),
        Some("masteryConnected")
    );
    assert_eq!(
        icon_category(&input(&mastery, FrameState::Unalloc)),
        Some("masteryInactive")
    );
    let blank = icon_node(
        7,
        NodeStyle::Mastery,
        "Art/2DArt/SkillIcons/passives/MasteryBlank.png",
    );
    assert_eq!(
        icon_category(&input(&blank, FrameState::Unalloc)),
        Some("mastery")
    );
    Ok(())
}

#[test]
fn frames_sockets_and_shows_the_jewel_with_alternate_art_in_cluster_sockets()
-> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe1_node_fixture()?;
    let socket = test_support::node(8, NodeStyle::Socket, 0.0, 0.0);
    let keys = |input: &NodeArtInput<'_>| {
        let picked = art.pick_node_art(input);
        let key = |part| name_of(&art, part).map(|(_, key)| key);
        (key(picked.frame), key(picked.jewel))
    };
    let with_jewel = |node, jewel| NodeArtInput {
        jewel: Some(jewel),
        ..input(node, FrameState::Alloc)
    };
    assert_eq!(
        keys(&with_jewel(&socket, "Rarity: Rare\nFoo\nCobalt Jewel")),
        (Some("JewelFrameAllocated"), Some("JewelSocketActiveBlue"))
    );
    let unallocated = NodeArtInput {
        jewel: Some("Cobalt Jewel"),
        ..input(&socket, FrameState::Unalloc)
    };
    assert_eq!(keys(&unallocated), (Some("JewelFrameUnallocated"), None));
    let cluster = NodeArtInput {
        cluster_socket: true,
        ..with_jewel(&socket, "Crimson Jewel")
    };
    assert_eq!(
        keys(&cluster),
        (
            Some("JewelSocketAltActive"),
            Some("JewelSocketActiveRedAlt")
        )
    );
    let expansion = GraphNode {
        is_expansion_socket: true,
        ..test_support::node(13, NodeStyle::Socket, 0.0, 0.0)
    };
    assert_eq!(
        keys(&with_jewel(&expansion, "Crimson Jewel")),
        (
            Some("JewelSocketAltActive"),
            Some("JewelSocketActiveRedAlt")
        )
    );
    // A Putrid Seed (Blightcore) uses the normal frame even in an expansion socket.
    let seed = with_jewel(&expansion, "Rarity: UNIQUE\nPutrid Seed\nMycelium Core");
    assert_eq!(
        keys(&seed),
        (
            Some("JewelFrameAllocated"),
            Some("JewelSocketActiveBlightcore")
        )
    );
    Ok(())
}

#[test]
fn uses_azmeri_frames_and_charm_art_for_charm_sockets() -> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe1_node_fixture()?;
    let charm = GraphNode {
        name: "Charm Socket".to_owned(),
        ascendancy_name: Some("Primalist".to_owned()),
        ..test_support::node(15, NodeStyle::Socket, 0.0, 0.0)
    };
    let keys = |state, jewel| {
        let picked = art.pick_node_art(&NodeArtInput {
            jewel,
            ..input(&charm, state)
        });
        let key = |part| name_of(&art, part).map(|(_, key)| key);
        (key(picked.frame), key(picked.jewel))
    };
    assert_eq!(
        keys(FrameState::Unalloc, None),
        (Some("AzmeriJewelFrameUnallocated"), None)
    );
    assert_eq!(
        keys(FrameState::Path, None),
        (Some("AzmeriJewelFrameCanAllocate"), None)
    );
    assert_eq!(
        keys(
            FrameState::Alloc,
            Some("Rarity: MAGIC\nStout Ursine Charm of the Bear")
        ),
        (
            Some("AzmeriJewelFrameAllocated"),
            Some("CharmSocketActiveStr")
        )
    );
    let jewel_key = |text| keys(FrameState::Alloc, Some(text)).1;
    assert_eq!(jewel_key("Corvine Charm"), Some("CharmSocketActiveInt"));
    assert_eq!(jewel_key("Lupine Charm"), Some("CharmSocketActiveDex"));
    Ok(())
}

#[test]
fn maps_jewel_bases_with_magic_and_synthesized_headers_to_the_socket_art() {
    assert_eq!(
        [
            poe1_jewel_socket("Timeless Jewel", false),
            poe1_jewel_socket("Murderous Eye Jewel", false),
            poe1_jewel_socket("Large Cluster Jewel", true),
            poe1_jewel_socket("Cobalt Jewel", true),
        ],
        [
            Some("JewelSocketActiveLegion"),
            Some("JewelSocketActiveAbyss"),
            Some("JewelSocketActiveAltPurple"),
            Some("JewelSocketActiveBlueAlt"),
        ]
    );
    assert_eq!(
        poe1_jewel_socket(
            "Rarity: MAGIC\nVivid Crimson Jewel of Focus\n--------\nCobalt Jewel",
            false
        ),
        Some("JewelSocketActiveRed")
    );
    assert_eq!(
        poe1_jewel_socket(
            "Rarity: RARE\r\nDoom Eye\r\nSynthesised Searching Eye Jewel\r\nImplicits: 1",
            false
        ),
        Some("JewelSocketActiveAbyss")
    );
    assert_eq!(poe1_jewel_socket("Ruby", false), None);
    // A base inside a longer word is not the base.
    assert_eq!(poe1_jewel_socket("Crimson Jewelry", false), None);
}

#[test]
fn uses_the_class_art_of_an_allocated_start_and_the_middle_emblem_of_ascendancy_starts()
-> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe1_node_fixture()?;
    let start = GraphNode {
        name: "MARAUDER".to_owned(),
        ..test_support::node(9, NodeStyle::Start, 0.0, 0.0)
    };
    assert_eq!(
        frame_of(&art, &input(&start, FrameState::Alloc)),
        Some(("startNode", "centermarauder"))
    );
    assert_eq!(
        frame_of(&art, &input(&start, FrameState::Unalloc)),
        Some(("startNode", "PSStartNodeBackgroundInactive"))
    );
    let ascendancy_start = GraphNode {
        ascendancy_name: Some("Slayer".to_owned()),
        ..test_support::node(10, NodeStyle::Start, 0.0, 0.0)
    };
    assert_eq!(
        frame_of(&art, &input(&ascendancy_start, FrameState::Alloc)),
        Some(("ascendancy", "AscendancyMiddle"))
    );
    Ok(())
}

#[test]
fn leaves_out_art_that_the_manifest_lacks() -> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe1_node_fixture()?;
    let missing = icon_node(11, NodeStyle::Keystone, "Art/Missing.png");
    let picked = art.pick_node_art(&input(&missing, FrameState::Alloc));
    assert!(picked.icon.is_none());
    assert!(picked.frame.is_none());
    assert!(!picked.hidden);
    Ok(())
}
