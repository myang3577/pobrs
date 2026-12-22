//! Radius jewel effects on passive nodes (`buildModListForNode` and `buildModListForNodeList`
//! in `Modules/CalcSetup.lua`).

use std::cell::OnceCell;
use std::collections::HashSet;

use pob_core::build_xml::TreeSpec;
use pob_core::mod_db::{Mod, ModType, ModValue, StoreState};
use pob_core::tree_annotations::{RadiusAttributes, attribute_total};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::jewel_radius::{TreeGeometry, jewel_ring};
use super::radius_funcs::{Convert, Func, Kind, PerStat, parse};
use super::timeless::Conquest;
use crate::calc::gear;
use crate::calc::modlib::scale_mod_with;
use crate::item::ParsedItem;
use crate::mod_parser::ModParser;

/// Attributes in radius that a threshold jewel needs.
const THRESHOLD: f64 = 40.0;

/// Attributes that a radius function counts (`data.Str`, `data.Dex`, `data.Int`).
const ATTRIBUTES: [&str; 3] = ["Str", "Dex", "Int"];

/// One radius function of a jewel socketed in the tree.
struct Entry {
    func: Func,
    socket: u32,
    source: String,
    nodes: HashSet<u32>,
    /// Sum of the counted attribute (`data[stat]`).
    total: f64,
    /// Modifiers collected by "grants all bonuses" jewels (`data.modList`).
    bonuses: Vec<Mod>,
    /// The attributes that the function counts, by [`ATTRIBUTES`].
    attributes: [Option<f64>; 3],
}

impl Entry {
    fn new(func: Func, socket: u32, nodes: HashSet<u32>) -> Self {
        Self {
            func,
            socket,
            source: format!("Tree:{socket}"),
            nodes,
            total: 0.0,
            bonuses: Vec::new(),
            attributes: [None; 3],
        }
    }
}

/// Radius functions of all jewels in the tree.
#[derive(Default)]
pub(in crate::calc::setup) struct RadiusJewels {
    entries: Vec<Entry>,
}

impl RadiusJewels {
    /// Collects the radius functions of `jewels`, the jewels in allocated tree sockets with the
    /// node id of the socket.
    pub(in crate::calc::setup) fn collect(
        jewels: &[(u32, &ParsedItem)],
        spec: &TreeSpec,
        (data, tree): (&GameDataBundle, &PassiveTreeData),
        geometry: &OnceCell<TreeGeometry>,
        granted_nodes: &[&TreeNode],
        parser: &ModParser,
    ) -> Self {
        let mut entries = Vec::new();
        let granted = granted_lines(tree, spec, granted_nodes, parser);
        for &(socket, parsed) in jewels {
            let lines = gear::active_item_lines(parsed, parser);
            let mut funcs = parse_lines(&lines, parser);
            if funcs.is_empty() {
                funcs.push(Func::Tally);
            }
            if let Some(ring) = parsed
                .jewel_radius_label
                .as_deref()
                .and_then(|label| jewel_ring(data, tree, label, &lines))
            {
                let geometry = geometry.get_or_init(|| TreeGeometry::new(tree));
                let nodes = geometry.nodes_in_radius(tree, socket, ring);
                entries.extend(
                    funcs
                        .into_iter()
                        .map(|func| Entry::new(func, socket, nodes.clone())),
                );
            }
            if parsed.rarity.is_unique() {
                continue;
            }
            for (label, func) in &granted {
                let geometry = geometry.get_or_init(|| TreeGeometry::new(tree));
                let nodes = jewel_ring(data, tree, label, &[])
                    .map_or_default(|ring| geometry.nodes_in_radius(tree, socket, ring));
                entries.push(Entry::new(func.clone(), socket, nodes));
            }
        }
        Self { entries }
    }

    /// Ids of the unallocated nodes that need a modifier list because a jewel in range counts
    /// or changes them (`extraRadiusNodeList`).
    pub(in crate::calc::setup) fn extra_nodes(
        &self,
        is_allocated: impl Fn(u32) -> bool,
    ) -> Vec<u32> {
        let mut ids: Vec<u32> = self
            .entries
            .iter()
            .filter(|entry| entry.func.kind() != Kind::SelfAllocated)
            .flat_map(|entry| entry.nodes.iter().copied())
            .filter(|id| !is_allocated(*id))
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        ids.sort_unstable();
        ids
    }

