//! Maps the tagged `PoE` 1 export and upstream ascendancy fixes to the passive tree bundle.

mod ascendancies;
mod source;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use pob_core::Game;

use super::super::{
    GroupBackground, NodeKind, PassiveTreeData, RawPassiveTreeData, TreeAlternateAscendancy,
    TreeAscendancy, TreeClass, TreeGroup, TreeNode, layout,
};
use super::graph::{self, Graph, nonempty};
use super::{read_json, source::Group};
use source::{Class, Node, SourceTree};

pub(super) fn build(
    version: &str,
    commit: &str,
    data_src: &Path,
    input: &Path,
) -> Result<PassiveTreeData, String> {
    let mut source: SourceTree = read_json(input)?;
    ascendancies::Fixes::read(data_src)?.apply(version, &mut source)?;
    convert(version, commit, source)
}

fn convert(version: &str, commit: &str, source: SourceTree) -> Result<PassiveTreeData, String> {
    let (radii, slots) = layout::orbit_tables(Game::Poe1);
    if source.constants.orbit_radii != radii || source.constants.skills_per_orbit != slots {
        return Err(format!("tree {version} uses a different orbit layout"));
    }

    let mut graph = Graph::default();
    let mut members = BTreeSet::new();
    let mut mastery_effects = BTreeMap::new();
    for (id, node) in source.nodes {
        if id == "root" {
            continue;
        }
        let id = parse_id(&id)?;
        for effect in &node.mastery_effects {
            let known = mastery_effects
                .entry(effect.effect)
                .or_insert_with(|| effect.stats.clone());
            if *known != effect.stats {
                return Err(format!(
                    "mastery effect {} has different stats on node {id}",
                    effect.effect
                ));
            }
        }
        let proxy = node.is_proxy.enabled()
            || node
                .group
                .and_then(|id| source.groups.get(&id))
                .is_some_and(|group| group.is_proxy);
        graph.insert(convert_node(id, node)?, proxy);
        members.insert(id);
    }
    let nodes = graph.finish();
    let classes = source
        .classes
        .into_iter()
        .enumerate()
        .map(|(index, class)| convert_class(index, class, &nodes))
        .collect::<Result<_, _>>()?;
    let alternate_ascendancies = source
        .alternate_ascendancies
        .into_iter()
        .zip(1..)
        .map(|(asc, id)| TreeAlternateAscendancy {
            id,
            start_node: nodes
                .iter()
                .find(|node| {
                    node.kind == NodeKind::AscendancyStart
                        && node.ascendancy_name.as_deref() == Some(&asc.id)
                })
                .map(|node| node.id),
            upstream_id: asc.id,
            name: asc.name,
        })
        .collect();
    let groups = source
        .groups
        .into_iter()
        .map(|(id, group)| convert_group(id, group, &members))
        .collect::<Result<_, _>>()?;
    RawPassiveTreeData {
        game: Game::Poe1,
        tree_version: version.to_owned(),
        upstream_commit: commit.to_owned(),
        classes,
        alternate_ascendancies,
        groups,
        nodes,
        image_nodes: Vec::new(),
        attribute_options: Vec::new(),
        mastery_effects,
    }
    .try_into()
}

fn parse_id(text: &str) -> Result<u32, String> {
    text.parse()
        .map_err(|err| format!("invalid passive id {text:?}: {err}"))
}

fn parse_ids(ids: &[String]) -> Result<Vec<u32>, String> {
    ids.iter()
        .filter(|id| id.as_str() != "root")
        .map(|id| parse_id(id))
        .collect()
}

fn convert_node(id: u32, source: Node) -> Result<TreeNode, String> {
    let kind = kind(&source);
    let mut node = graph::node(id, source.name, kind);
    node.ascendancy_name = nonempty(source.ascendancy_name);
    node.class_start_index = source.class_start_index;
    node.group_id = source.group;
    node.orbit = source.orbit;
    node.orbit_index = source.orbit_index;
    node.out_edges = parse_ids(&source.out)?;
    node.in_edges = parse_ids(&source.r#in)?;
    node.stats = source
        .stats
        .ok_or_else(|| format!("node {id} has no stats field"))?;
    node.grant_passive_points = source.granted_passive_points;
    node.mastery_effect_ids = source
        .mastery_effects
        .iter()
        .map(|effect| effect.effect)
        .collect();
    node.multiple_choice_option = source.is_multiple_choice_option.enabled();
    node.recipe = source
        .recipe
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect();
    node.icon = nonempty(source.icon);
    node.inactive_icon = nonempty(source.inactive_icon);
    node.active_icon = nonempty(source.active_icon);
    node.active_effect_image = nonempty(source.active_effect_image);
    node.reminder_text = text_lines(source.reminder_text);
    node.flavor_text = text_lines(source.flavour_text);
    Ok(node)
}

fn kind(node: &Node) -> NodeKind {
    if node.class_start_index.is_some() {
        NodeKind::ClassStart
    } else if node.is_ascendancy_start.enabled() {
        NodeKind::AscendancyStart
    } else if node.is_mastery.enabled() {
        NodeKind::Mastery
    } else if node.is_jewel_socket.enabled() {
        NodeKind::JewelSocket
    } else if node.is_keystone.enabled() {
        NodeKind::Keystone
    } else if node.is_notable.enabled() {
        NodeKind::Notable
    } else {
        NodeKind::Normal
    }
}

fn text_lines(lines: Vec<String>) -> Vec<String> {
    let lines: Vec<_> = lines
        .into_iter()
        .map(|line| {
            let normalized = line.replace("\r\n", "\n");
            normalized
                .strip_suffix('\n')
                .unwrap_or(&normalized)
                .to_owned()
        })
        .collect();
    if lines.iter().any(|line| !line.is_empty()) {
        lines
    } else {
        Vec::new()
    }
}

fn convert_class(index: usize, class: Class, nodes: &[TreeNode]) -> Result<TreeClass, String> {
    let id = u32::try_from(index).map_err(|err| err.to_string())?;
    Ok(TreeClass {
        id,
        name: class.name,
        base_str: class.base_str,
        base_dex: class.base_dex,
        base_int: class.base_int,
        start_node: nodes
            .iter()
            .find(|node| node.class_start_index == Some(id))
            .map(|node| node.id),
        ascendancies: class
            .ascendancies
            .into_iter()
            .map(|asc| TreeAscendancy {
                id: asc.id,
                name: asc.name,
                internal_id: None,
                node_ascendancy: None,
                background: None,
            })
            .collect(),
        background: None,
    })
}

fn convert_group(id: u32, mut group: Group, members: &BTreeSet<u32>) -> Result<TreeGroup, String> {
    group.orbits.sort_unstable();
    group.orbits.dedup();
    let mut nodes = parse_ids(&group.nodes)?;
    nodes.retain(|node| members.contains(node));
    Ok(TreeGroup {
        id,
        x: group.x,
        y: group.y,
        orbits: group.orbits,
        nodes,
        background: group
            .background
            .filter(|bg| !bg.image.is_empty())
            .map(|bg| GroupBackground {
                image: bg.image,
                is_half_image: bg.is_half_image,
            }),
    })
}
