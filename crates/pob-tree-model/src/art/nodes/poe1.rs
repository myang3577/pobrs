//! The `PoE` 1 sprites of each node, as upstream `PassiveTreeView.lua` picks them.

use super::jewels::{is_blightcore_jewel, poe1_jewel_socket};
use super::{
    FrameState, JEWEL_FRAME, KEYSTONE_FRAME, NOTABLE_FRAME, NodeArt, NodeArtInput, NodePart,
    SKILL_FRAME, StateKeys,
};
use crate::art::TreeArt;
use crate::layout::{GraphNode, NodeStyle};

/// The class art of each class start node, by upstream node name (`classArt` upstream).
const START_ART: [(&str, &str); 7] = [
    ("DUELIST", "centerduelist"),
    ("MARAUDER", "centermarauder"),
    ("RANGER", "centerranger"),
    ("SEVEN", "centerscion"),
    ("SIX", "centershadow"),
    ("TEMPLAR", "centertemplar"),
    ("WITCH", "centerwitch"),
];

/// The bloodline sheet of each ascendancy that has one, by the lowercase id without spaces, as
/// upstream `bloodlineSpriteTypes` (`PassiveTree.lua`). Warden, Warlock, and Primalist are not
/// in it: their nodes use the `ascendancy` frames, though `azmeriBloodline` holds their
/// `Classes*` art.
const BLOODLINE_CATEGORIES: [(&str, &str); 11] = [
    ("aul", "aulBloodline"),
    ("azmeri", "azmeriBloodline"),
    ("breachlord", "breachlordBloodline"),
    ("catarina", "catarinaBloodline"),
    ("delirious", "deliriousBloodline"),
    ("farrul", "farrulBloodline"),
    ("kinginthemists", "kingInTheMistsBloodline"),
    ("lycia", "lyciaBloodline"),
    ("olroth", "olrothBloodline"),
    ("oshabi", "oshabiBloodline"),
    ("trialmaster", "trialmasterBloodline"),
];

const AZMERI_JEWEL_FRAME: StateKeys = [
    "AzmeriJewelFrameAllocated",
    "AzmeriJewelFrameCanAllocate",
    "AzmeriJewelFrameUnallocated",
];
const CHARM_FRAME: StateKeys = [
    "CharmFrameAllocated",
    "CharmFrameCanAllocate",
    "CharmFrameNormal",
];
const BLIGHTED_NOTABLE_FRAME: StateKeys = [
    "BlightedNotableFrameAllocated",
    "BlightedNotableFrameCanAllocate",
    "BlightedNotableFrameUnallocated",
];
const ASCENDANCY_FRAME_SMALL: StateKeys = [
    "AscendancyFrameSmallAllocated",
    "AscendancyFrameSmallCanAllocate",
    "AscendancyFrameSmallNormal",
];
const ASCENDANCY_FRAME_LARGE: StateKeys = [
    "AscendancyFrameLargeAllocated",
    "AscendancyFrameLargeCanAllocate",
    "AscendancyFrameLargeNormal",
];
/// The frames of expansion and cluster jewel sockets.
const JEWEL_SOCKET_ALT: StateKeys = [
    "JewelSocketAltActive",
    "JewelSocketAltCanAllocate",
    "JewelSocketAltNormal",
];

/// Whether `name` without its non-alphanumeric characters, in lowercase, is `id`.
fn is_ascendancy_id(name: &str, id: &str) -> bool {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|char| char.to_ascii_lowercase())
        .eq(id.chars())
}

/// The category of the node frames of the ascendancy: its bloodline sheet when the art has it,
/// else `ascendancy`.
fn ascendancy_category(art: &TreeArt, ascendancy: &str) -> &'static str {
    BLOODLINE_CATEGORIES
        .iter()
        .find(|(id, _)| is_ascendancy_id(ascendancy, id))
        .map(|&(_, category)| category)
        .filter(|category| art.sprites.contains_key(*category))
        .unwrap_or("ascendancy")
}

/// The sprites of a node of `input`.
pub(super) fn node_art<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> NodeArt<'a> {
    match input.node.kind {
        NodeStyle::Normal | NodeStyle::Notable | NodeStyle::Keystone => skill_art(art, input),
        NodeStyle::Mastery => mastery_art(art, input),
        NodeStyle::Socket => socket_art(art, input),
        NodeStyle::Start => start_art(art, input),
    }
}

fn is_charm_socket(node: &GraphNode) -> bool {
    node.name == "Charm Socket" || node.ascendancy_name.as_deref() == Some("Primalist")
}

