//! Radius jewel effects on allocated passive nodes (`buildModListForNode` in `CalcSetup.lua`).

use std::collections::{BTreeSet, HashSet};

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::ANY_ATTRIBUTE;
use super::geometry::{TreeGeometry, fixed_radius_index};
use crate::calc::items::{enabled_lines, jewel_radius_label};

/// Stat that conquered attribute nodes grant (`PassiveSpec.lua:1781`).
const ABYSS_ATTRIBUTE_LINE: &str = "+3 to Tribute";
/// Stat that replaces the stats of a conquered small node (`abyss_small_tribute`).
const ABYSS_SMALL_LINE: &str = "+5 to Tribute";
/// Node names that count as attribute nodes for conquest (`PassiveSpec.lua:1478`).
const CONQUEST_ATTRIBUTE_NAMES: [&str; 4] = ["Dexterity", "Intelligence", "Strength", "Attribute"];
/// Stats of `abyss_keystone_1` to `abyss_keystone_5` (`LegionPassives.lua:10279-10438`).
const ABYSS_KEYSTONES: [&[&str]; 5] = [
    &[
        "When taking damage from Hits, 20% of Life Loss is prevented, then 150% of Life Loss prevented this way is Lost over 4 seconds",
    ],
    &[
        "You deal 1% more Damage per 2 total Power of your Undead Minions",
        "Undead Minions have 25% less maximum Life",
    ],
    &[
        "Mana Recovery from Regeneration Overflows maximum Mana",
        "50% less Mana Regeneration Rate",
    ],
    &[
        "Regenerate 1 Life per second per 16 Life spent in the past 4 seconds",
        "20% more Life Cost of Skills",
    ],
    &[
        "Projectiles do one of the following at random:",
        "Fork an additional time",
        "Chain an additional time",
        "Chain from Terrain an additional time",
        "Cannot collide with targets",
    ],
];
/// Stats of `kalguur_keystone_1` to `kalguur_keystone_3` (`LegionPassives.lua:8365-8480`).
const KALGUUR_KEYSTONES: [&[&str]; 3] = [
    &[
        "Gain no inherent bonus from Strength",
        "1% increased Energy Shield per 2 Strength",
    ],
    &[
        "Gain no inherent bonus from Dexterity",
        "1% increased Armour per 2 Dexterity",
    ],
    &[
        "Gain no inherent bonus from Intelligence",
        "1% increased Evasion Rating per 2 Intelligence",
    ],
];
/// Conquerors of the Kalguur, in the order of their ids (`conquerorList` in `ModParser.lua`).
const KALGUUR_CONQUERORS: [&str; 3] = ["vorana", "medved", "olroth"];
/// Conquerors of the abyss and their ids (`conquerorList` in `ModParser.lua`).
const ABYSS_CONQUERORS: [&str; 5] = ["amanamu", "kulemak", "kurgal", "tecrod", "ulaman"];
/// Names of the variable rings, from index 4 of the jewel radii (`ModParser.lua:5603-5620`).
const RING_NAMES: [&str; 8] = [
    "very small",
    "small",
    "medium-small",
    "medium",
    "medium-large",
    "large",
    "very large",
    "massive",
];

/// Kind of node that a radius line affects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::calc) enum NodeClass {
    /// Small node that is not an attribute node.
    Small,
    /// Notable node.
    Notable,
    /// Small attribute node.
    Attribute,
    /// Keystone. Only conquest changes it.
    Keystone,
}

impl NodeClass {
    fn of(node: &TreeNode) -> Option<Self> {
        match node.kind {
            NodeKind::Notable => Some(Self::Notable),
            NodeKind::Normal if node.stats.iter().any(|s| s.contains(ANY_ATTRIBUTE)) => {
                Some(Self::Attribute)
            }
            NodeKind::Normal => Some(Self::Small),
            NodeKind::Keystone => Some(Self::Keystone),
            _ => None,
        }
    }
}

