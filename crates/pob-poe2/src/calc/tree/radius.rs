//! Radius jewel effects on allocated passive nodes (`buildModListForNode` in `CalcSetup.lua`).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem, TreeSpec};
use pob_core::item::timeless_seed;
use pob_data_gen::game_data::{GameDataBundle, TimelessConquerorDef};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::ANY_ATTRIBUTE;
use super::geometry::{TreeGeometry, is_sinister_socket, resolve_time_lost_radius_index};
use super::timeless::{Conquered, Conquest, timeless_conqueror};
use crate::calc::items::{enabled_lines, find_base, jewel_radius_label};
use crate::item::{Item, Rarity};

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
    /// `#% increased/reduced Effect of <class> Passive Skills in Radius`.
    Effect(NodeClass, f64),
    /// `Glorifying the defilement of N souls in tribute to <conqueror>` (Abyss) or
    /// `Remembrancing N songworthy deeds by the line of <conqueror>` (Kalguur), with the seed when
    /// it is not a range.
    Conquered(&'static TimelessConquerorDef, Option<u32>),
    /// `One Conquered Notable Passive Skill becomes <name>`, with the lowercase name.
    NotableBecomes(String),
    /// `Upgrades Radius to <size>`, with the lowercase size.
    UpgradeRadius(String),
    /// `Only affects Passives in <size> Ring`, with the lowercase size.
    Ring(String),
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
        if let Some(size) = lower.strip_prefix("upgrades radius to ") {
            return Some(Self::UpgradeRadius(size.to_owned()));
        }
        let ring = lower.strip_prefix("only ").unwrap_or(&lower);
        if let Some(size) = ring
            .strip_prefix("affects passives in ")
            .and_then(|rest| rest.strip_suffix(" ring"))
        {
            return Some(Self::Ring(size.to_owned()));
        }
        if let Some(conqueror) = timeless_conqueror(&lower) {
            let seed = timeless_seed(Game::Poe2, &lower).map(|(seed, _)| seed);
            return Some(Self::Conquered(conqueror, seed));
        }
        if let Some(name) = lower.strip_prefix("one conquered notable passive skill becomes ") {
            return Some(Self::NotableBecomes(name.to_owned()));
        }
        if let Some((name, rest)) = lower.split_once(" passive skills in radius also grant ") {
            return Some(Self::Grant(class(name)?, rest.to_owned()));
        }
        if let Some(rest) = lower.strip_prefix("conquered ") {
            let (name, rest) = rest.split_once(" passive skills also grant ")?;
            return Some(Self::Grant(class(name)?, rest.to_owned()));
        }
        Self::parse_effect(&lower)
    }

    fn parse_effect(lower: &str) -> Option<Self> {
        let (percent, rest, sign) = if let Some((p, r)) = lower.split_once("% increased effect of ")
        {
            (p, r, 1.0)
        } else {
            let (p, r) = lower.split_once("% reduced effect of ")?;
            (p, r, -1.0)
        };
        if percent.is_empty() || !percent.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let class = match rest.strip_suffix(" passive skills in radius")? {
            "small" => NodeClass::Small,
            "notable" => NodeClass::Notable,
            "attribute" => NodeClass::Attribute,
            _ => return None,
        };
        if sign < 0.0 && class != NodeClass::Small {
            return None;
        }
        Some(Self::Effect(class, sign * percent.parse::<f64>().ok()?))
    }
}

/// Index in `data.jewel_radii` of the radius of a jewel. A radius upgrade wins. A `Variable`
/// jewel takes its ring from its lines (`Item.lua:832`, `Item.lua:1820-1825`).
fn radius_index(data: &GameDataBundle, label: &str, lines: &[RadiusLine]) -> Option<usize> {
    let upgrade = lines.iter().rev().find_map(|line| match line {
        RadiusLine::UpgradeRadius(size) => data.jewel_disc_index(size),
        _ => None,
    });
    let ring = || {
        lines.iter().rev().find_map(|line| match line {
            RadiusLine::Ring(size) => data.jewel_ring_index(size),
            _ => None,
        })
    };
    upgrade.or_else(|| {
        if label == "Variable" {
            ring()
        } else {
            data.jewel_disc_index(label)
        }
    })
}

