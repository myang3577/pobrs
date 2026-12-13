//! What the tooltip of a passive node shows besides its text (`PassiveTreeView.lua:1664-1680,
//! 1958-1975`): the lines that the parser does not support, the threshold jewels that a socket
//! supports, and the skills that a node grants.

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::mod_db::{Mod, ModDB, ModValue};
use pob_core::tree_annotations::{self as annotations, NodeGrantedSkill, ThresholdSocket};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::geometry::{TreeGeometry, fixed_radius_index};
use super::radius::RadiusJewels;
use super::{own_lines, switched_node};
use crate::calc::buffs::scale_in;
use crate::calc::skill::skill_named;
use crate::mod_parser::{ParseResult, parse_mod, parse_mod_with_source};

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
/// completely, also when joined with the lines after it, or that grants a skill that no gem has.
/// A line that a joined parse uses is supported. An entry with line breaks is red when one of its
/// lines is.
#[must_use]
pub fn unsupported_stat_lines(data: &GameDataBundle, stats: &[String]) -> Vec<usize> {
    let (owners, lines): (Vec<usize>, Vec<&str>) = stats
        .iter()
        .enumerate()
        .flat_map(|(index, stat)| stat.lines().map(move |line| (index, line)))
        .unzip();
    let mut red = Vec::new();
    parse_node_lines(&lines, |line, result| {
        let grants_unknown_skill = |result: &ParseResult| {
            result
                .mods
                .iter()
                .any(|m| m.name == "ExtraSkill" && granted_skill(data, m).is_none())
        };
        if result.as_ref().is_none_or(grants_unknown_skill) {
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

/// The tree sockets that support threshold jewels, from the final modifiers of the nodes in their
/// medium radius (`PassiveTreeView.lua:1664-1680`). `skipped` holds the nodes of the weapon set
/// that the build does not use, and `active` the sockets whose jewels have an effect.
pub(super) fn threshold_sockets(
    (doc, spec): (&BuildDocument, &TreeSpec),
    (tree, data): (&PassiveTreeData, &GameDataBundle),
    (skipped, active): (&BTreeSet<u32>, &BTreeSet<u32>),
    (small_percent, time_lost_radius_inc): (f64, f64),
) -> Vec<ThresholdSocket> {
    let Some(radius) = fixed_radius_index(THRESHOLD_RADIUS) else {
        return Vec::new();
    };
    let jewels = RadiusJewels::collect(
        doc,
        spec,
        (tree, data),
        (active, None),
        time_lost_radius_inc,
    );
    let allocated: BTreeSet<u32> = spec
        .nodes
        .iter()
        .filter(|id| !skipped.contains(id))
        .copied()
        .collect();
    let granted: BTreeSet<u32> = jewels
        .granted_nodes(tree, &allocated)
        .iter()
        .map(|node| node.id)
        .collect();
    // Upstream gives every modifier of a weapon set node a `WeaponSet` condition, which the
    // unconditional sum leaves out.
    let in_weapon_set = |id: u32| {
        spec.nodes.contains(&id) && spec.weapon_sets.values().any(|nodes| nodes.contains(&id))
    };
    let unscaled = ModDB::new();
    let node_mods = |node: &TreeNode| -> Vec<Mod> {
        if in_weapon_set(node.id) {
            return Vec::new();
        }
        let node = switched_node(doc, node);
        if !allocated.contains(&node.id) && !granted.contains(&node.id) {
            return node_mods(&own_lines((spec, tree), &node, None));
        }
        let effects = jewels.effects_for(&node, small_percent, data);
        let mut mods = node_mods(&own_lines((spec, tree), &node, effects.replacement));
        for (line, source) in &effects.lines {
            let result = parse_mod_with_source(line, source);
            mods.extend(
                result
                    .is_complete()
                    .then_some(result.mods)
                    .into_iter()
                    .flatten(),
            );
        }
        mods.into_iter()
            .map(|m| scale_in(&unscaled, m, effects.scale))
            .collect()
    };
    let geometry = TreeGeometry::new(tree);
    let sockets = tree
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::JewelSocket);
    annotations::threshold_sockets(sockets.map(|socket| {
        let in_radius = geometry.nodes_in_radius(tree, data, socket.id, radius);
        let nodes = in_radius.into_iter().filter_map(|id| tree.node(id));
        (socket.id, nodes.flat_map(node_mods).collect())
    }))
}

/// The skill of a gem that an `ExtraSkill` modifier grants, by its id or by its name.
fn granted_skill<'a>(data: &'a GameDataBundle, modifier: &Mod) -> Option<&'a SkillDef> {
    let ModValue::ListEntry(fields) = &modifier.value else {
        return None;
    };
    match (fields.get("skillId"), fields.get("skillName")) {
        (Some(ModValue::Text(id)), _) => data
            .gems
            .iter()
            .any(|gem| gem.granted_effect_id == *id)
            .then(|| data.skill_by_id(id))
            .flatten(),
        (_, Some(ModValue::Text(name))) => skill_named(data, name),
        _ => None,
    }
}

/// The skills of the `ExtraSkill` modifiers of the stat lines of a node that a gem grants, at
/// level 1 as upstream shows them.
#[must_use]
pub fn node_granted_skills(data: &GameDataBundle, stats: &[String]) -> Vec<NodeGrantedSkill> {
    node_mods(stats)
        .iter()
        .filter(|m| m.name == "ExtraSkill")
        .filter_map(|m| granted_skill(data, m))
        .map(|skill| NodeGrantedSkill {
            skill_id: skill.id.clone(),
            level: 1,
        })
        .collect()
}
