//! The passives that one timeless jewel in a socket conquers (`PassiveSpec.lua`,
//! `BuildAllDependsAndPaths`).

use std::collections::{BTreeMap, HashSet};

use pob_core::Game;
use pob_core::build_xml::TreeSpec;
use pob_data_gen::default_tree_version;
use pob_data_gen::game_data::{GameDataBundle, LegionNodeDef, TimelessConquerorDef};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::kinds::{ABYSS, TimelessJewelKind, kind_of};
use super::rolls::{break_value, conquer_notable, place_overrides};
use crate::calc::tree::choices::attribute_option;
use crate::calc::tree::radius::{RadiusJewel, RadiusLine};

/// Stat that conquered attribute passives gain.
const ABYSS_ATTRIBUTE_LINE: &str = "+3 to Tribute";
/// Legion passive that replaces the other conquered small passives.
const ABYSS_SMALL_PASSIVE: &str = "abyss_small_tribute";
/// Passive names that count as attribute passives.
const ATTRIBUTE_NAMES: [&str; 4] = ["Dexterity", "Intelligence", "Strength", "Attribute"];

/// How a conquest changes a passive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::calc::tree) enum Conquered<'a> {
    /// The passive takes the stats of a Legion passive.
    Replace(&'a LegionNodeDef),
    /// The passive keeps its stats and gains a line.
    Add(&'static str),
}

/// The rolls of the jewels of one kind in one socket.
pub(super) struct SocketRolls<'a> {
    kind: &'static TimelessJewelKind,
    slot: u32,
    pool: Vec<(u32, &'a LegionNodeDef)>,
}

impl<'a> SocketRolls<'a> {
    /// `None` for a socket that the client does not number, and for a tree of an earlier patch: the
    /// inputs of the rolls are those of the current tree, and upstream has no rolls for others.
    pub(super) fn new(
        kind: &'static TimelessJewelKind,
        socket: u32,
        (tree, data): (&PassiveTreeData, &'a GameDataBundle),
    ) -> Option<Self> {
        if tree.tree_version != default_tree_version(Game::Poe2) {
            return None;
        }
        Some(Self {
            kind,
            slot: data.legion.conquest.slot_index(socket)?,
            pool: kind.pool(data),
        })
    }

    fn break_value(&self, seed: u32) -> i16 {
        break_value(seed, self.kind.id, self.slot)
    }

    /// What `seed` gives to each notable, in the order of `notables`. A seed that no item has
    /// gives nothing.
    pub(super) fn conquer(
        &self,
        seed: u32,
        notables: impl IntoIterator<Item = u32>,
    ) -> Vec<(u32, &'a LegionNodeDef)> {
        let (min, max) = self.kind.seeds;
        if !(min..=max).contains(&seed) {
            return Vec::new();
        }
        let break_value = self.break_value(seed);
        notables
            .into_iter()
            .filter_map(|id| Some((id, conquer_notable(id, break_value, &self.pool)?)))
            .collect()
    }
}

/// The passives that the timeless jewel of a socket conquers.
pub(in crate::calc::tree) struct Conquest<'a> {
    pub(in crate::calc::tree) socket: u32,
    nodes: HashSet<u32>,
    /// The attribute passives in the radius. One that grants a Pathfinder option of Traveller's
    /// Wisdom has the name of the option, so it does not count.
    attributes: HashSet<u32>,
    conqueror: &'static TimelessConquerorDef,
    /// What each notable in the radius becomes.
    notables: BTreeMap<u32, &'a LegionNodeDef>,
}

impl<'a> Conquest<'a> {
    /// The conquest of `jewel`, or `None` when it names no conqueror.
    pub(in crate::calc::tree) fn new(
        jewel: &RadiusJewel,
        spec: &TreeSpec,
        (tree, data): (&PassiveTreeData, &'a GameDataBundle),
    ) -> Option<Self> {
        let (conqueror, seed) = jewel.lines.iter().find_map(|line| match line {
            RadiusLine::Conquered(conqueror, seed) => Some((*conqueror, *seed)),
            _ => None,
        })?;
        let rolls =
            kind_of(conqueror).and_then(|kind| SocketRolls::new(kind, jewel.socket, (tree, data)));
        let mut notables = BTreeMap::new();
        if let (Some(rolls), Some(seed)) = (rolls, seed) {
            let in_radius = jewel.nodes.iter().copied();
            let conquerable = in_radius.filter(|&id| tree.node(id).is_some_and(is_notable));
            notables.extend(rolls.conquer(seed, conquerable));
            notables.extend(placed_overrides(&rolls, seed, jewel, data));
        }
        let is_attribute = |node: &TreeNode| {
            let option = attribute_option(spec, tree, node);
            let name = option.map_or(node.name.as_str(), |option| &option.name);
            ATTRIBUTE_NAMES.contains(&name)
        };
        let in_radius = jewel.nodes.iter().copied();
        Some(Self {
            socket: jewel.socket,
            nodes: jewel.nodes.clone(),
            attributes: in_radius
                .filter(|&id| tree.node(id).is_some_and(is_attribute))
                .collect(),
            conqueror,
            notables,
        })
    }

    pub(in crate::calc::tree) fn nodes(&self) -> impl Iterator<Item = u32> {
        self.nodes.iter().copied()
    }

    /// Whether the passive is in the radius of the jewel.
    pub(in crate::calc::tree) fn contains(&self, node: u32) -> bool {
        self.nodes.contains(&node)
    }

    /// How the jewel changes `node`. Ascendancy passives, sockets, and class starts never change.
    /// Only the Abyss changes the small passives.
    pub(in crate::calc::tree) fn change<'c>(
        &'c self,
        node: &TreeNode,
        data: &'c GameDataBundle,
    ) -> Option<Conquered<'c>> {
        if !self.contains(node.id) || node.ascendancy_name.is_some() {
            return None;
        }
        let (index, version) = self.conqueror.keystone;
        match node.kind {
            NodeKind::Notable => self.notables.get(&node.id).copied().map(Conquered::Replace),
            NodeKind::Keystone => data
                .timeless_keystone(self.conqueror.jewel_type, index, version)
                .map(Conquered::Replace),
            NodeKind::Normal if self.conqueror.jewel_type == ABYSS => {
                if self.attributes.contains(&node.id) {
                    Some(Conquered::Add(ABYSS_ATTRIBUTE_LINE))
                } else {
                    data.legion
                        .node_by_id(ABYSS_SMALL_PASSIVE)
                        .map(Conquered::Replace)
                }
            }
            _ => None,
        }
    }
}