/// Index in `data.jewel_radii` of the radius of the jewel `raw` with the radius lines `lines`
/// (`item.jewelRadiusIndex`), or `None` when it has no radius.
pub(super) fn item_radius(
    data: &GameDataBundle,
    raw: &RawItem,
    lines: &[RadiusLine],
) -> Option<usize> {
    jewel_radius_label(raw).and_then(|label| radius_index(data, &label, lines))
}

/// One jewel in an active socket that has a radius.
pub(super) struct RadiusJewel {
    pub(super) socket: u32,
    pub(super) item_id: u32,
    /// Index of the radius, see [`super::geometry::ring`].
    pub(super) radius: usize,
    pub(super) nodes: HashSet<u32>,
    /// The passives that a [`RadiusLine::NotableBecomes`] line can land on, in the order of the
    /// client.
    pub(super) override_candidates: Vec<u32>,
    pub(super) lines: Vec<RadiusLine>,
}

fn is_non_unique_time_lost_jewel(
    raw: &RawItem,
    data: &GameDataBundle,
    parser: &crate::mod_parser::ModParser,
) -> bool {
    let item = Item::from_raw_item(raw, Some(data), parser);
    if matches!(item.rarity, Rarity::Unique | Rarity::Relic) {
        return false;
    }
    find_base(data, &item).is_some_and(|base| base.sub_type.as_deref() == Some("Radius"))
}

/// The jewels of the `active` sockets of `spec`, in socket order.
pub(super) fn active_jewels<'a>(
    doc: &'a BuildDocument,
    spec: &'a TreeSpec,
    active: &'a BTreeSet<u32>,
) -> impl Iterator<Item = (u32, &'a RawItem)> {
    spec.sockets
        .iter()
        .filter(|(socket, _)| active.contains(socket))
        .filter_map(|(&socket, &item_id)| {
            Some((socket, doc.items.iter().find(|item| item.id == item_id)?))
        })
}

/// Returns the jewels in active, positioned sockets that have a radius, in socket order.
pub(super) fn socketed_radii(
    doc: &BuildDocument,
    spec: &TreeSpec,
    (tree, data, parser): (
        &PassiveTreeData,
        &GameDataBundle,
        &crate::mod_parser::ModParser,
    ),
    active: &BTreeSet<u32>,
    time_lost_radius_inc: f64,
) -> Vec<RadiusJewel> {
    let mut geometry = None;
    active_jewels(doc, spec, active)
        .filter_map(|(socket, raw)| {
            radius_jewel(
                socket,
                raw,
                (tree, data, parser),
                &mut geometry,
                time_lost_radius_inc,
            )
        })
        .collect()
}

/// The radius of the jewel `raw` in `socket`, or `None` when it has no radius or the socket has
/// no position.
fn radius_jewel(
    socket: u32,
    raw: &RawItem,
    (tree, data, parser): (
        &PassiveTreeData,
        &GameDataBundle,
        &crate::mod_parser::ModParser,
    ),
    geometry: &mut Option<TreeGeometry>,
    time_lost_radius_inc: f64,
) -> Option<RadiusJewel> {
    let lines: Vec<RadiusLine> = enabled_lines(raw, data, parser)
        .iter()
        .filter_map(|text| RadiusLine::parse(text))
        .collect();
    let mut radius = item_radius(data, raw, &lines)?;
    if time_lost_radius_inc > 0.0 && is_non_unique_time_lost_jewel(raw, data, parser) {
        radius = resolve_time_lost_radius_index(data, radius, time_lost_radius_inc);
    }
    let geometry = geometry.get_or_insert_with(|| TreeGeometry::new(tree));
    let sinister = tree.node(socket).is_some_and(is_sinister_socket);
    // A socket without a position has no radius.
    if sinister || !geometry.has_position(socket) {
        return None;
    }
    let nodes = geometry.nodes_in_radius(tree, data, socket, radius);
    let is_override = |line: &RadiusLine| matches!(line, RadiusLine::NotableBecomes(_));
    let override_candidates = if lines.iter().any(is_override) {
        let inputs = &data.legion.conquest.override_inputs;
        let candidates = nodes.iter().copied().filter(|id| inputs.contains_key(id));
        geometry.client_order(tree, socket, candidates.collect())
    } else {
        Vec::new()
    };
    Some(RadiusJewel {
        socket,
        item_id: raw.id,
        radius,
        nodes,
        override_candidates,
        lines,
    })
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
pub(super) struct RadiusJewels<'a> {
    /// The jewels of the items, with at least one radius line.
    jewels: Vec<RadiusJewel>,
    /// The conquests of the timeless jewels of the passive tree, in socket order.
    conquests: Vec<Conquest<'a>>,
}

