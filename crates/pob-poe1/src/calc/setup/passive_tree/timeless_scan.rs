//! Seed scan of a timeless jewel in one socket: the Legion passives that each seed gives to the
//! passives that the jewel conquers (`FindTimelessJewel` in `TreeTab.lua`). It reads the same
//! lookup tables and rules as the calculation, so a seed changes the tree as the scan shows.

use std::collections::HashSet;
use std::fmt;

use pob_core::build_xml::TreeSpec;
use pob_data_gen::game_data::{
    AbyssComponent, AbyssLut, GameDataBundle, LegionLut, LegionNodeDef, TIMELESS_ADDITIONS,
};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::jewel_radius::{TreeGeometry, jewel_ring};
use super::timeless::{Change, entry_notable_change, substitute, vaal_base, vaal_small_change};
use super::timeless_abyss::{abyss_change, abyss_path};
use super::timeless_catalog::{TimelessJewelKind, TimelessModRef, timeless_jewel_kind};
use crate::calc::cluster::{class_start_id, is_child_expansion_socket};

/// Jewel type of Glorious Vanity, the only Legion jewel whose seed changes small passives.
const GLORIOUS_VANITY: u8 = 1;

/// Reason a seed scan cannot start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimelessScanError {
    /// The jewel type is not 1 to 11.
    UnknownJewelType(u8),
    /// The node is not a jewel socket of the tree.
    NotASocket(u32),
    /// The lookup table of the jewel type cannot be read.
    Table(String),
}

impl fmt::Display for TimelessScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownJewelType(id) => write!(f, "unknown timeless jewel type {id}"),
            Self::NotASocket(id) => write!(f, "node {id} is not a jewel socket of the tree"),
            Self::Table(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for TimelessScanError {}

/// How a seed changes one passive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessNodeChange {
    /// Name of the passive after the change.
    pub name: String,
    /// Stat lines that the jewel gives: all lines of a replaced passive, or the added lines.
    pub stat_lines: Vec<String>,
    /// True when the jewel replaces the passive, false when it adds stats.
    pub replaced: bool,
}

/// Legion passives that one seed gives to one tree passive.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelessSeedNode<'a> {
    /// Tree passive id.
    pub node_id: u32,
    /// The Legion passives, the replacement first.
    pub mods: Vec<TimelessModRef<'a>>,
}

/// Small passives in the radius that a scan reads (`targetSmallNodes`). Every seed of Lethal
/// Pride, Brutal Restraint, and Militant Faith adds an attribute or Devotion to them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TimelessSmallPassives {
    /// Passives named `Strength`, `Dexterity`, or `Intelligence`.
    pub attribute: usize,
    /// Other small passives.
    pub other: usize,
}

/// A conquered tree passive with its lookup table entries of every seed.
struct RadiusNode<'a> {
    node: &'a TreeNode,
    entries: Vec<Vec<u32>>,
}

/// Where the passives that a seed changes come from.
enum Source<'a> {
    /// Legion jewels: the passives in the Large radius whose change depends on the seed, and
    /// the small passives that the other Legion jewels change in the same way for each seed.
    Radius(Vec<RadiusNode<'a>>, TimelessSmallPassives),
    /// Abyss jewels: the passives of the lookup table of the socket, and of the path for Zorath.
    Abyss {
        lut: AbyssLut,
        socket: u32,
        path: Option<Vec<u32>>,
        allowed: Option<HashSet<u32>>,
        ascendancy: Option<&'a str>,
    },
}

/// Seed scan of one timeless jewel type in one socket. It loads the lookup table once.
pub struct TimelessSeedScan<'a> {
    data: &'a GameDataBundle,
    tree: &'a PassiveTreeData,
    kind: &'static TimelessJewelKind,
    seed_range: (u32, u32, u32),
    source: Source<'a>,
}

