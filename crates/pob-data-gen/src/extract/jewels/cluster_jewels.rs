//! Extracts `PoE` 1 cluster jewel base definitions, enchantment skills, and special skills from
//! game files, matching upstream `Export/Scripts/cluster.lua`.

use std::collections::{BTreeMap, HashMap};

use pob_core::Game::Poe1;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use crate::extract::descriptions::{
    csd::StatDescriptorTable,
    csd_format::{StatRange, describe_stats},
    poe1_granted::Poe1ExtraLookups,
};
use crate::extract::tables::{
    col_bool, col_int, col_int_list, col_key, col_key_list, col_str, read_table,
};
use crate::game_data::{ClusterJewelDef, ClusterJewelSkillDef, ClusterSpecialSkills};

/// Extracts all `PoE` 1 cluster jewel definitions from an open game install.
///
/// # Errors
///
/// Returns an error if any required `.datc64` or `.csd` file is missing or malformed.
pub(crate) fn extract_cluster_jewels(
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<Vec<ClusterJewelDef>, String> {
    let table = |name| read_table(files, schema, Poe1, name);
    let jewels_table = table("PassiveTreeExpansionJewels")?;
    let sizes_table = table("PassiveTreeExpansionJewelSizes")?;
    let skills_table = table("PassiveTreeExpansionSkills")?;
    let passives_table = table("PassiveSkills")?;
    let base_items = table("BaseItemTypes")?;
    let tags_table = table("Tags")?;
    let stats_table = table("Stats")?;

    let (lookups, descriptors) = Poe1ExtraLookups::load_with_csd(
        files,
        schema,
        &base_items,
        "Metadata/StatDescriptions/passive_skill_stat_descriptions.csd",
    )?;

    let mut skills_by_size: HashMap<usize, BTreeMap<String, ClusterJewelSkillDef>> = HashMap::new();
    for skill_row in skills_table.rows() {
        let Some(size_key) = col_key(skill_row, "JewelSize")? else {
            continue;
        };
        let node_key = col_key(skill_row, "Node")?.ok_or("cluster skill missing Node")?;
        let tag_key = col_key(skill_row, "Tag")?.ok_or("cluster skill missing Tag")?;
        let node_row = passives_table.row(node_key).ok_or_else(|| {
            format!("cluster skill references missing PassiveSkills row {node_key}")
        })?;
        let tag_row = tags_table
            .row(tag_key)
            .ok_or_else(|| format!("cluster skill references missing Tags row {tag_key}"))?;
        let skill = build_skill(
            node_row,
            &col_str(tag_row, "Id")?,
            &stats_table,
            &descriptors,
            &lookups,
        )?;
        skills_by_size
            .entry(size_key)
            .or_default()
            .insert(skill.id.clone(), skill);
    }

    let mut entries: Vec<(usize, ClusterJewelDef)> = Vec::new();
    for jewel_row in jewels_table.rows() {
        let base_key =
            col_key(jewel_row, "BaseItemType")?.ok_or("cluster jewel missing BaseItemType")?;
        let size_key = col_key(jewel_row, "Size")?.ok_or("cluster jewel missing Size")?;
        let base_row = base_items.row(base_key).ok_or_else(|| {
            format!("cluster jewel references missing BaseItemTypes row {base_key}")
        })?;
        let size_row = sizes_table
            .row(size_key)
            .ok_or_else(|| format!("cluster jewel references missing size row {size_key}"))?;
        let base_name = col_str(base_row, "Name")?;
        let size = col_str(size_row, "Id")?;
        let (max_notables, max_sockets) = cluster_limits(&size)?;
        let byte = |column| small_int(jewel_row, column, &base_name);
        let (min_nodes, max_nodes) = (byte("MinNodes")?, byte("MaxNodes")?);
        let total_indices = byte("TotalIndicies")?;
        let indices = |column| ring_indices(jewel_row, column, &base_name);
        let small_indices = indices("SmallIndicies")?;
        let notable_indices = indices("NotableIndicies")?;
        let socket_indices = indices("SocketIndicies")?;
        let skills = skills_by_size
            .get(&size_key)
            .map_or_else(Vec::new, |map| map.values().cloned().collect());
        let size_index =
            u8::try_from(size_key).map_err(|err| format!("invalid Size of {base_name}: {err}"))?;
        entries.push((
            size_key,
            ClusterJewelDef {
                base_name,
                size,
                min_nodes,
                max_nodes,
                max_notables,
                max_sockets,
                size_index,
                small_indices,
                notable_indices,
                socket_indices,
                total_indices,
                skills,
            },
        ));
    }
    entries.sort_by(|(sa, a), (sb, b)| sa.cmp(sb).then_with(|| a.base_name.cmp(&b.base_name)));
    Ok(entries.into_iter().map(|(_, jewel)| jewel).collect())
}

/// Extracts the notables and keystones that `PoE` 1 cluster jewels add, from
/// `PassiveTreeExpansionSpecialSkills`.
///
/// # Errors
///
/// Returns an error if a table is missing or a row names a missing passive.
pub(super) fn extract_cluster_special_skills(
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<ClusterSpecialSkills, String> {
    let special_skills = read_table(files, schema, Poe1, "PassiveTreeExpansionSpecialSkills")?;
    let passives = read_table(files, schema, Poe1, "PassiveSkills")?;
    let mut tables = ClusterSpecialSkills::default();
    for row in special_skills.rows() {
        let node_key = col_key(row, "Node")?.ok_or("cluster special skill missing Node")?;
        let node = passives.row(node_key).ok_or_else(|| {
            format!("cluster special skill references missing PassiveSkills row {node_key}")
        })?;
        let name = col_str(node, "Name")?;
        if col_bool(node, "Notable")? {
            let stat = col_key(row, "Stat")?.ok_or("cluster special skill missing Stat")?;
            // Upstream writes the 1-based Lua row.
            let order = u32::try_from(stat + 1)
                .map_err(|err| format!("invalid Stat of cluster notable {name}: {err}"))?;
            tables.notable_sort_order.insert(name, order);
        } else if col_bool(node, "Keystone")? {
            tables.keystones.push(name);
        }
    }
    Ok(tables)
}

/// An `Int` cell of a cluster jewel that fits in a byte.
fn small_int(row: DatRow<'_>, column: &str, base_name: &str) -> Result<u8, String> {
    u8::try_from(col_int(row, column)?)
        .map_err(|err| format!("invalid {column} of {base_name}: {err}"))
}

/// The ring positions of an `Int[]` cell of a cluster jewel.
fn ring_indices(row: DatRow<'_>, column: &str, base_name: &str) -> Result<Vec<u8>, String> {
    col_int_list(row, column)?
        .into_iter()
        .map(|index| {
            u8::try_from(index).map_err(|err| format!("invalid {column} of {base_name}: {err}"))
        })
        .collect()
}

fn cluster_limits(size: &str) -> Result<(u8, u8), String> {
    match size {
        "Small" => Ok((1, 0)),
        "Medium" => Ok((2, 1)),
        "Large" => Ok((3, 2)),
        other => Err(format!("unknown cluster jewel size '{other}'")),
    }
}

fn build_skill(
    node_row: DatRow<'_>,
    tag: &str,
    stats_table: &DatTable,
    descriptors: &StatDescriptorTable,
    lookups: &Poe1ExtraLookups,
) -> Result<ClusterJewelSkillDef, String> {
    let id = col_str(node_row, "Id")?;
    let raw_name = col_str(node_row, "Name")?;
    let name = if tag.contains("old_do_not_use") {
        format!("{raw_name} (Legacy)")
    } else {
        raw_name
    };
    let mut stat_map = HashMap::new();
    for (idx, stat_key) in col_key_list(node_row, "Stats")?.into_iter().enumerate() {
        let Some(stat_row) = stats_table.row(stat_key) else {
            continue;
        };
        let stat_id = col_str(stat_row, "Id")?;
        let value = f64::from(col_int(node_row, &format!("Stat{}", idx + 1))?);
        stat_map.insert(
            stat_id,
            StatRange {
                min: value,
                max: value,
            },
        );
    }
    let described = describe_stats(descriptors, &stat_map, &lookups.formatters);
    let enchant = described
        .lines
        .iter()
        .map(|line| format!("Added Small Passive Skills grant: {line}"))
        .collect();
    Ok(ClusterJewelSkillDef {
        id,
        name,
        tag: tag.to_owned(),
        stats: described.lines,
        enchant,
    })
}
