//! Timeless jewel effects on passive nodes (conquered nodes in `PassiveSpec.lua`).

use std::cell::OnceCell;
use std::collections::HashMap;

use pob_core::build_xml::TreeSpec;
use pob_core::mod_db::Mod;
use pob_core::tree_annotations::TimelessNodeAnnotation;
use pob_data_gen::game_data::{
    AbyssModifications, GameDataBundle, LegionLut, LegionNodeDef, LegionStat, TIMELESS_ADDITIONS,
};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::jewel_radius::{TreeGeometry, jewel_ring};
use super::timeless_abyss::{abyss_change, abyss_conquests};
use super::timeless_catalog::{CONQUERORS, JEWEL_KINDS, timeless_jewel_kind};
use crate::calc::error::CalcError;
use crate::calc::gear;
use crate::item::ParsedItem;
use crate::mod_parser::ModParser;

/// Names of the attribute passives. They change less than other small passives.
const ATTRIBUTES: [&str; 3] = ["Dexterity", "Intelligence", "Strength"];

/// A timeless jewel that conquers the nodes in its radius.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Conquest {
    /// Kind of conqueror: `vaal`, `karui`, `maraketh`, `templar`, `eternal`, `kalguur`, or an
    /// `abyss_` kind.
    kind: &'static str,
    /// Conqueror id, used in the id of the conquered keystone.
    id: &'static str,
    pub(super) seed: u32,
}

impl Conquest {
    /// Reads the seed and conqueror from the lines of a jewel.
    pub(super) fn from_lines(lines: &[String]) -> Option<Self> {
        lines.iter().find_map(|line| Self::from_line(line))
    }

    fn from_line(line: &str) -> Option<Self> {
        let lower = line.to_lowercase();
        JEWEL_KINDS.iter().find_map(|jewel| {
            let (before, between) = jewel.seed_text;
            let rest = lower.strip_prefix(&before.to_lowercase())?;
            let (seed, name) = rest.split_once(&between.to_lowercase())?;
            let conqueror = CONQUERORS.iter().find(|entry| entry.name == name.trim())?;
            Some(Self {
                kind: conqueror.kind,
                id: conqueror.id,
                seed: seed.parse().ok()?,
            })
        })
    }

    /// Number of the lookup table of the jewel (`timelessJewelTypeByConqueror`).
    pub(super) fn jewel_type(&self) -> u8 {
        JEWEL_KINDS
            .iter()
            .find(|jewel| jewel.kind == self.kind)
            .map_or(5, |jewel| jewel.id)
    }

    /// True for the Abyss jewels, which change the passives of a lookup table instead of a
    /// radius.
    pub(super) fn is_abyss(&self) -> bool {
        timeless_jewel_kind(self.jewel_type()).is_some_and(|jewel| !jewel.has_radius())
    }
}

/// How a timeless jewel changes the nodes that it conquers.
enum Effect {
    /// A Legion jewel reads its lookup table.
    Legion(LegionLut),
    /// An Abyss jewel makes the changes that its lookup table gives to each node.
    Abyss(AbyssModifications),
}

/// A timeless jewel in an allocated socket.
struct TimelessJewel {
    conquest: Conquest,
    /// Name of the item.
    name: String,
    effect: Effect,
}

impl TimelessJewel {
    /// How the jewel changes a node that it conquers. Abyss jewels change every kind of node but
    /// masteries and sockets (`PassiveSpec.lua:1278`).
    fn change(&self, data: &GameDataBundle, node: &TreeNode, attribute: bool) -> Option<Change> {
        match &self.effect {
            Effect::Legion(lut) => change(&self.conquest, lut, data, node, attribute),
            Effect::Abyss(changes) => {
                if matches!(node.kind, NodeKind::Mastery | NodeKind::JewelSocket) {
                    return None;
                }
                abyss_change(changes.get(&node.id)?, data)
            }
        }
    }
}

/// How a conquered node changes.
pub(super) enum Change {
    /// The node takes the stats of a substitute passive.
    Replace(String, Vec<String>),
    /// The node keeps its stats and gets more.
    Add(Vec<String>),
}

/// Conquered passive nodes by node id.
#[derive(Default)]
pub(in crate::calc::setup) struct Conquests {
    /// Index into `jewels` of the jewel that conquers each node.
    by_node: HashMap<u32, usize>,
    jewels: Vec<TimelessJewel>,
}