/// A jewel line that acts on the nodes in the radius instead of the character.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::calc) enum RadiusLine {
    /// `<class> Passive Skills in Radius also grant <mod>`.
    Grant(NodeClass, String),
    /// `#% increased Effect of <class> Passive Skills in Radius`.
    Effect(NodeClass, f64),
    /// `Glorifying the defilement of N souls in tribute to <conqueror>`, with the 1-based abyss
    /// conqueror id.
    Conquered(usize),
    /// `Remembrancing N songworthy deeds by the line of <conqueror>`, with the 1-based Kalguur
    /// conqueror id. Only the keystones change (`PassiveSpec.lua:1706-1713`).
    KalguurConquered(usize),
    /// `Upgrades Radius to Medium/Large/Very Large`, with the index of the radius.
    UpgradeRadius(usize),
    /// `Only affects Passives in <name> Ring`, with the index of the radius.
    Ring(usize),
    /// `Passives in radius are Conquered by the Abyssals`. It has no effect of its own.
    AbyssMarker,
}

impl RadiusLine {
    /// Reads a jewel line. Returns `None` for lines that act on the character.
    pub(in crate::calc) fn parse(text: &str) -> Option<Self> {
        let lower = text.trim().to_lowercase();
        let class = |name: &str| match name {
            "small" => Some(NodeClass::Small),
            "notable" => Some(NodeClass::Notable),
            "attribute" => Some(NodeClass::Attribute),
            _ => None,
        };
        if lower == "passives in radius are conquered by the abyssals" {
            return Some(Self::AbyssMarker);
        }
        if let Some(name) = lower.strip_prefix("upgrades radius to ") {
            let index = match name {
                "medium" => 1,
                "large" => 2,
                "very large" => 3,
                _ => return None,
            };
            return Some(Self::UpgradeRadius(index));
        }
        let ring = lower.strip_prefix("only ").unwrap_or(&lower);
        if let Some(name) = ring
            .strip_prefix("affects passives in ")
            .and_then(|rest| rest.strip_suffix(" ring"))
        {
            return RING_NAMES
                .iter()
                .position(|&n| n == name)
                .map(|i| Self::Ring(i + 4));
        }
        if let Some((_, name)) = lower.split_once(" songworthy deeds by the line of ") {
            let id = KALGUUR_CONQUERORS.iter().position(|&n| n == name)?;
            return Some(Self::KalguurConquered(id + 1));
        }
        if let Some((_, name)) = lower.split_once(" souls in tribute to ") {
            let id = ABYSS_CONQUERORS.iter().position(|&n| n == name)?;
            return Some(Self::Conquered(id + 1));
        }
        if let Some((name, rest)) = lower.split_once(" passive skills in radius also grant ") {
            return Some(Self::Grant(class(name)?, rest.to_owned()));
        }
        if let Some(rest) = lower.strip_prefix("conquered ") {
            let (name, rest) = rest.split_once(" passive skills also grant ")?;
            return Some(Self::Grant(class(name)?, rest.to_owned()));
        }
        let (percent, rest) = lower.split_once("% increased effect of ")?;
        let name = rest.strip_suffix(" passive skills in radius")?;
        Some(Self::Effect(class(name)?, percent.parse().ok()?))
    }
}

/// Index of the radius of a jewel. A radius upgrade wins. A `Variable` jewel takes its ring from
/// its lines (`Item.lua:832`, `Item.lua:1820-1825`).
fn radius_index(label: &str, lines: &[RadiusLine]) -> Option<usize> {
    let upgrade = lines.iter().rev().find_map(|line| match line {
        RadiusLine::UpgradeRadius(index) => Some(*index),
        _ => None,
    });
    let ring = || {
        lines.iter().rev().find_map(|line| match line {
            RadiusLine::Ring(index) => Some(*index),
            _ => None,
        })
    };
    upgrade.or_else(|| {
        if label == "Variable" {
            ring()
        } else {
            fixed_radius_index(label)
        }
    })
}

/// One jewel in an active socket that has a radius.
pub(super) struct RadiusJewel {
    pub(super) socket: u32,
    pub(super) item_id: u32,
    /// Index of the radius, see [`super::geometry::ring`].
    pub(super) radius: usize,
    pub(super) nodes: HashSet<u32>,
    lines: Vec<RadiusLine>,
}

