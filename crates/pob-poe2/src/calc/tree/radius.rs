//! Radius jewel effects on allocated passive nodes (`buildModListForNode` in `CalcSetup.lua`).

use std::collections::{BTreeSet, HashSet};

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::ANY_ATTRIBUTE;
use super::geometry::TreeGeometry;
use crate::calc::items::{jewel_lines, jewel_radius_label};

/// Stat that conquered attribute nodes grant (`PassiveSpec.lua:1781`).
const ABYSS_ATTRIBUTE_LINE: &str = "+3 to Tribute";
/// Stat that replaces the stats of a conquered small node (`abyss_small_tribute`).
const ABYSS_SMALL_LINE: &str = "+5 to Tribute";

/// Kind of node that a radius line affects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::calc) enum NodeClass {
    /// Small node that is not an attribute node.
    Small,
    /// Notable node.
    Notable,
    /// Small attribute node.
    Attribute,
}

impl NodeClass {
    fn of(node: &TreeNode) -> Option<Self> {
        match node.kind {
            NodeKind::Notable => Some(Self::Notable),
            NodeKind::Normal if node.stats.iter().any(|s| s.contains(ANY_ATTRIBUTE)) => {
                Some(Self::Attribute)
            }
            NodeKind::Normal => Some(Self::Small),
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
    /// `Passives in radius are Conquered by the Abyssals`.
    Abyss,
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
            return Some(Self::Abyss);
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

/// One jewel in an allocated socket that has a radius.
struct RadiusJewel {
    socket: u32,
    nodes: HashSet<u32>,
    lines: Vec<RadiusLine>,
}

/// What the radius jewels change on one node.
#[derive(Debug, Default, PartialEq)]
pub(super) struct NodeEffects {
    /// Extra stat lines, with the source of each.
    pub(super) lines: Vec<(String, String)>,
    /// Scale of all stats of the node.
    pub(super) scale: f64,
    /// Replacement for the stats of the node. The node's own lines are dropped.
    pub(super) replacement: Option<&'static str>,
}

/// Radius jewels of the allocated sockets.
pub(super) struct RadiusJewels(Vec<RadiusJewel>);

impl RadiusJewels {
    /// Collects the jewels in allocated sockets that have a radius and at least one radius line.
    pub(super) fn collect(
        doc: &BuildDocument,
        spec: &TreeSpec,
        tree: &PassiveTreeData,
        active: &BTreeSet<u32>,
    ) -> Self {
        let mut geometry = None;
        let mut jewels = Vec::new();
        for (&socket, &item_id) in &spec.sockets {
            let Some(raw) = doc.items.iter().find(|i| i.id == item_id) else {
                continue;
            };
            if !active.contains(&socket) {
                continue;
            }
            let lines: Vec<RadiusLine> = jewel_lines(raw)
                .iter()
                .filter_map(|text| RadiusLine::parse(text))
                .collect();
            let Some(label) = jewel_radius_label(raw).filter(|_| !lines.is_empty()) else {
                continue;
            };
            let geometry = geometry.get_or_insert_with(|| TreeGeometry::new(tree));
            jewels.push(RadiusJewel {
                socket,
                nodes: geometry.nodes_in_radius(tree, socket, &label),
                lines,
            });
        }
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
                    RadiusLine::Abyss if node.ascendancy_name.is_none() => {
                        conquer(class, &mut effects, &source);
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

fn conquer(class: NodeClass, effects: &mut NodeEffects, source: &str) {
    match class {
        NodeClass::Attribute => effects
            .lines
            .push((ABYSS_ATTRIBUTE_LINE.to_owned(), source.to_owned())),
        NodeClass::Small => effects.replacement = Some(ABYSS_SMALL_LINE),
        NodeClass::Notable => {}
    }
}
