//! Builds graph passives, image-only nodes, and groups from the `.psg` graph and `PoE` 2 game
//! tables, matching upstream `Export/Scripts/passivetree.lua:731-1175`.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::item::escape_ggg_string;
use pob_game_files::{DatRow, GraphGroup, GraphNode, PassiveGraph};

use super::super::super::{NodeKind, TreeGroup, TreeImageNode, TreeNode, VariantRequirement};
use super::super::graph::{self, Graph, nonempty};
use super::node_details::{
    build_node_stats, build_switch_options, build_variants, read_constraints,
    replacement_jewel_overlays, resolve_overlay,
};
use super::tables::TreeTables;
use crate::extract::tables::{col_bool, col_key, col_key_list, col_str};

/// Fishing nodes whose `[DNT]` names upstream keeps (`passivetree.lua:747`).
const ALLOWED_DNT_NAMES: &[&str] = &[
    "[DNT] Kite Fisher",
    "[DNT] Troller",
    "[DNT] Spearfisher",
    "[DNT] Angler",
    "[DNT] Whaler",
];

/// Lessons in War node ID whose connected blank notables are preview nodes
/// (`passivetree.lua:1169-1175`).
const LESSONS_IN_WAR_ID: u32 = 635;

/// Ascendancy group membership and start node ID for arc placement.
#[derive(Default)]
pub(super) struct AscendancyGroupInfo {
    pub(super) start_id: Option<u32>,
    pub(super) groups: BTreeSet<u32>,
}

/// Main-tree coordinate bounds before ascendancy placement.
#[derive(Default)]
pub(super) struct Bounds {
    pub(super) min_x: f64,
    pub(super) max_x: f64,
    pub(super) min_y: f64,
    pub(super) max_y: f64,
}

impl Bounds {
    fn include(&mut self, x: f64, y: f64) {
        self.min_x = self.min_x.min(x);
        self.max_x = self.max_x.max(x);
        self.min_y = self.min_y.min(y);
        self.max_y = self.max_y.max(y);
    }

    pub(super) fn span(&self) -> f64 {
        (self.max_x - self.min_x).max(self.max_y - self.min_y)
    }
}

pub(super) struct BuiltGraph {
    pub(super) nodes: Vec<TreeNode>,
    pub(super) image_nodes: Vec<TreeImageNode>,
    pub(super) groups: BTreeMap<u32, TreeGroup>,
    pub(super) ascendancy_groups: BTreeMap<String, AscendancyGroupInfo>,
    pub(super) orbits_max: BTreeMap<u32, u32>,
    pub(super) bounds: Bounds,
}

#[derive(Default)]
struct BuildAcc {
    graph: Graph,
    images: BTreeMap<u32, TreeImageNode>,
    groups: BTreeMap<u32, TreeGroup>,
    ascendancy_groups: BTreeMap<String, AscendancyGroupInfo>,
    orbits_max: BTreeMap<u32, u32>,
    bounds: Bounds,
}

pub(super) fn build_graph(
    psg: &PassiveGraph,
    tables: &TreeTables,
    replacements: &BTreeMap<String, String>,
) -> Result<BuiltGraph, String> {
    let mut acc = BuildAcc::default();
    for (idx, psg_group) in psg.groups.iter().enumerate() {
        let group_id = u32::try_from(idx + 1).map_err(|err| err.to_string())?;
        process_group(&mut acc, group_id, psg_group, tables, replacements)?;
    }

    let mut nodes = acc.graph.finish();
    mark_lessons_in_war_previews(&mut nodes);
    Ok(BuiltGraph {
        nodes,
        image_nodes: acc.images.into_values().collect(),
        groups: acc.groups,
        ascendancy_groups: acc.ascendancy_groups,
        orbits_max: acc.orbits_max,
        bounds: acc.bounds,
    })
}