    /// Applies the radius functions to the modifiers of one node.
    pub(in crate::calc::setup) fn apply_node(
        &mut self,
        node: &TreeNode,
        base: Vec<Mod>,
        allocated: bool,
        is_tattoo: bool,
        conquered: bool,
        state: &StoreState,
    ) -> Vec<Mod> {
        if self.entries.is_empty() || node.kind == NodeKind::Mastery {
            return base;
        }
        let out = self.first_pass(node, &base, allocated, is_tattoo, conquered, state);
        for entry in self
            .entries
            .iter_mut()
            .filter(|e| e.nodes.contains(&node.id))
        {
            let counts = match entry.func.kind() {
                Kind::Other => false,
                Kind::SelfAllocated => allocated,
                Kind::SelfUnallocated => !allocated,
                Kind::Threshold => true,
            };
            if counts {
                entry.count_node(node.kind, &out);
            }
        }
        out
    }

    /// Runs the functions that change the node: grants, conversions, "grant nothing", and the
    /// passive skill effect scaling.
    fn first_pass(
        &self,
        node: &TreeNode,
        base: &[Mod],
        allocated: bool,
        is_tattoo: bool,
        conquered: bool,
        state: &StoreState,
    ) -> Vec<Mod> {
        let mut out = base.to_vec();
        let (mut no_effect, mut alloc_no_effect) = (false, false);
        let mut effect_inc = 0.0;
        // Functions that change nodes skip the nodes that a timeless jewel conquered
        // (`jewelFuncList` in `ModParser.lua`).
        let applies = |entry: &&Entry| {
            entry.nodes.contains(&node.id) && !(conquered && entry.func.kind() == Kind::Other)
        };
        for entry in self.entries.iter().filter(applies) {
            match &entry.func {
                Func::Grant { mods, sockets } if grants_to(node.kind, *sockets) => {
                    out.extend(mods.iter().map(|m| m.clone().with_source(&entry.source)));
                }
                Func::Convert(conv) => convert(conv, base, is_tattoo, &mut out),
                Func::GrantNothing {
                    kind,
                    only_allocated,
                } if *kind == node.kind => {
                    no_effect |= !only_allocated;
                    alloc_no_effect |= *only_allocated;
                }
                Func::PassiveEffect { inc, tattoos_only }
                    if !matches!(node.kind, NodeKind::Keystone | NodeKind::ClassStart)
                        && (is_tattoo || !tattoos_only) =>
                {
                    effect_inc += inc;
                }
                _ => {}
            }
        }
        if no_effect || (allocated && alloc_no_effect) {
            out.clear();
        }
        // Scaling runs before the per-stat jewels count the node, as upstream does.
        if effect_inc != 0.0 {
            let scale = (1.0 + effect_inc / 100.0).max(0.0);
            for m in &mut out {
                scale_mod_with(m, scale, state);
            }
        }
        out
    }

    /// The attributes that the jewel of each socket counts. The last function of a socket wins, as
    /// upstream keeps one `jewelRadiusData` for each socket.
    pub(in crate::calc::setup) fn attributes(&self) -> Vec<RadiusAttributes> {
        let mut out: Vec<RadiusAttributes> = Vec::new();
        for entry in &self.entries {
            out.retain(|known| known.socket_id != entry.socket);
            out.push(RadiusAttributes {
                socket_id: entry.socket,
                values: entry.attributes,
            });
        }
        out.retain(|socket| socket.values.iter().flatten().any(|value| *value != 0.0));
        out.sort_by_key(|socket| socket.socket_id);
        out
    }

    /// Returns the modifiers that the jewels add after all nodes were counted.
    pub(in crate::calc::setup) fn finish(self) -> Vec<Mod> {
        let mut mods = Vec::new();
        for entry in self.entries {
            match entry.func {
                Func::PerStat(per) if entry.total != 0.0 => {
                    mods.push(per_stat_mod(&per, entry.total, &entry.source));
                }
                Func::Threshold { mods: added, .. } if entry.total >= THRESHOLD => {
                    mods.extend(added.into_iter().map(|m| m.with_source(&entry.source)));
                }
                Func::UnallocatedBonuses(_) => mods.extend(entry.bonuses),
                _ => {}
            }
        }
        mods
    }
}

impl Entry {
    fn count_node(&mut self, kind: NodeKind, mods: &[Mod]) {
        let counts = |name: &str| match &self.func {
            Func::PerStat(per) => per.stats.contains(&name),
            Func::Threshold { attributes, .. } => attributes.contains(name),
            Func::Tally => true,
            _ => false,
        };
        for (index, name) in ATTRIBUTES.into_iter().enumerate() {
            if counts(name) {
                let value = self.attributes[index].unwrap_or(0.0) + attribute_total(mods, name);
                self.attributes[index] = Some(value);
            }
        }
        match &self.func {
            Func::PerStat(per) => {
                let stats = per.stats.iter();
                self.total += stats.map(|stat| sum_base(mods, stat)).sum::<f64>();
            }
            Func::Threshold { attributes, .. } => {
                let stats = ["Str", "Dex", "Int"].into_iter();
                let counted = stats.filter(|stat| attributes.contains(stat));
                self.total += counted.map(|stat| sum_base(mods, stat)).sum::<f64>();
            }
            Func::UnallocatedBonuses(wanted) if *wanted == kind => {
                let kept = mods
                    .iter()
                    .filter(|m| !m.name.starts_with("Condition:ConnectedTo"));
                self.bonuses.extend(kept.cloned());
            }
            _ => {}
        }
    }
}

