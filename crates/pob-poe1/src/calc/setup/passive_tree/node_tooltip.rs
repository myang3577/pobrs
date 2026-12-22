//! What the tooltip of a passive node shows besides its text (`PassiveTreeView.lua:1458-1660`):
//! the lines that the parser does not support, the threshold jewels that a socket supports, and
//! the skills that a node grants.

use std::collections::HashMap;

use pob_core::build_xml::TreeSpec;
use pob_core::mod_db::{Mod, ModValue};
use pob_core::tree_annotations::{self, NodeGrantedSkill, ThresholdSocket};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::jewel_radius::{TreeGeometry, jewel_ring};
use super::node_mods::spec_node_mods;
use super::timeless::Conquests;
use crate::calc::setup::effect_names::support_effects;
use crate::calc::setup::granted_skills::entry_skill;
use crate::mod_parser::ModParser;

/// Radius of `node.nodesInRadius[2]`, which the threshold line reads.
const THRESHOLD_RADIUS: &str = "Medium";

/// Indexes of the entries of `stats` that upstream shows in red: a line that does not parse
/// completely, also when joined with the lines after it (`PassiveTree.lua:855-898`). A line that
/// a joined parse uses is supported. An entry with line breaks is red when one of its lines is.
#[must_use]
pub fn unsupported_stat_lines(stats: &[String], parser: &ModParser) -> Vec<usize> {
    let lines: Vec<(usize, &str)> = stats
        .iter()
        .enumerate()
        .flat_map(|(index, stat)| stat.lines().map(move |line| (index, line)))
        .collect();
    let mut red = Vec::new();
    let mut start = 0;
    while let Some(&(index, line)) = lines.get(start) {
        let mut next = start + 1;
        if !parser.parse_line(line).is_complete() {
            let mut combined = line.to_owned();
            let joined = lines[next..].iter().position(|&(_, tail)| {
                combined.push(' ');
                combined.push_str(tail);
                parser.parse_line(&combined).is_complete()
            });
            match joined {
                Some(offset) => next += offset + 1,
                None => red.push(index),
            }
        }
        start = next;
    }
    red.dedup();
    red
}

/// The tree sockets that support threshold jewels, from the final modifiers of the nodes in their
/// medium radius (`PassiveTreeView.lua:1460-1477`). `final_mods` holds the nodes that the
/// calculation builds. The other nodes have the modifiers of the spec.
pub(super) fn threshold_sockets(
    (tree, spec): (&PassiveTreeData, &TreeSpec),
    geometry: &TreeGeometry,
    final_mods: &HashMap<u32, Vec<Mod>>,
    (conquests, data, parser): (&Conquests, &GameDataBundle, &ModParser),
) -> Vec<ThresholdSocket> {
    let Some(ring) = jewel_ring(data, tree, THRESHOLD_RADIUS, &[]) else {
        return Vec::new();
    };
    // Sockets share most of the nodes in their radius, so each node parses once.
    let mut parsed: HashMap<u32, Vec<Mod>> = HashMap::new();
    let mut node_mods = |node: &TreeNode| {
        if let Some(mods) = final_mods.get(&node.id) {
            return mods.clone();
        }
        let mods = parsed.entry(node.id).or_insert_with(|| {
            mastery_effect_mods(tree, spec, node, parser)
                .unwrap_or_else(|| spec_node_mods(node, spec, conquests, data, parser))
        });
        mods.clone()
    };
    let sockets = tree
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::JewelSocket);
    let sockets: Vec<(u32, Vec<Mod>)> = sockets
        .map(|socket| {
            let in_radius = geometry.nodes_in_radius(tree, socket.id, ring);
            let nodes = in_radius.into_iter().filter_map(|id| tree.node(id));
            (socket.id, nodes.flat_map(&mut node_mods).collect())
        })
        .collect();
    tree_annotations::threshold_sockets(sockets)
}

/// The modifiers of the selected effect of an allocated mastery, which upstream gives the node.
fn mastery_effect_mods(
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    node: &TreeNode,
    parser: &ModParser,
) -> Option<Vec<Mod>> {
    let overridden = spec.overrides.iter().any(|over| over.node_id == node.id);
    if node.kind != NodeKind::Mastery || overridden || !spec.nodes.contains(&node.id) {
        return None;
    }
    let (_, effect) = spec.mastery_effects.iter().find(|(id, _)| *id == node.id)?;
    let stats = tree.mastery_effect_stats(*effect)?;
    Some(parser.parse_stats_strings(stats, &format!("Tree:{}", node.name)))
}

/// The skills of the `ExtraSkill` and `ExtraSupport` modifiers of the stat lines of a node
/// (`PassiveTreeView.lua:1640-1660`) or of an item (`ItemsTab.lua:4790-4826`). The level is 1 when
/// the modifier has none.
#[must_use]
pub fn node_granted_skills(
    data: &GameDataBundle,
    stats: &[String],
    parser: &ModParser,
) -> Vec<NodeGrantedSkill> {
    parser
        .parse_stats_strings(stats, "Tree")
        .iter()
        .filter_map(|m| {
            let ModValue::ListEntry(fields) = &m.value else {
                return None;
            };
            let skill = match m.name.as_str() {
                "ExtraSkill" => entry_skill(data, fields)?,
                "ExtraSupport" => match fields.get("name") {
                    Some(ModValue::Text(name)) => *support_effects(data, name).first()?,
                    _ => entry_skill(data, fields)?,
                },
                _ => return None,
            };
            let level = fields.get("level").and_then(ModValue::as_number);
            Some(NodeGrantedSkill {
                skill_id: skill.id.clone(),
                level: level_of(level),
            })
        })
        .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Skill levels are small and positive."
)]
fn level_of(level: Option<f64>) -> u32 {
    level.unwrap_or(1.0).max(1.0).round() as u32
}