impl Conquests {
    /// Finds the nodes that the timeless jewels in allocated sockets conquer
    /// (`BuildAllDependsAndPaths`). Abyss jewels conquer the nodes of their lookup table first.
    /// The radius jewels then conquer the nodes in their radius. A node in the radius of several
    /// jewels takes the last one.
    ///
    /// # Errors
    ///
    /// Returns an error when the lookup table of a jewel cannot be read.
    pub(in crate::calc::setup) fn collect(
        jewels: &[(u32, &ParsedItem)],
        tree: &PassiveTreeData,
        (data, parser): (&GameDataBundle, &ModParser),
        spec: &TreeSpec,
        class_start: Option<u32>,
        geometry: &OnceCell<TreeGeometry>,
    ) -> Result<Self, CalcError> {
        let mut conquests = Self::default();
        for &(socket, parsed) in jewels {
            let Some(conquest) = Conquest::from_lines(&gear::active_item_lines(parsed, parser))
            else {
                continue;
            };
            if !conquest.is_abyss() {
                continue;
            }
            let changes = abyss_conquests(&conquest, socket, tree, data, spec, class_start)
                .map_err(CalcError::TimelessTable)?;
            let index = conquests.jewels.len();
            for node in changes.keys() {
                conquests.by_node.insert(*node, index);
            }
            conquests.jewels.push(TimelessJewel {
                conquest,
                name: parsed.name.clone(),
                effect: Effect::Abyss(changes),
            });
        }
        conquests.collect_radius(jewels, tree, (data, parser), geometry)?;
        Ok(conquests)
    }

    fn collect_radius(
        &mut self,
        jewels: &[(u32, &ParsedItem)],
        tree: &PassiveTreeData,
        (data, parser): (&GameDataBundle, &ModParser),
        geometry: &OnceCell<TreeGeometry>,
    ) -> Result<(), CalcError> {
        for &(socket, parsed) in jewels {
            let lines = gear::active_item_lines(parsed, parser);
            let ring = parsed
                .jewel_radius_label
                .as_deref()
                .and_then(|label| jewel_ring(data, tree, label, &lines));
            let conquest = Conquest::from_lines(&lines).filter(|conquest| !conquest.is_abyss());
            let Some((conquest, ring)) = conquest.zip(ring) else {
                continue;
            };
            let lut = data
                .legion_lut(conquest.jewel_type())
                .map_err(CalcError::TimelessTable)?;
            let index = self.jewels.len();
            self.jewels.push(TimelessJewel {
                conquest,
                name: parsed.name.clone(),
                effect: Effect::Legion(lut),
            });
            let geometry = geometry.get_or_init(|| TreeGeometry::new(tree));
            for id in geometry.nodes_in_radius(tree, socket, ring) {
                // Upstream skips ascendancy nodes, jewel sockets, and class starts
                // (`PassiveSpec.lua:1194`). The tree model has no blighted or proxy nodes: the
                // geometry already drops nodes without a group.
                if tree.node(id).is_none_or(|node| {
                    node.ascendancy_name.is_some()
                        || matches!(node.kind, NodeKind::JewelSocket | NodeKind::ClassStart)
                }) {
                    continue;
                }
                self.by_node.insert(id, index);
            }
        }
        Ok(())
    }

    /// The timeless jewel that conquers a node.
    fn jewel_of(&self, id: u32) -> Option<&TimelessJewel> {
        self.jewels.get(*self.by_node.get(&id)?)
    }

    /// True when a timeless jewel in range conquers the node.
    pub(in crate::calc::setup) fn is_conquered(&self, id: u32) -> bool {
        self.by_node.contains_key(&id)
    }

    pub(in crate::calc::setup) fn effective_name(
        &self,
        data: &GameDataBundle,
        node: &TreeNode,
    ) -> String {
        self.jewel_of(node.id)
            .and_then(|jewel| match jewel.change(data, node, false) {
                Some(Change::Replace(name, _)) => Some(name),
                _ => None,
            })
            .unwrap_or_else(|| node.name.clone())
    }

    /// How a timeless jewel changes a node. Tattooed and attribute nodes change less.
    fn node_change(
        &self,
        data: &GameDataBundle,
        node: &TreeNode,
        is_tattoo: bool,
    ) -> Option<(Change, &str)> {
        let jewel = self.jewel_of(node.id)?;
        let attribute = is_tattoo || ATTRIBUTES.contains(&node.name.as_str());
        Some((jewel.change(data, node, attribute)?, &jewel.name))
    }