/// A notable that a timeless jewel can conquer.
pub(super) fn is_notable(node: &TreeNode) -> bool {
    node.kind == NodeKind::Notable && node.ascendancy_name.is_none()
}

/// The notables of the `One Conquered Notable Passive Skill becomes <name>` lines of `jewel`, by
/// the passive that each one lands on.
fn placed_overrides<'a>(
    rolls: &SocketRolls<'_>,
    seed: u32,
    jewel: &RadiusJewel,
    data: &'a GameDataBundle,
) -> Vec<(u32, &'a LegionNodeDef)> {
    let conquest = &data.legion.conquest;
    let (hashes, passives): (Vec<_>, Vec<_>) = jewel
        .lines
        .iter()
        .filter_map(|line| match line {
            RadiusLine::NotableBecomes(name) => conquest.override_by_name(name),
            _ => None,
        })
        .map(|notable| (notable.hash, &notable.passive))
        .unzip();
    if hashes.is_empty() {
        return Vec::new();
    }
    place_overrides(
        (&jewel.override_candidates, &conquest.override_inputs),
        (jewel.socket, rolls.kind.id),
        &hashes,
        rolls.break_value(seed),
    )
    .into_iter()
    .filter_map(|(node, index)| Some((node, *passives.get(index)?)))
    .collect()
}