impl<'a> TimelessSeedScan<'a> {
    /// Prepares a scan of `jewel_type` in `socket`. With `only`, the scan reads only those
    /// passives (`Filter Nodes`).
    ///
    /// # Errors
    ///
    /// Returns an error if the jewel type is unknown, `socket` is not a jewel socket of `tree`,
    /// or the lookup table of the jewel type cannot be read.
    pub fn new(
        data: &'a GameDataBundle,
        tree: &'a PassiveTreeData,
        spec: &TreeSpec,
        jewel_type: u8,
        socket: u32,
        only: Option<&HashSet<u32>>,
    ) -> Result<Self, TimelessScanError> {
        let kind = timeless_jewel_kind(jewel_type)
            .ok_or(TimelessScanError::UnknownJewelType(jewel_type))?;
        if tree.node(socket).is_none_or(|node| {
            node.kind != NodeKind::JewelSocket
                || node.ascendancy_name.is_some()
                || is_child_expansion_socket(socket)
        }) {
            return Err(TimelessScanError::NotASocket(socket));
        }
        let (seed_range, source) = if kind.has_radius() {
            let lut = data
                .legion_lut(jewel_type)
                .map_err(TimelessScanError::Table)?;
            let include = |id: u32| only.is_none_or(|only| only.contains(&id));
            let smalls = if jewel_type == GLORIOUS_VANITY {
                TimelessSmallPassives::default()
            } else {
                small_passives((data, tree), socket, include)
            };
            let source = Source::Radius(radius_nodes(data, tree, &lut, socket, include), smalls);
            (kind.item_seed_range(), source)
        } else {
            let lut = data
                .abyss_lut(jewel_type)
                .map_err(TimelessScanError::Table)?;
            let seed_range = lut.seed_range();
            let class_start = spec
                .class_id
                .and_then(|id| tree.classes.iter().find(|class| class.id == id))
                .and_then(|class| class_start_id(tree, class));
            let source = Source::Abyss {
                lut,
                socket,
                path: abyss_path(jewel_type, socket, tree, spec, class_start),
                allowed: only.cloned(),
                ascendancy: active_ascendancy(tree, spec),
            };
            (seed_range, source)
        };
        Ok(Self {
            data,
            tree,
            kind,
            seed_range,
            source,
        })
    }

    /// The jewel kind of the scan.
    #[must_use]
    pub fn kind(&self) -> &'static TimelessJewelKind {
        self.kind
    }

    /// Item seed range as `(min, max, step)`.
    #[must_use]
    pub fn seed_range(&self) -> (u32, u32, u32) {
        self.seed_range
    }

    /// All item seeds of the jewel type, lowest first.
    #[must_use]
    pub fn seeds(&self) -> Vec<u32> {
        let (min, max, step) = self.seed_range;
        (min..=max).step_by(step.max(1) as usize).collect()
    }

    /// Number of tree passives that a seed can change. For Abyss jewels it is unknown before a
    /// seed is read, and the count is zero.
    #[must_use]
    pub fn candidate_count(&self) -> usize {
        match &self.source {
            Source::Radius(nodes, _) => nodes.len(),
            Source::Abyss { .. } => 0,
        }
    }

    /// Small passives in the radius that the scan reads. Glorious Vanity and Abyss jewels have
    /// none: their seeds decide the change of each small passive.
    #[must_use]
    pub fn small_passives(&self) -> TimelessSmallPassives {
        match &self.source {
            Source::Radius(_, smalls) => *smalls,
            Source::Abyss { .. } => TimelessSmallPassives::default(),
        }
    }

    /// The Legion passives that `seed` gives to each passive of the scan, in passive id order.
    /// Passives that the seed does not change are left out.
    #[must_use]
    pub fn seed_nodes(&self, seed: u32) -> Vec<TimelessSeedNode<'a>> {
        match &self.source {
            Source::Radius(nodes, _) => {
                let offset = self.seed_offset(seed);
                nodes
                    .iter()
                    .filter_map(|radius| {
                        let entry = radius.entries.get(offset?)?;
                        let notable = radius.node.kind == NodeKind::Notable;
                        let mods = entry_mods(self.data, self.kind.id, notable, entry);
                        (!mods.is_empty()).then_some(TimelessSeedNode {
                            node_id: radius.node.id,
                            mods,
                        })
                    })
                    .collect()
            }
            Source::Abyss { .. } => self
                .abyss_nodes(seed)
                .into_iter()
                .filter_map(|(node_id, parts)| {
                    let mods: Vec<_> = parts
                        .iter()
                        .filter_map(|part| {
                            let (def, replaces) = part.resolve(&self.data.legion)?;
                            Some(TimelessModRef {
                                def,
                                replaces,
                                rolls: abyss_rolls(part, def),
                            })
                        })
                        .collect();
                    (!mods.is_empty()).then_some(TimelessSeedNode { node_id, mods })
                })
                .collect(),
        }
    }

    /// How `seed` changes a passive, with rolled stat lines, or `None` when it does not.
    #[must_use]
    pub fn node_change(&self, seed: u32, node_id: u32) -> Option<TimelessNodeChange> {
        let node = self.tree.node(node_id)?;
        let change = match &self.source {
            Source::Radius(nodes, _) => {
                let radius = nodes.iter().find(|radius| radius.node.id == node_id)?;
                let entry = radius.entries.get(self.seed_offset(seed)?)?;
                if node.kind == NodeKind::Notable {
                    entry_notable_change(self.kind.id, self.data, entry)?
                } else {
                    vaal_small_change(self.data, entry)?
                }
            }
            Source::Abyss { .. } => {
                let nodes = self.abyss_nodes(seed);
                let (_, parts) = nodes.iter().find(|(id, _)| *id == node_id)?;
                abyss_change(parts, self.data)?
            }
        };
        Some(match change {
            Change::Replace(name, stat_lines) => TimelessNodeChange {
                name,
                stat_lines,
                replaced: true,
            },
            Change::Add(stat_lines) => TimelessNodeChange {
                name: node.name.clone(),
                stat_lines,
                replaced: false,
            },
        })
    }

    /// Position of an item seed in the lookup table entries.
    fn seed_offset(&self, seed: u32) -> Option<usize> {
        let (min, max, step) = self.seed_range;
        if !(min..=max).contains(&seed) || step == 0 || !(seed - min).is_multiple_of(step) {
            return None;
        }
        usize::try_from((seed - min) / step).ok()
    }

    /// The Abyss modifications of `seed` on the allowed passives. Masteries, sockets, and
    /// ascendancy passives outside the active ascendancy never count (`PassiveSpec.lua:1278`,
    /// `TreeTab.lua:2590`).
    fn abyss_nodes(&self, seed: u32) -> Vec<(u32, Vec<AbyssComponent>)> {
        let Source::Abyss {
            lut,
            socket,
            path: Some(path),
            allowed,
            ascendancy,
        } = &self.source
        else {
            return Vec::new();
        };
        lut.lookup_for_ascendancy(&self.data.timeless_index, seed, *socket, path, *ascendancy)
            .into_iter()
            .filter(|(id, _)| allowed.as_ref().is_none_or(|allowed| allowed.contains(id)))
            .filter(|(id, _)| {
                self.tree.node(*id).is_some_and(|node| {
                    !matches!(node.kind, NodeKind::Mastery | NodeKind::JewelSocket)
                        && node
                            .ascendancy_name
                            .as_deref()
                            .is_none_or(|name| Some(name) == *ascendancy)
                })
            })
            .collect()
    }
}