impl<'a> RadiusJewels<'a> {
    /// Collects the item effects and the passive spec's conquests. During a comparison
    /// `original` has the spec's own radius jewels, with its original allocation and limits.
    pub(super) fn collect(
        doc: &BuildDocument,
        spec: &TreeSpec,
        (tree, data, parser): (
            &PassiveTreeData,
            &'a GameDataBundle,
            &crate::mod_parser::ModParser,
        ),
        (active, original): (&BTreeSet<u32>, Option<Vec<RadiusJewel>>),
        time_lost_radius_inc: f64,
    ) -> Self {
        let mut jewels = socketed_radii(
            doc,
            spec,
            (tree, data, parser),
            active,
            time_lost_radius_inc,
        );
        let conquests = original
            .as_ref()
            .unwrap_or(&jewels)
            .iter()
            .filter_map(|jewel| Conquest::new(jewel, spec, (tree, data)))
            .collect();
        jewels.retain(|jewel| !jewel.lines.is_empty());
        Self { jewels, conquests }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &RadiusJewel> {
        self.jewels.iter()
    }

    /// Small nodes in the radius of the jewels that grant the bonuses of unallocated nodes. Each
    /// jewel grants the bonuses of its nodes.
    pub(super) fn granted_nodes<'t>(
        &self,
        tree: &'t PassiveTreeData,
        allocated: &BTreeSet<u32>,
    ) -> Vec<&'t TreeNode> {
        self.jewels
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

    /// The stat lines of the keystones and notables that a timeless jewel replaces, by passive id.
    pub(super) fn replaced_passives(
        &self,
        tree: &PassiveTreeData,
        data: &GameDataBundle,
    ) -> BTreeMap<u32, Vec<String>> {
        let mut replaced = BTreeMap::new();
        for conquest in &self.conquests {
            let nodes = conquest.nodes().filter_map(|id| tree.node(id));
            for node in nodes.filter(|n| matches!(n.kind, NodeKind::Notable | NodeKind::Keystone)) {
                match conquest.change(node, data) {
                    Some(Conquered::Replace(def)) => {
                        replaced.insert(node.id, def.stat_lines.clone());
                    }
                    _ => {
                        replaced.remove(&node.id);
                    }
                }
            }
        }
        replaced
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
        for jewel in self.jewels.iter().filter(|j| j.nodes.contains(&node.id)) {
            let source = format!("Tree:{}", jewel.socket);
            for line in &jewel.lines {
                match line {
                    RadiusLine::Grant(c, text) if *c == class => {
                        effects.lines.push((text.clone(), source.clone()));
                    }
                    RadiusLine::Effect(c, value) if *c == class => percent += *value,
                    _ => {}
                }
            }
        }
        // The last jewel wins, as in upstream.
        if let Some(conquest) = self.conquests.iter().rfind(|c| c.contains(node.id)) {
            let source = format!("Tree:{}", conquest.socket);
            match conquest.change(node, data) {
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
        // Hulking Form small-node and radius notable scaling skip quest reward nodes
        // (`CalcSetup.lua:394, 401`).
        let scales = match class {
            NodeClass::Small => percent != 0.0,
            NodeClass::Notable => percent > 0.0,
            _ => false,
        };
        if scales && node.ascendancy_name.is_none() && !node.quest_reward {
            effects.scale = 1.0 + percent / 100.0;
        }
        effects
    }
}