/// Radius functions that allocated passive nodes grant to every non-unique jewel
/// (`ExtraJewelFunc`), as pairs of radius label and function. Only Ngamahu, Flame's Advance has
/// such lines. `granted` holds the nodes that items allocate (anoints, Forbidden pair).
fn granted_lines(
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    granted: &[&TreeNode],
    parser: &ModParser,
) -> Vec<(String, Func)> {
    let allocated = spec.nodes.iter().filter_map(|id| tree.node(*id));
    let mut seen = HashSet::new();
    allocated
        .chain(granted.iter().copied())
        .filter(|node| seen.insert(node.id))
        .flat_map(|node| &node.stats)
        .filter_map(|stat| parse_granted(&stat.replace('\n', " ").to_lowercase(), parser))
        .collect()
}

/// Rewrites "Non-Unique Jewels cause ... in a Large Radius to ..." as the equivalent jewel line.
fn parse_granted(line: &str, parser: &ModParser) -> Option<(String, Func)> {
    let rest = line.strip_prefix("non-unique jewels cause ")?;
    let (effect, tail) = rest.split_once(" in a ")?;
    let (label, tail) = tail.split_once(" radius ")?;
    let label = format!("{}{}", label[..1].to_uppercase(), &label[1..]);
    let jewel_line = if effect == "small and notable passive skills" {
        format!("passive skills in radius {}", tail.strip_prefix("to ")?)
    } else {
        let converted = tail.strip_prefix("to be transformed")?;
        format!("{effect} in radius are transformed{converted}")
    };
    Some((label, parse(&jewel_line, parser)?))
}

/// Whether a line of a jewel changes passive nodes: the nodes in its radius, or the nodes that a
/// timeless jewel conquers.
pub(in crate::calc) fn is_jewel_line(line: &str, parser: &ModParser) -> bool {
    parse(line, parser).is_some() || Conquest::from_lines(&[line.to_owned()]).is_some()
}

/// Parses the radius functions of the item lines. Some lines wrap onto the next line.
fn parse_lines(lines: &[String], parser: &ModParser) -> Vec<Func> {
    let mut funcs = Vec::new();
    let mut index = 0;
    while let Some(line) = lines.get(index) {
        index += 1;
        if let Some(func) = parse(line, parser) {
            funcs.push(func);
        } else if let Some(next) = lines.get(index)
            && let Some(func) = parse(&format!("{line} {next}"), parser)
        {
            funcs.push(func);
            index += 1;
        }
    }
    funcs
}

/// Returns `true` when "also grant" modifiers apply to a node kind.
const fn grants_to(kind: NodeKind, sockets: bool) -> bool {
    match kind {
        NodeKind::Keystone | NodeKind::ClassStart | NodeKind::AscendancyStart => false,
        NodeKind::JewelSocket => sockets,
        _ => true,
    }
}

/// Sums the plain base modifiers of a stat (`modList:Sum("BASE", nil, stat)`).
fn sum_base(mods: &[Mod], stat: &str) -> f64 {
    mods.iter()
        .filter(|m| m.name == stat && m.mod_type == ModType::Base && m.tags.is_empty())
        .filter_map(|m| m.value.as_number())
        .sum()
}

fn per_stat_mod(per: &PerStat, total: f64, source: &str) -> Mod {
    let mut m = Mod::number(per.dest, per.mod_type, (total * per.factor).floor());
    m.flags = per.flags;
    m.with_source(source)
}

/// Moves the modifiers of the listed stats to another stat (`getSimpleConv`).
fn convert(conv: &Convert, base: &[Mod], is_tattoo: bool, out: &mut Vec<Mod>) {
    for source in conv.sources {
        let attribute = matches!(*source, "Str" | "Dex" | "Int");
        // Tattoos keep their attributes.
        if is_tattoo && attribute {
            continue;
        }
        for m in base.iter().filter(|m| {
            m.name == *source && (m.mod_type == conv.mod_type || m.mod_type == conv.source_type)
        }) {
            let Some(value) = m.value.as_number() else {
                continue;
            };
            if conv.remove {
                let mut removed = m.clone();
                removed.value = ModValue::Number(-value);
                out.push(removed);
            }
            let mut moved = m.clone();
            conv.dest.clone_into(&mut moved.name);
            moved.mod_type = conv.mod_type;
            moved.value = ModValue::Number(conv.factor.map_or(value, |f| (value * f).floor()));
            out.push(moved);
        }
    }
}
