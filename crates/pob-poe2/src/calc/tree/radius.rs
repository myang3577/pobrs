//! Radius jewel effects on allocated passive nodes (`buildModListForNode` in `CalcSetup.lua`).

use std::collections::{BTreeSet, HashSet};

use pob_core::build_xml::{BuildDocument, RawItem, TreeSpec};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::ANY_ATTRIBUTE;
use super::geometry::{TreeGeometry, fixed_radius_index, resolve_time_lost_radius_index};
use super::timeless::{Conquered, Conqueror, conquered};
use crate::calc::items::{enabled_lines, find_base, jewel_radius_label};
use crate::item::{Item, Rarity};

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
    /// `Grants all bonuses of Unallocated Small Passive Skills in Radius`.
    GrantUnallocated,
    /// `#% increased Effect of <class> Passive Skills in Radius`.
    Effect(NodeClass, f64),
    /// `Glorifying the defilement of N souls in tribute to <conqueror>` (Abyss) or
    /// `Remembrancing N songworthy deeds by the line of <conqueror>` (Kalguur).
    Conquered(Conqueror),
    /// `Upgrades Radius to Medium/Large/Very Large`, with the index of the radius.
    UpgradeRadius(usize),
    /// `Only affects Passives in <name> Ring`, with the index of the radius.
    Ring(usize),
    /// `Passives in radius are Conquered by ...` or `Historic`. Has no effect of its own.
    TimelessMarker,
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
        if lower == "grants all bonuses of unallocated small passive skills in radius" {
            return Some(Self::GrantUnallocated);
        }
        if lower == "historic" || lower.starts_with("passives in radius are conquered by the ") {
            return Some(Self::TimelessMarker);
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
        if let Some(conqueror) = Conqueror::parse(&lower) {
            return Some(Self::Conquered(conqueror));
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

    /// Returns the conqueror of a timeless jewel line.
    pub(super) fn conqueror(&self) -> Option<Conqueror> {
        match self {
            Self::Conquered(conqueror) => Some(*conqueror),
            _ => None,
        }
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
    pub(super) lines: Vec<RadiusLine>,
}

fn is_non_unique_time_lost_jewel(raw: &RawItem, data: &GameDataBundle) -> bool {
    let item = Item::from_raw_item(raw);
    if matches!(item.rarity, Rarity::Unique | Rarity::Relic) {
        return false;
    }
    find_base(data, &item).is_some_and(|base| base.sub_type.as_deref() == Some("Radius"))
}

/// Returns the jewels in active, positioned sockets that have a radius, in socket order.
pub(super) fn socketed_radii(
    doc: &BuildDocument,
    spec: &TreeSpec,
    (tree, data): (&PassiveTreeData, &GameDataBundle),
    active: &BTreeSet<u32>,
    time_lost_radius_inc: f64,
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
        let lines: Vec<RadiusLine> = enabled_lines(raw, data)
            .iter()
            .filter_map(|text| RadiusLine::parse(text))
            .collect();
        let Some(mut radius) =
            jewel_radius_label(raw).and_then(|label| radius_index(&label, &lines))
        else {
            continue;
        };
        if time_lost_radius_inc > 0.0 && is_non_unique_time_lost_jewel(raw, data) {
            radius = resolve_time_lost_radius_index(radius, time_lost_radius_inc);
        }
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
    pub(super) replacement: Option<Vec<String>>,
}

/// Radius jewels of the allocated sockets.
pub(super) struct RadiusJewels(Vec<RadiusJewel>);

impl RadiusJewels {
    /// Collects the jewels in active sockets that have a radius and at least one radius line.
    pub(super) fn collect(
        doc: &BuildDocument,
        spec: &TreeSpec,
        (tree, data): (&PassiveTreeData, &GameDataBundle),
        active: &BTreeSet<u32>,
        time_lost_radius_inc: f64,
    ) -> Self {
        let mut jewels = socketed_radii(doc, spec, (tree, data), active, time_lost_radius_inc);
        jewels.retain(|jewel| !jewel.lines.is_empty());
        Self(jewels)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &RadiusJewel> {
        self.0.iter()
    }

    /// Small nodes in the radius of the jewels that grant the bonuses of unallocated nodes. Each
    /// jewel grants the bonuses of its nodes.
    pub(super) fn granted_nodes<'a>(
        &self,
        tree: &'a PassiveTreeData,
        allocated: &BTreeSet<u32>,
    ) -> Vec<&'a TreeNode> {
        self.0
            .iter()
            .filter(|jewel| jewel.lines.contains(&RadiusLine::GrantUnallocated))
            .flat_map(|jewel| {
                tree.nodes.iter().filter(|node| {
                    node.kind == NodeKind::Normal
                        && jewel.nodes.contains(&node.id)
                        && !allocated.contains(&node.id)
                })
            })
            .collect()
    }

    /// Returns the effects of all jewels that have `node` in their radius. `small_percent` is the
    /// tree-wide `SmallPassiveSkillEffect` of the allocated nodes.
    pub(super) fn effects_for(
        &self,
        node: &TreeNode,
        small_percent: f64,
        data: &GameDataBundle,
    ) -> NodeEffects {
        let mut effects = NodeEffects {
            scale: 1.0,
            ..NodeEffects::default()
        };
        let Some(class) = NodeClass::of(node) else {
            return effects;
        };
        let mut percent = 0.0;
        let mut conquest = None;
        for jewel in self.0.iter().filter(|j| j.nodes.contains(&node.id)) {
            let source = format!("Tree:{}", jewel.socket);
            for line in &jewel.lines {
                match line {
                    RadiusLine::Grant(c, text) if *c == class => {
                        effects.lines.push((text.clone(), source.clone()));
                    }
                    // The last jewel wins, as in upstream.
                    RadiusLine::Effect(c, value) if *c == class => percent = *value,
                    RadiusLine::Conquered(conqueror) => {
                        conquest = Some((*conqueror, source.clone()));
                    }
                    _ => {}
                }
            }
        }
        if let Some((conqueror, source)) = conquest {
            match conquered(conqueror, node, data) {
                Some(Conquered::Replace(def)) => {
                    effects.replacement = Some(def.stat_lines.clone());
                }
                Some(Conquered::Add(line)) => {
                    effects.lines.push((line.to_owned(), source));
                }
                None => {}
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
