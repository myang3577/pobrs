//! Passive tree annotations that items and jewels add to the tree view of both games.

use crate::mod_db::{Mod, ModType};

/// A notable or keystone that an item allocates by name (`Allocates <name>`): a `PoE` 1 anoint,
/// Forbidden Flame and Flesh pair, or a `PoE` 2 instilled amulet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnointedNode {
    /// Id of the allocated node.
    pub node_id: u32,
    /// Name of the allocated node.
    pub name: String,
    /// Name of the item that allocates the node.
    pub source: String,
}

/// A passive node that a timeless jewel in range changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessNodeAnnotation {
    /// Id of the changed node.
    pub node_id: u32,
    /// Name of the node in the tree data.
    pub original_name: String,
    /// Name of the node after the change. Equal to `original_name` when stats are only added.
    pub display_name: String,
    /// Stat lines that replace or add to the stats of the node.
    pub stats: Vec<String>,
    /// True when `stats` replace the stats of the node, false when they add to them.
    pub replaced: bool,
    /// Name of the timeless jewel.
    pub jewel_name: String,
}

/// The radius of a jewel in an allocated tree socket.
#[derive(Debug, Clone, PartialEq)]
pub struct JewelRadiusHighlight {
    /// Node id of the jewel socket.
    pub socket_id: u32,
    /// Name of the jewel.
    pub item_name: String,
    /// Inner distance of the radius ring from the socket, in tree units.
    pub inner_radius: f64,
    /// Outer distance of the radius ring from the socket, in tree units.
    pub outer_radius: f64,
    /// Whether the radius is an increased radius (`PoE` 2 upgraded Time-Lost jewels). The radius
    /// preview of the socket then shows the increased radii.
    pub increased: bool,
    /// Ids of the nodes inside the ring, in ascending order.
    pub affected_nodes: Vec<u32>,
}

/// The shortest allocated path from a `PoE` 1 jewel socket to the class start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassStartPath {
    /// Node id of the jewel socket.
    pub socket_id: u32,
    /// Count of the allocated passives between the socket and the class start.
    pub distance: u32,
    /// Whether the jewel in the socket scales with the distance (Split Personality).
    pub scales_jewel: bool,
    /// Ids of the nodes of the path, with the socket and the class start.
    pub nodes: Vec<u32>,
}

/// The nodes that a jewel in an allocated socket lets the spec allocate without a path to them:
/// Intuitive Leap, Thread of Hope, and Impossible Escape (`PoE` 2 From Nothing), or that the
/// `PoE` 2 ascendancy node Entwined Realities lets it allocate near an allocated keystone
/// (`node.intuitiveLeapLikesAffecting`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnconnectedNodes {
    /// Ids of the allocated nodes that hold the nodes while they all stay: the jewel socket, or the
    /// keystone and the ascendancy node.
    pub holders: Vec<u32>,
    /// Ids of the nodes, in ascending order.
    pub node_ids: Vec<u32>,
}

/// All annotations of the active passive tree of a build.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PassiveTreeAnnotations {
    /// Nodes that items allocate by name.
    pub anointed_nodes: Vec<AnointedNode>,
    /// Nodes that timeless jewels change.
    pub timeless_nodes: Vec<TimelessNodeAnnotation>,
    /// Radii of the jewels in allocated sockets.
    pub jewel_radii: Vec<JewelRadiusHighlight>,
    /// Paths from the allocated sockets to the class start. `PoE` 1 only.
    pub class_start_paths: Vec<ClassStartPath>,
    /// Tree sockets that can support threshold jewels, in socket id order.
    pub threshold_sockets: Vec<ThresholdSocket>,
    /// Nodes that jewels let the spec allocate without a path, by socket in socket id order.
    pub unconnected_nodes: Vec<UnconnectedNodes>,
    /// Attributes that the radius jewels in tree sockets count, in socket id order.
    pub radius_attributes: Vec<RadiusAttributes>,
}

/// The attributes that a jewel in a tree socket counts in its radius (`jewelRadiusData`), for the
/// `Attributes in Radius:` line of its card.
#[derive(Debug, Clone, PartialEq)]
pub struct RadiusAttributes {
    /// Node id of the jewel socket.
    pub socket_id: u32,
    /// `[Str, Dex, Int]` in the radius. `None` for an attribute that the jewel does not count.
    pub values: [Option<f64>; 3],
}

/// An attribute of a threshold jewel that a socket can support.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThresholdAttribute {
    /// Strength (`Str`).
    Strength,
    /// Dexterity (`Dex`).
    Dexterity,
    /// Intelligence (`Int`).
    Intelligence,
}

impl ThresholdAttribute {
    /// The attributes in upstream order, with the name of their modifier.
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Strength, "Str"),
        (Self::Dexterity, "Dex"),
        (Self::Intelligence, "Int"),
    ];
}

/// A jewel socket and the threshold jewel attributes that the nodes in its medium radius support.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThresholdSocket {
    /// Node id of the jewel socket.
    pub socket_id: u32,
    /// Supported attributes, in upstream order. Never empty.
    pub attributes: Vec<ThresholdAttribute>,
}

/// A skill that a passive node grants, for the skill tooltip next to the node tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeGrantedSkill {
    /// Id of the granted effect.
    pub skill_id: String,
    /// Skill level.
    pub level: u32,
}

/// The threshold jewel sockets of `(socket, mods)` pairs, where `mods` are the final modifiers of
/// the nodes in the medium radius of the socket (`node.finalModList`): each attribute whose
/// unconditional `BASE` total is at least 40 (`PassiveTreeView.lua` `AddNodeName`). Sockets that
/// support none are left out.
#[must_use]
pub fn threshold_sockets(
    sockets: impl IntoIterator<Item = (u32, Vec<Mod>)>,
) -> Vec<ThresholdSocket> {
    let mut sockets: Vec<ThresholdSocket> = sockets
        .into_iter()
        .map(|(socket_id, mods)| ThresholdSocket {
            socket_id,
            attributes: threshold_attributes_of(&mods),
        })
        .filter(|socket| !socket.attributes.is_empty())
        .collect();
    sockets.sort_by_key(|socket| socket.socket_id);
    sockets
}

/// The unconditional `BASE` total of the attribute `name` of `mods` (`Sum("BASE", nil, name)`).
#[must_use]
pub fn attribute_total(mods: &[Mod], name: &str) -> f64 {
    mods.iter()
        .filter(|m| m.name == name && m.mod_type == ModType::Base && m.tags.is_empty())
        .filter_map(|m| m.value.as_number())
        .sum()
}

fn threshold_attributes_of(mods: &[Mod]) -> Vec<ThresholdAttribute> {
    const THRESHOLD: f64 = 40.0;
    ThresholdAttribute::ALL
        .iter()
        .filter(|(_, name)| attribute_total(mods, name) >= THRESHOLD)
        .map(|&(attribute, _)| attribute)
        .collect()
}