    /// Whether a timeless jewel replaces the tattooed node `node` with a substitute passive, which
    /// is not a tattoo (`PassiveSpec:ReplaceNode`).
    pub(in crate::calc::setup) fn replaces_tattoo(
        &self,
        data: &GameDataBundle,
        node: &TreeNode,
    ) -> bool {
        matches!(
            self.node_change(data, node, true),
            Some((Change::Replace(..), _))
        )
    }

    /// Changes the modifiers of one node when a timeless jewel conquers it. The node can be
    /// unallocated: radius jewels that read nodes in range also see the changed stats.
    pub(in crate::calc::setup) fn apply_node(
        &self,
        data: &GameDataBundle,
        node: &TreeNode,
        base: Vec<Mod>,
        is_tattoo: bool,
        parser: &ModParser,
    ) -> Vec<Mod> {
        match self.node_change(data, node, is_tattoo) {
            None => base,
            Some((Change::Replace(name, lines), _)) => {
                let source = format!("Tree:{name}");
                parser.parse_stats_strings(&lines, &source)
            }
            Some((Change::Add(lines), _)) => {
                let source = format!("Tree:{}", node.id);
                let mut mods = base;
                mods.extend(parser.parse_stats_strings(&lines, &source));
                mods
            }
        }
    }

    /// The changes of all conquered nodes, in node id order.
    pub(super) fn annotations(
        &self,
        data: &GameDataBundle,
        tree: &PassiveTreeData,
        spec: &TreeSpec,
    ) -> Vec<TimelessNodeAnnotation> {
        let mut ids: Vec<u32> = self.by_node.keys().copied().collect();
        ids.sort_unstable();
        ids.into_iter()
            .filter_map(|id| {
                let node = tree.node(id)?;
                let is_tattoo = spec.overrides.iter().any(|over| over.node_id == id);
                let (change, jewel) = self.node_change(data, node, is_tattoo)?;
                let (display_name, stats, replaced) = match change {
                    Change::Replace(name, lines) => (name, lines, true),
                    Change::Add(lines) => (node.name.clone(), lines, false),
                };
                Some(TimelessNodeAnnotation {
                    node_id: id,
                    original_name: node.name.clone(),
                    display_name,
                    stats,
                    replaced,
                    jewel_name: jewel.to_owned(),
                })
            })
            .collect()
    }
}

fn change(
    conquest: &Conquest,
    lut: &LegionLut,
    data: &GameDataBundle,
    node: &TreeNode,
    attribute: bool,
) -> Option<Change> {
    match node.kind {
        NodeKind::Keystone => {
            let id = format!("{}_keystone_{}", conquest.kind, conquest.id);
            Some(plain_replacement(data.legion.node_by_id(&id)?))
        }
        NodeKind::Notable => notable_change(conquest, lut, data, node),
        NodeKind::Normal => normal_change(conquest, lut, data, node, attribute),
        _ => None,
    }
}

fn plain_replacement(def: &LegionNodeDef) -> Change {
    Change::Replace(def.name.clone(), def.stat_lines.clone())
}

fn notable_change(
    conquest: &Conquest,
    lut: &LegionLut,
    data: &GameDataBundle,
    node: &TreeNode,
) -> Option<Change> {
    let entry = data.timeless_lookup(lut, conquest.seed, node.id);
    entry_notable_change(lut.jewel_type(), data, &entry)
}

/// How a lookup table entry changes a notable.
pub(super) fn entry_notable_change(
    jewel_type: u8,
    data: &GameDataBundle,
    entry: &[u32],
) -> Option<Change> {
    if jewel_type != 1 {
        let id = *entry.first()?;
        return match id.checked_sub(TIMELESS_ADDITIONS) {
            Some(index) => Some(plain_replacement(data.legion.nodes.get(index as usize)?)),
            None => Some(Change::Add(
                data.legion.additions.get(id as usize)?.stat_lines.clone(),
            )),
        };
    }
    match entry.len() {
        2 | 3 => {
            let def = substitute(data, *entry.first()?)?;
            Some(Change::Replace(def.name.clone(), rolled_lines(def, entry)))
        }
        6 | 8 => vaal_combination(data, entry),
        _ => None,
    }
}

/// How a Glorious Vanity lookup table entry changes a small passive. Upstream keeps only the
/// last line of the substitute.
pub(super) fn vaal_small_change(data: &GameDataBundle, entry: &[u32]) -> Option<Change> {
    let def = substitute(data, *entry.first()?)?;
    let line = rolled_lines(def, entry).pop()?;
    Some(Change::Replace(def.name.clone(), vec![line]))
}