fn charm_socket_art<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> NodeArt<'a> {
    let state = input.state;
    let frame = art
        .natural_part("frame", Some(state.pick(&AZMERI_JEWEL_FRAME)))
        .or_else(|| art.natural_part("azmeriBloodline", Some(state.pick(&CHARM_FRAME))))
        .or_else(|| art.natural_part("frame", Some(state.pick(&JEWEL_FRAME))));
    let jewel_key = input
        .jewel
        .filter(|_| input.allocated)
        .and_then(|jewel| poe1_jewel_socket(jewel, false));
    let jewel = art
        .natural_part("jewel", jewel_key)
        .or_else(|| art.natural_part("azmeriBloodline", jewel_key));
    NodeArt {
        frame,
        jewel,
        ..NodeArt::default()
    }
}

fn start_art<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> NodeArt<'a> {
    let node = input.node;
    let frame = if let Some(ascendancy) = &node.ascendancy_name {
        art.natural_part(
            ascendancy_category(art, ascendancy),
            Some("AscendancyMiddle"),
        )
    } else {
        let class_art = START_ART
            .iter()
            .find(|(name, _)| node.name.eq_ignore_ascii_case(name))
            .map(|&(_, key)| key)
            .filter(|_| input.allocated);
        let key = class_art.unwrap_or("PSStartNodeBackgroundInactive");
        art.natural_part("startNode", Some(key))
    };
    NodeArt {
        frame,
        ..NodeArt::default()
    }
}

fn socket_art<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> NodeArt<'a> {
    let node = input.node;
    if is_charm_socket(node) {
        return charm_socket_art(art, input);
    }
    let jewel = input.jewel.filter(|_| input.allocated);
    // Upstream draws a Blightcore jewel in the normal frame, even in an expansion socket.
    let blightcore = jewel.is_some_and(is_blightcore_jewel);
    let use_alt = (node.is_expansion_socket || input.cluster_socket) && !blightcore;
    let frame_keys = if use_alt {
        &JEWEL_SOCKET_ALT
    } else {
        &JEWEL_FRAME
    };
    let jewel_key = jewel.and_then(|text| poe1_jewel_socket(text, use_alt));
    NodeArt {
        frame: art.natural_part("frame", Some(input.state.pick(frame_keys))),
        jewel: art.natural_part("jewel", jewel_key),
        ..NodeArt::default()
    }
}

fn mastery_art<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> NodeArt<'a> {
    let node = input.node;
    let icon = node.icon.as_deref();
    if node.mastery_effects.is_empty() {
        return NodeArt {
            icon: art.natural_part("mastery", icon),
            ..NodeArt::default()
        };
    }
    if input.allocated {
        return NodeArt {
            effect: art.natural_part("masteryActiveEffect", node.active_effect_image.as_deref()),
            icon: art.natural_part(
                "masteryActiveSelected",
                node.active_icon.as_deref().or(icon),
            ),
            ..NodeArt::default()
        };
    }
    let inactive = node.inactive_icon.as_deref().or(icon);
    let category = if input.connected || input.state != FrameState::Unalloc {
        "masteryConnected"
    } else {
        "masteryInactive"
    };
    NodeArt {
        icon: art.natural_part(category, inactive),
        ..NodeArt::default()
    }
}

fn skill_frame<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> Option<NodePart<'a>> {
    let node = input.node;
    let state = input.state;
    if let Some(ascendancy) = &node.ascendancy_name {
        let keys = if node.kind == NodeStyle::Normal {
            &ASCENDANCY_FRAME_SMALL
        } else {
            &ASCENDANCY_FRAME_LARGE
        };
        return art.natural_part(ascendancy_category(art, ascendancy), Some(state.pick(keys)));
    }
    let notable = Some(state.pick(&NOTABLE_FRAME));
    match node.kind {
        NodeStyle::Normal => art.natural_part("frame", Some(state.pick(&SKILL_FRAME))),
        NodeStyle::Keystone => art.natural_part("frame", Some(state.pick(&KEYSTONE_FRAME))),
        // Upstream shows blighted frames on anointed notables.
        _ if input.anointed => art
            .natural_part("frame", Some(state.pick(&BLIGHTED_NOTABLE_FRAME)))
            .or_else(|| art.natural_part("frame", notable)),
        _ => art.natural_part("frame", notable),
    }
}

/// The icon categories of skill nodes: active, then inactive.
const fn icon_categories(kind: NodeStyle) -> (&'static str, &'static str) {
    match kind {
        NodeStyle::Keystone => ("keystoneActive", "keystoneInactive"),
        NodeStyle::Notable => ("notableActive", "notableInactive"),
        _ => ("normalActive", "normalInactive"),
    }
}

fn skill_art<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> NodeArt<'a> {
    let node = input.node;
    let (active, inactive) = icon_categories(node.kind);
    let category = if input.allocated { active } else { inactive };
    NodeArt {
        effect: art.natural_part("tattooActiveEffect", node.active_effect_image.as_deref()),
        icon: art.natural_part(category, node.icon.as_deref()),
        clip_icon: true,
        frame: skill_frame(art, input),
        ..NodeArt::default()
    }
}