/// Upstream ascendancy id of `spec` (matching `TreeNode::ascendancy_name` and the `ASCS` table in
/// `AbyssZorath`), or `None` when no ascendancy is selected.
/// Name of the ascendancy of `spec`, as the ascendancy nodes of `tree` name it.
#[must_use]
pub fn active_ascendancy<'a>(tree: &'a PassiveTreeData, spec: &TreeSpec) -> Option<&'a str> {
    let class_id = spec.class_id?;
    let index = usize::try_from(spec.ascend_class_id?.checked_sub(1)?).ok()?;
    let asc = tree
        .classes
        .iter()
        .find(|class| class.id == class_id)?
        .ascendancies
        .get(index)?;
    Some(if asc.id.is_empty() {
        asc.name.as_str()
    } else {
        asc.id.as_str()
    })
}

/// Ids of the passives in the Large radius of `socket` that a Legion jewel conquers, in id
/// order, using a precomputed `geometry`. Ascendancy passives, sockets, and class starts are
/// never conquered (`PassiveSpec.lua:1194`).
#[must_use]
pub fn timeless_radius_nodes_with(
    geometry: &TreeGeometry,
    (data, tree): (&GameDataBundle, &PassiveTreeData),
    socket: u32,
) -> Vec<u32> {
    let Some(ring) = jewel_ring(data, tree, "Large", &[]) else {
        return Vec::new();
    };
    let mut ids: Vec<u32> = geometry
        .nodes_in_radius(tree, socket, ring)
        .into_iter()
        .filter(|&id| {
            tree.node(id).is_some_and(|node| {
                node.ascendancy_name.is_none()
                    && !matches!(node.kind, NodeKind::JewelSocket | NodeKind::ClassStart)
            })
        })
        .collect();
    ids.sort_unstable();
    ids
}

/// Ids of the passives in the Large radius of `socket` that a Legion jewel conquers, in id
/// order. Ascendancy passives, sockets, and class starts are never conquered
/// (`PassiveSpec.lua:1194`).
#[must_use]
pub fn timeless_radius_nodes(
    data: &GameDataBundle,
    tree: &PassiveTreeData,
    socket: u32,
) -> Vec<u32> {
    timeless_radius_nodes_with(&TreeGeometry::new(tree), (data, tree), socket)
}