fn process_group(
    acc: &mut BuildAcc,
    group_id: u32,
    psg_group: &GraphGroup,
    tables: &TreeTables,
    replacements: &BTreeMap<String, String>,
) -> Result<(), String> {
    let mut group_is_ascendancy = false;
    let mut group_orbits = BTreeSet::new();
    let mut group_nodes = Vec::new();
    let mut included_any = false;

    for passive in &psg_group.nodes {
        let Some(row) = tables.passive_row(passive.id) else {
            continue;
        };
        if !keep_passive(row)? {
            continue;
        }
        if !record_ascendancy_membership(
            acc,
            group_id,
            passive.id,
            row,
            tables,
            &mut group_is_ascendancy,
        )? {
            continue;
        }

        included_any = true;
        group_orbits.insert(passive.orbit);
        let max_pos = acc.orbits_max.entry(passive.orbit).or_insert(1);
        *max_pos = (*max_pos).max(passive.orbit_index);

        if col_bool(row, "IsOnlyImage")? {
            insert_image_node(acc, group_id, passive, row, tables)?;
            continue;
        }
        let node = build_node(passive, group_id, row, tables, replacements)?;
        group_nodes.push(passive.id);
        acc.graph.insert(node, false);
    }

    if included_any {
        acc.groups.insert(
            group_id,
            TreeGroup {
                id: group_id,
                x: round_two(f64::from(psg_group.x)),
                y: round_two(f64::from(psg_group.y)),
                orbits: group_orbits.into_iter().collect(),
                nodes: group_nodes,
                background: None,
            },
        );
        if !group_is_ascendancy {
            acc.bounds
                .include(f64::from(psg_group.x), f64::from(psg_group.y));
        }
    }
    Ok(())
}

fn record_ascendancy_membership(
    acc: &mut BuildAcc,
    group_id: u32,
    passive_id: u32,
    row: DatRow<'_>,
    tables: &TreeTables,
    group_is_ascendancy: &mut bool,
) -> Result<bool, String> {
    let Some(asc_key) = col_key(row, "Ascendancy")? else {
        return Ok(true);
    };
    *group_is_ascendancy = true;
    let Some(asc_row) = tables.ascendancy.row(asc_key) else {
        return Ok(false);
    };
    let asc_name = col_str(asc_row, "Name")?;
    if asc_name.starts_with("[DNT") || col_bool(asc_row, "isDisabled")? {
        return Ok(false);
    }
    let entry = acc.ascendancy_groups.entry(asc_name).or_default();
    if col_bool(row, "AscendancyStart")? {
        entry.start_id = Some(passive_id);
    }
    entry.groups.insert(group_id);
    Ok(true)
}

fn insert_image_node(
    acc: &mut BuildAcc,
    group_id: u32,
    passive: &GraphNode,
    row: DatRow<'_>,
    tables: &TreeTables,
) -> Result<(), String> {
    if let Some(image) = tables.mastery_effect_image(row)? {
        let constraints = read_constraints(row, tables)?;
        acc.images.insert(
            passive.id,
            TreeImageNode {
                id: passive.id,
                group_id,
                orbit: passive.orbit,
                orbit_index: passive.orbit_index,
                image,
                unlock_nodes: constraints.unlock_nodes,
            },
        );
    }
    Ok(())
}

fn round_two(value: f64) -> f64 {
    (value * 100.0 + 0.5).floor() / 100.0
}

fn keep_passive(row: DatRow<'_>) -> Result<bool, String> {
    let name = col_str(row, "Name")?;
    if name.is_empty() {
        return Ok(false);
    }
    Ok(!name.starts_with("[DNT") || ALLOWED_DNT_NAMES.contains(&name.as_str()))
}

fn classify_node(row: DatRow<'_>, asc_key: Option<usize>) -> Result<NodeKind, String> {
    if !col_key_list(row, "ClassStart")?.is_empty() {
        Ok(NodeKind::ClassStart)
    } else if col_bool(row, "AscendancyStart")? {
        Ok(NodeKind::AscendancyStart)
    } else if col_bool(row, "JewelSocket")? && asc_key.is_none() {
        Ok(NodeKind::JewelSocket)
    } else if col_bool(row, "Keystone")? {
        Ok(NodeKind::Keystone)
    } else if col_bool(row, "Notable")? {
        Ok(NodeKind::Notable)
    } else {
        Ok(NodeKind::Normal)
    }
}