/// Returns the jewels in active, positioned sockets that have a radius, in socket order.
pub(super) fn socketed_radii(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    active: &BTreeSet<u32>,
) -> Vec<RadiusJewel> {
    let mut geometry = None;
    let mut jewels = Vec::new();
    for (&socket, &item_id) in &spec.sockets {
        let Some(raw) = doc.items.iter().find(|i| i.id == item_id) else {
            continue;
        };
        if !active.contains(&socket) {
            continue;
        }
        let lines: Vec<RadiusLine> = enabled_lines(raw)
            .iter()
            .filter_map(|text| RadiusLine::parse(text))
            .collect();
        let Some(radius) = jewel_radius_label(raw).and_then(|label| radius_index(&label, &lines))
        else {
            continue;
        };
        let geometry = geometry.get_or_insert_with(|| TreeGeometry::new(tree));
        // A socket without a position has no radius.
        if !geometry.has_position(socket) {
            continue;
        }
        jewels.push(RadiusJewel {
            socket,
            item_id,
            radius,
            nodes: geometry.nodes_in_radius(tree, socket, radius),
            lines,
        });
    }
    jewels
}

/// What the radius jewels change on one node.
#[derive(Debug, Default, PartialEq)]
pub(super) struct NodeEffects {
    /// Extra stat lines, with the source of each.
    pub(super) lines: Vec<(String, String)>,
    /// Scale of all stats of the node.
    pub(super) scale: f64,
    /// Replacement for the stats of the node. The node's own lines are dropped.
    pub(super) replacement: Option<&'static [&'static str]>,
}

/// Radius jewels of the allocated sockets.
pub(super) struct RadiusJewels(Vec<RadiusJewel>);

impl RadiusJewels {
    /// Collects the jewels in active sockets that have a radius and at least one radius line.
    pub(super) fn collect(
        doc: &BuildDocument,
        spec: &TreeSpec,
        tree: &PassiveTreeData,
        active: &BTreeSet<u32>,
    ) -> Self {
        let mut jewels = socketed_radii(doc, spec, tree, active);
        jewels.retain(|jewel| !jewel.lines.is_empty());
        Self(jewels)
    }

    /// Returns the effects of all jewels that have `node` in their radius. `small_percent` is the
    /// tree-wide `SmallPassiveSkillEffect` of the allocated nodes.
    pub(super) fn effects_for(&self, node: &TreeNode, small_percent: f64) -> NodeEffects {
        let mut effects = NodeEffects {
            scale: 1.0,
            ..NodeEffects::default()
        };
        let Some(class) = NodeClass::of(node) else {
            return effects;
        };
        let mut percent = 0.0;
        for jewel in self.0.iter().filter(|j| j.nodes.contains(&node.id)) {
            let source = format!("Tree:{}", jewel.socket);
            for line in &jewel.lines {
                match line {
                    RadiusLine::Grant(c, text) if *c == class => {
                        effects.lines.push((text.clone(), source.clone()));
                    }
                    // The last jewel wins, as in upstream.
                    RadiusLine::Effect(c, value) if *c == class => percent = *value,
                    RadiusLine::Conquered(id) if node.ascendancy_name.is_none() => {
                        conquer(node, class, *id, &mut effects, &source);
                    }
                    RadiusLine::KalguurConquered(id)
                        if class == NodeClass::Keystone && node.ascendancy_name.is_none() =>
                    {
                        effects.replacement = KALGUUR_KEYSTONES.get(id - 1).copied();
                    }
                    _ => {}
                }
            }
        }
        if class == NodeClass::Small {
            percent += small_percent;
        }
        if percent > 0.0 && node.ascendancy_name.is_none() {
            effects.scale = 1.0 + percent / 100.0;
        }
        effects
    }
}

/// Changes a node that an abyss jewel conquers (`PassiveSpec.lua:1733-1782`).
fn conquer(node: &TreeNode, class: NodeClass, id: usize, effects: &mut NodeEffects, source: &str) {
    match class {
        NodeClass::Keystone => {
            effects.replacement = ABYSS_KEYSTONES.get(id - 1).copied();
        }
        NodeClass::Notable => {}
        NodeClass::Small | NodeClass::Attribute
            if CONQUEST_ATTRIBUTE_NAMES.contains(&node.name.as_str()) =>
        {
            effects
                .lines
                .push((ABYSS_ATTRIBUTE_LINE.to_owned(), source.to_owned()));
        }
        NodeClass::Small | NodeClass::Attribute => {
            effects.replacement = Some(&[ABYSS_SMALL_LINE]);
        }
    }
}
