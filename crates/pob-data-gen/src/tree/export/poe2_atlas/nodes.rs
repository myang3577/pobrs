//! The nodes of the Atlas graph with the text of their `PassiveSkills` rows, their choices, and
//! their Atlas data.

use std::collections::{BTreeMap, BTreeSet};

use pob_game_files::{DatRow, PassiveGraph};

use super::super::super::atlas::AtlasNodeInfo;
use super::super::super::{NodeKind, NodeVariant, TreeNode};
use super::super::graph::{self, Graph, nonempty};
use super::graph::Placement;
use super::tables::{StatHolder, Tables, clean_text, text_lines};
use crate::assets::game_files::{key, keys, text};
use crate::extract::tables::{col_bool, col_int, col_uint};

/// The value columns of the stats of a `PassiveSkills` row, in the order of its `Stats` list.
const STAT_VALUE_COLUMNS: [&str; 7] = [
    "Stat1", "Stat2", "Stat3", "Stat4", "Stat5", "Stat6", "Stat7",
];

pub(super) struct BuiltNodes {
    pub(super) nodes: Vec<TreeNode>,
    pub(super) node_info: BTreeMap<u32, AtlasNodeInfo>,
}

pub(super) fn build_nodes(
    tables: &Tables,
    atlas_graph: &PassiveGraph,
    roots: &BTreeMap<u32, u32>,
    placements: BTreeMap<u32, Placement>,
) -> Result<BuiltNodes, String> {
    let root_ids: BTreeSet<u32> = atlas_graph.roots.iter().copied().collect();
    let mut nodes = Graph::default();
    let mut node_info = BTreeMap::new();
    for (id, placement) in placements {
        let row = tables.skill(id)?;
        let is_root = root_ids.contains(&id);
        if col_bool(row, "IsRootOfAtlas")? != is_root {
            return Err(format!(
                "atlas node {id}: IsRootOfAtlas disagrees with the graph roots"
            ));
        }
        let node = build_node(tables, id, row, is_root, &placement)
            .map_err(|err| format!("atlas node {id}: {err}"))?;
        let root = *roots
            .get(&id)
            .ok_or_else(|| format!("atlas node {id} has no root"))?;
        node_info.insert(id, node_data(tables, row, root)?);
        nodes.insert(node, placement.proxy);
    }
    Ok(BuiltNodes {
        nodes: nodes.finish(),
        node_info,
    })
}

fn build_node(
    tables: &Tables,
    id: u32,
    row: DatRow<'_>,
    is_root: bool,
    placement: &Placement,
) -> Result<TreeNode, String> {
    let kind = if is_root {
        NodeKind::ClassStart
    } else if col_bool(row, "Keystone")? {
        NodeKind::Keystone
    } else if col_bool(row, "Notable")? {
        NodeKind::Notable
    } else {
        NodeKind::Normal
    };
    let mut node = graph::node(id, clean_text(&text(row, "Name")?), kind);
    node.group_id = Some(placement.group_id);
    node.orbit = Some(placement.orbit);
    node.orbit_index = Some(placement.orbit_index);
    node.out_edges.clone_from(&placement.out);
    node.connection_orbits
        .clone_from(&placement.connection_orbits);
    let (stat_keys, values) = stats(row)?;
    node.stats = tables.stat_lines(StatHolder::Passive, &stat_keys, &values)?;
    node.icon = nonempty(Some(text(row, "Icon")?));
    node.flavor_text = text_lines(&text(row, "FlavourText")?);
    node.free_allocate = col_bool(row, "FreeAllocate")?;
    if let Some(variant_type) = key(row, "VariantType")? {
        node.variants = variants(tables, variant_type)?;
    }
    Ok(node)
}

/// The `Stats` keys of a `PassiveSkills` row and their values.
fn stats(row: DatRow<'_>) -> Result<(Vec<usize>, Vec<i32>), String> {
    let stat_keys = keys(row, "Stats")?;
    let values = STAT_VALUE_COLUMNS
        .iter()
        .take(stat_keys.len())
        .map(|column| col_int(row, column))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((stat_keys, values))
}

/// The choices of a variant node: each option is a `PassiveSkills` row, and a loadout saves its
/// `PassiveSkillNodeId`.
fn variants(tables: &Tables, variant_type: usize) -> Result<Vec<NodeVariant>, String> {
    let options = tables.variant_options(variant_type)?;
    let mut variants = Vec::with_capacity(options.len());
    for option in options {
        let name = clean_text(&text(option, "Name")?);
        if name.is_empty() {
            return Err(format!(
                "variant option {} has no name",
                text(option, "Id")?
            ));
        }
        let (stat_keys, values) = stats(option)?;
        variants.push(NodeVariant {
            effect_id: col_uint(option, "PassiveSkillNodeId")?,
            name,
            stats: tables.stat_lines(StatHolder::ChoiceOption, &stat_keys, &values)?,
            icon: nonempty(Some(text(option, "Icon")?)),
            reminder_text: Vec::new(),
        });
    }
    Ok(variants)
}

fn node_data(tables: &Tables, row: DatRow<'_>, root: u32) -> Result<AtlasNodeInfo, String> {
    let area_level = u32::try_from(col_int(row, "AreaLevel")?)
        .map_err(|err| format!("invalid atlas area level: {err}"))?;
    let requirement = key(row, "Requirement")?
        .map(|requirement| tables.client_string(requirement))
        .transpose()?
        .map(|requirement| clean_text(&requirement))
        .filter(|requirement| !requirement.is_empty());
    Ok(AtlasNodeInfo {
        root,
        area_level: (area_level > 0).then_some(area_level),
        requirement,
    })
}