fn build_node(
    passive: &GraphNode,
    group_id: u32,
    row: DatRow<'_>,
    tables: &TreeTables,
    replacements: &BTreeMap<String, String>,
) -> Result<TreeNode, String> {
    let asc_key = col_key(row, "Ascendancy")?;
    let asc_row = asc_key.and_then(|key| tables.ascendancy.row(key));
    let asc_name = asc_row.map(|asc| col_str(asc, "Name")).transpose()?;
    let is_asc_start = col_bool(row, "AscendancyStart")?;
    let is_notable = col_bool(row, "Notable")?;
    let is_jewel_socket = col_bool(row, "JewelSocket")?;

    let raw_name = col_str(row, "Name")?;
    let name = if is_asc_start {
        asc_name
            .clone()
            .unwrap_or_else(|| escape_ggg_string(&raw_name))
    } else {
        escape_ggg_string(&raw_name)
    };

    let mut node = graph::node(passive.id, name, classify_node(row, asc_key)?);
    node.ascendancy_name.clone_from(&asc_name);
    node.group_id = Some(group_id);
    node.orbit = Some(passive.orbit);
    node.orbit_index = Some(passive.orbit_index);
    node.string_id = nonempty(Some(col_str(row, "Id")?));
    node.icon = tables.passive_icon(row)?;
    node.flavor_text = flavor_text(&col_str(row, "FlavourText")?);
    node.contain_jewel_socket = asc_key.is_some() && is_jewel_socket;
    node.active_effect_image = tables.mastery_effect_image(row)?;
    node.multiple_choice = col_bool(row, "MultipleChoice")?;
    node.multiple_choice_option = col_bool(row, "MultipleChoiceOption")?;
    node.free_allocate = col_bool(row, "FreeAllocate")?;
    node.apply_to_armour = col_bool(row, "ApplyToArmour?")?;
    node.hide_connection = col_bool(row, "DuelistMultiChoice")?;
    node.only_weapon_set = col_bool(row, "onlyWeaponSet")?;
    node.recipe = tables.anoint_recipe(row.index())?;

    let constraints = read_constraints(row, tables)?;
    if !constraints.unlock_nodes.is_empty() || constraints.variant_requirement.is_some() {
        node.connection_art = Some("CharacterPlanned".to_owned());
    }
    node.unlock_nodes = constraints.unlock_nodes;
    node.unlock_ascendancy = constraints.unlock_ascendancy;
    node.variant_requirement = constraints.variant_requirement;

    node.node_overlay = resolve_overlay(row, asc_row, is_notable, is_jewel_socket, tables)?;
    node.quest_reward = tables.quest_reward_by_passive.contains_key(&row.index());
    node.quest_flag = !node.quest_reward && col_key(row, "QuestFlag")?.is_some();
    node.stats = build_node_stats(row, tables)?;
    node.variants = build_variants(row, tables)?;
    node.options = build_switch_options(row, asc_name.as_deref(), tables, replacements)?;
    if is_jewel_socket {
        node.replacement_overlays =
            replacement_jewel_overlays(asc_name.as_deref(), tables, replacements)?;
    }

    for conn in &passive.connections {
        node.out_edges.push(conn.to);
        if conn.orbit != 0 {
            node.connection_orbits.insert(conn.to, conn.orbit);
        }
    }
    Ok(node)
}

fn mark_lessons_in_war_previews(nodes: &mut [TreeNode]) {
    let Some(lessons) = nodes.iter().find(|node| node.id == LESSONS_IN_WAR_ID) else {
        return;
    };
    let targets: BTreeSet<u32> = lessons.out_edges.iter().copied().collect();
    for node in nodes {
        if targets.contains(&node.id)
            && node
                .string_id
                .as_deref()
                .and_then(|id| id.strip_prefix("AscendancyDuelist1BlankNotable"))
                .is_some_and(|rest| rest.starts_with(|ch: char| ch.is_ascii_digit()))
        {
            node.variant_requirement = Some(VariantRequirement {
                node_id: LESSONS_IN_WAR_ID,
                effect_id: None,
            });
        }
    }
}

fn flavor_text(raw: &str) -> Vec<String> {
    if raw.is_empty() {
        return Vec::new();
    }
    raw.replace('\r', "")
        .split('\n')
        .map(str::to_owned)
        .collect()
}