/// The small passives in the Large radius of `socket` that `include` keeps. Keystones and
/// notables are not small passives.
fn small_passives(
    (data, tree): (&GameDataBundle, &PassiveTreeData),
    socket: u32,
    include: impl Fn(u32) -> bool,
) -> TimelessSmallPassives {
    let mut smalls = TimelessSmallPassives::default();
    for node in timeless_radius_nodes(data, tree, socket)
        .into_iter()
        .filter(|&id| include(id))
        .filter_map(|id| tree.node(id))
        .filter(|node| !matches!(node.kind, NodeKind::Notable | NodeKind::Keystone))
    {
        if matches!(
            node.name.as_str(),
            "Strength" | "Dexterity" | "Intelligence"
        ) {
            smalls.attribute += 1;
        } else {
            smalls.other += 1;
        }
    }
    smalls
}

/// The passives in the Large radius of `socket` whose change depends on the seed: notables, and
/// small passives for Glorious Vanity.
fn radius_nodes<'a>(
    data: &GameDataBundle,
    tree: &'a PassiveTreeData,
    lut: &LegionLut,
    socket: u32,
    include: impl Fn(u32) -> bool,
) -> Vec<RadiusNode<'a>> {
    timeless_radius_nodes(data, tree, socket)
        .into_iter()
        .filter(|&id| include(id))
        .filter_map(|id| tree.node(id))
        .filter(|node| {
            node.kind == NodeKind::Notable
                || (lut.jewel_type() == GLORIOUS_VANITY && node.kind == NodeKind::Normal)
        })
        .filter_map(|node| {
            let entries = data.timeless_node_lookups(lut, node.id);
            (!entries.is_empty()).then_some(RadiusNode { node, entries })
        })
        .collect()
}

/// The Legion passives of a lookup table entry (`FindTimelessJewel`). Might and Legacy of the
/// Vaal give their fixed passive and each of their additions once.
fn entry_mods<'a>(
    data: &'a GameDataBundle,
    jewel_type: u8,
    notable: bool,
    entry: &[u32],
) -> Vec<TimelessModRef<'a>> {
    let vanity = jewel_type == GLORIOUS_VANITY;
    let replacement = |id: u32| {
        substitute(data, id).map(|def| TimelessModRef {
            def,
            replaces: true,
            rolls: if vanity {
                vanity_rolls(def, entry)
            } else {
                [None, None]
            },
        })
    };
    let Some(&first) = entry.first() else {
        return Vec::new();
    };
    if !vanity {
        let found = if first >= TIMELESS_ADDITIONS {
            replacement(first)
        } else {
            data.legion
                .additions
                .get(first as usize)
                .map(|def| TimelessModRef {
                    def,
                    replaces: false,
                    rolls: [None, None],
                })
        };
        return found.into_iter().collect();
    }
    if !notable || matches!(entry.len(), 2 | 3) {
        return replacement(first).into_iter().collect();
    }
    if !matches!(entry.len(), 6 | 8) {
        return Vec::new();
    }
    let (ids, values) = entry.split_at(entry.len() / 2);
    let mut unique: Vec<u32> = ids.to_vec();
    unique.sort_unstable();
    unique.dedup();
    // An addition that the entry repeats weighs the sum of its values.
    let addition = |id: u32| {
        let roll = ids
            .iter()
            .zip(values)
            .filter(|(each, _)| **each == id)
            .map(|(_, value)| f64::from(*value))
            .sum();
        data.legion
            .additions
            .get(id as usize)
            .map(|def| TimelessModRef {
                def,
                replaces: false,
                rolls: [Some(roll), None],
            })
    };
    let base = vaal_base(data, ids).map(|def| TimelessModRef {
        def,
        replaces: true,
        rolls: [None, None],
    });
    base.into_iter()
        .chain(unique.into_iter().filter_map(addition))
        .collect()
}

/// Rolls of the first two `sortedStats` of a Glorious Vanity replacement, which the entry
/// stores after the passive id (`jewelDataTbl[statMod.index + 1]`).
fn vanity_rolls(def: &LegionNodeDef, entry: &[u32]) -> [Option<f64>; 2] {
    let roll = |position: usize| {
        let stat = def.stat(def.sorted_stats.get(position)?)?;
        let value = entry.get(usize::try_from(stat.index).ok()?)?;
        Some(f64::from(*value))
    };
    [roll(0), roll(1)]
}

/// Rolls of the stats with index 1 and 2 of an Abyss part. A stat without a stored roll counts
/// as 1 (`getAbyssJewelComponentRoll`).
fn abyss_rolls(part: &AbyssComponent, def: &LegionNodeDef) -> [Option<f64>; 2] {
    let roll = |index: u32| {
        let stat = def.stats.iter().find(|stat| stat.index == index)?;
        Some(part.display_roll(stat).map_or(1.0, f64::from))
    };
    [roll(1), roll(2)]
}
