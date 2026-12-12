//! What the tooltip of a passive node shows besides its text (`PassiveTreeView.lua:1664-1680,
//! 1958-1975`): the lines that the parser does not support, the threshold jewels that a socket
//! supports, and the skills that a node grants.

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModValue};
use pob_core::tree_annotations::{self as annotations, NodeGrantedSkill};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::geometry::{TreeGeometry, fixed_radius_index};
use crate::mod_parser::{ParseResult, parse_mod};

/// Radius of `node.nodesInRadius[2]`, which the threshold line reads.
const THRESHOLD_RADIUS: &str = "Medium";

/// Parses the lines of a node like `PassiveTree:ProcessStats`: a line that does not parse
/// completely is joined with the lines after it. `on_line` gets the index of each line and its
/// result, or `None` when no join parses.
fn parse_node_lines(lines: &[&str], mut on_line: impl FnMut(usize, Option<ParseResult>)) {
    let mut start = 0;
    while let Some(&line) = lines.get(start) {
        let mut next = start + 1;
        let mut result = parse_mod(line);
        if !result.is_complete() {
            let mut combined = line.to_owned();
            let joined = lines[next..].iter().enumerate().find_map(|(offset, tail)| {
                combined.push(' ');
                combined.push_str(tail);
                let attempt = parse_mod(&combined);
                attempt.is_complete().then_some((offset, attempt))
            });
            if let Some((offset, attempt)) = joined {
                next += offset + 1;
                result = attempt;
            }
        }
        on_line(start, result.is_complete().then_some(result));
        start = next;
    }
}

/// Indexes of the entries of `stats` that upstream shows in red: a line that does not parse
/// completely, also when joined with the lines after it. A line that a joined parse uses is
/// supported. An entry with line breaks is red when one of its lines is.
#[must_use]
pub fn unsupported_stat_lines(stats: &[String]) -> Vec<usize> {
    let (owners, lines): (Vec<usize>, Vec<&str>) = stats
        .iter()
        .enumerate()
        .flat_map(|(index, stat)| stat.lines().map(move |line| (index, line)))
        .unzip();
    let mut red = Vec::new();
    parse_node_lines(&lines, |line, result| {
        if result.is_none() {
            red.push(owners[line]);
        }
    });
    red.dedup();
    red
}

fn node_mods(stats: &[String]) -> Vec<Mod> {
    let lines: Vec<&str> = stats.iter().flat_map(|stat| stat.lines()).collect();
    let mut mods = Vec::new();
    parse_node_lines(&lines, |_, result| {
        mods.extend(result.into_iter().flat_map(|r| r.mods));
    });
    mods
}

/// The threshold jewel attributes that each jewel socket supports, from the nodes in its medium
/// radius. Sockets that support none are left out.
#[must_use]
pub fn threshold_attributes(
    tree: &PassiveTreeData,
) -> BTreeMap<u32, Vec<annotations::ThresholdAttribute>> {
    let Some(radius) = fixed_radius_index(THRESHOLD_RADIUS) else {
        return BTreeMap::new();
    };
    let geometry = TreeGeometry::new(tree);
    let sockets = tree
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::JewelSocket);
    annotations::threshold_sockets(sockets.map(|socket| {
        let in_radius = geometry.nodes_in_radius(tree, socket.id, radius);
        let nodes = in_radius.into_iter().filter_map(|id| tree.node(id));
        (
            socket.id,
            nodes.flat_map(|node| node_mods(&node.stats)).collect(),
        )
    }))
}

/// The skills of the `ExtraSkill` modifiers of the stat lines of a node that a gem grants, at
/// level 1 as upstream shows them.
#[must_use]
pub fn node_granted_skills(data: &GameDataBundle, stats: &[String]) -> Vec<NodeGrantedSkill> {
    node_mods(stats)
        .iter()
        .filter(|m| m.name == "ExtraSkill")
        .filter_map(|m| match &m.value {
            ModValue::ListEntry(fields) => match fields.get("skillId")? {
                ModValue::Text(id) => Some(id),
                _ => None,
            },
            _ => None,
        })
        .filter(|id| data.gems.iter().any(|gem| &&gem.granted_effect_id == id))
        .map(|id| NodeGrantedSkill {
            skill_id: id.clone(),
            level: 1,
        })
        .collect()
}