fn normal_change(
    conquest: &Conquest,
    lut: &LegionLut,
    data: &GameDataBundle,
    node: &TreeNode,
    attribute: bool,
) -> Option<Change> {
    let by_attribute = |small: &str, large: &str| {
        Some(Change::Add(vec![
            if attribute { small } else { large }.to_owned(),
        ]))
    };
    match conquest.kind {
        "vaal" => vaal_small_change(data, &data.timeless_lookup(lut, conquest.seed, node.id)),
        "karui" => by_attribute("+2 to Strength", "+4 to Strength"),
        "maraketh" => by_attribute("+2 to Dexterity", "+4 to Dexterity"),
        "kalguur" => by_attribute("1% increased Ward", "2% increased Ward"),
        "templar" if attribute => Some(plain_replacement(
            data.legion.node_by_id("templar_devotion_node")?,
        )),
        "templar" => Some(Change::Add(vec!["+5 to Devotion".to_owned()])),
        "eternal" => Some(plain_replacement(
            data.legion.node_by_id("eternal_small_blank")?,
        )),
        _ => None,
    }
}

pub(super) fn substitute(data: &GameDataBundle, id: u32) -> Option<&LegionNodeDef> {
    data.legion
        .nodes
        .get(id.checked_sub(TIMELESS_ADDITIONS)? as usize)
}

/// Might or Legacy of the Vaal: a fixed passive plus the additions of the entry, whose ids
/// fill the first half of the entry and rolls the second half.
fn vaal_combination(data: &GameDataBundle, entry: &[u32]) -> Option<Change> {
    let (ids, rolls) = entry.split_at(entry.len() / 2);
    let base = vaal_base(data, ids)?;
    let mut totals: HashMap<u32, u32> = HashMap::new();
    for (id, roll) in ids.iter().zip(rolls) {
        *totals.entry(*id).or_default() += roll;
    }
    let mut totals: Vec<_> = totals.into_iter().collect();
    totals.sort_unstable();
    let mut lines = base.stat_lines.clone();
    for (id, total) in totals {
        let addition = data.legion.additions.get(id as usize)?;
        for line in &addition.stat_lines {
            lines.push(addition.stats.iter().fold(line.clone(), |text, stat| {
                roll_line(&text, &stat.key, stat, f64::from(total))
            }));
        }
    }
    Some(Change::Replace(base.name.clone(), lines))
}

/// The fixed passive of a Might or Legacy of the Vaal entry: offense when most addition ids
/// are offensive.
pub(super) fn vaal_base<'a>(data: &'a GameDataBundle, ids: &[u32]) -> Option<&'a LegionNodeDef> {
    let bias: i32 = ids.iter().map(|id| if *id <= 21 { 1 } else { -1 }).sum();
    data.legion.node_by_id(if bias >= 0 {
        "vaal_notable_random_offense"
    } else {
        "vaal_notable_random_defence"
    })
}

/// Substitutes the roll of each stat line from a lookup table entry.
fn rolled_lines(def: &LegionNodeDef, entry: &[u32]) -> Vec<String> {
    def.stat_lines
        .iter()
        .enumerate()
        .map(|(position, line)| {
            let stat = def
                .sorted_stats
                .get(position)
                .and_then(|key| Some((key, def.stat(key)?)));
            let roll = stat.and_then(|(_, stat)| entry.get(stat.index as usize));
            match (stat, roll) {
                (Some((key, stat)), Some(roll)) => roll_line(line, key, stat, f64::from(*roll)),
                _ => line.clone(),
            }
        })
        .collect()
}

fn number_text(value: f64) -> String {
    format!("{value}")
}

/// Puts a roll into a stat line (`replaceHelperFunc` in `PassiveSpec.lua`).
pub(super) fn roll_line(line: &str, key: &str, stat: &LegionStat, roll: f64) -> String {
    let mut value = roll;
    if stat.fmt == "g" {
        if key.contains("per_minute") {
            value = (value / 60.0 * 10.0).round() / 10.0;
        } else if key.contains("permyriad") {
            value /= 100.0;
        } else if key.contains("_ms") {
            value /= 1000.0;
        }
    }
    let (min, max) = (number_text(stat.min), number_text(stat.max));
    if (stat.min - stat.max).abs() > f64::EPSILON {
        line.replace(&format!("({min}-{max})"), &number_text(value))
    } else if (stat.min - value).abs() > f64::EPSILON {
        line.replace(&min, &number_text(value))
    } else {
        line.to_owned()
    }
}
