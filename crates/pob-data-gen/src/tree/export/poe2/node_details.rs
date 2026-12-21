//! Node overlays, unlock/variant constraints, stats, variants, and class/ascendancy switch
//! options for the `PoE` 2 passive skill tree exporter.

use std::collections::BTreeMap;

use pob_core::item::escape_ggg_string;
use pob_game_files::DatRow;

use super::super::super::{NodeOverlay, NodeVariant, SwitchOption, VariantRequirement};
use super::tables::TreeTables;
use crate::extract::tables::{col_bool, col_int, col_key, col_key_list, col_str, col_uint};

pub(super) struct NodeConstraints {
    pub(super) unlock_nodes: Vec<u32>,
    pub(super) unlock_ascendancy: Option<String>,
    pub(super) variant_requirement: Option<VariantRequirement>,
}

/// The jewel socket frame of the ascendancy `asc` (`UIArt.JewelFrame`), if it has one.
fn jewel_frame_overlay(
    asc: DatRow<'_>,
    tables: &TreeTables,
) -> Result<Option<NodeOverlay>, String> {
    let jewel_frame = col_key(asc, "UIArt")?
        .and_then(|key| tables.ui_art.row(key))
        .map(|row| col_key(row, "JewelFrame"))
        .transpose()?
        .flatten();
    jewel_frame
        .map(|key| tables.frame_overlay(key))
        .transpose()
        .map(Option::flatten)
}

fn ascendancy_overlay(
    asc: DatRow<'_>,
    is_notable: bool,
    is_jewel_socket: bool,
    tables: &TreeTables,
) -> Result<Option<NodeOverlay>, String> {
    if is_jewel_socket {
        return jewel_frame_overlay(asc, tables);
    }
    let asc_name = col_str(asc, "Name")?;
    let size = if is_notable { "Large" } else { "Small" };
    Ok(Some(NodeOverlay {
        alloc: format!("{asc_name}Frame{size}Allocated"),
        path: format!("{asc_name}Frame{size}CanAllocate"),
        unalloc: format!("{asc_name}Frame{size}Normal"),
    }))
}

pub(super) fn resolve_overlay(
    row: DatRow<'_>,
    asc_row: Option<DatRow<'_>>,
    is_notable: bool,
    is_jewel_socket: bool,
    tables: &TreeTables,
) -> Result<Option<NodeOverlay>, String> {
    let base = match asc_row {
        Some(asc) => ascendancy_overlay(asc, is_notable, is_jewel_socket, tables)?,
        None => None,
    };
    let frame_art = if tables.quest_reward_by_passive.contains_key(&row.index()) {
        let art_id = if col_key(row, "VariantType")?.is_some() {
            "BonusMultiChoice"
        } else {
            "Bonus"
        };
        tables.frame_art_by_id.get(art_id).copied()
    } else {
        col_key(row, "FrameArt")?
    };
    let custom = frame_art
        .map(|key| tables.frame_overlay(key))
        .transpose()?
        .flatten();
    Ok(custom.or(base))
}

/// The jewel socket frame of the ascendancy that replaces `asc_name`, keyed by its name
/// (upstream `passivetree.lua:1017-1036`). A replacing ascendancy without a jewel frame has none.
pub(super) fn replacement_jewel_overlays(
    asc_name: Option<&str>,
    tables: &TreeTables,
    replacements: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, NodeOverlay>, String> {
    let mut overlays = BTreeMap::new();
    let Some(replacement) = asc_name.and_then(|name| replacements.get(name)) else {
        return Ok(overlays);
    };
    for asc in tables.ascendancy.rows() {
        if col_str(asc, "Name")? == *replacement {
            if let Some(overlay) = jewel_frame_overlay(asc, tables)? {
                overlays.insert(replacement.clone(), overlay);
            }
            break;
        }
    }
    Ok(overlays)
}

pub(super) fn read_constraints(
    row: DatRow<'_>,
    tables: &TreeTables,
) -> Result<NodeConstraints, String> {
    let constraint_keys = col_key_list(row, "ConstraintNode")?;
    if constraint_keys.is_empty() {
        return Ok(NodeConstraints {
            unlock_nodes: Vec::new(),
            unlock_ascendancy: None,
            variant_requirement: None,
        });
    }
    if col_bool(row, "DuelistMultiChoice2")? {
        return Ok(NodeConstraints {
            unlock_nodes: Vec::new(),
            unlock_ascendancy: None,
            variant_requirement: Some(read_variant_requirement(constraint_keys[0], tables)?),
        });
    }

    let unlock_ascendancy = col_key(row, "AscendancyUnlock")?
        .and_then(|asc_key| tables.ascendancy.row(asc_key))
        .map(|asc| col_str(asc, "Name"))
        .transpose()?;
    let mut unlock_nodes = Vec::with_capacity(constraint_keys.len());
    for key in constraint_keys {
        if let Some(ref_row) = tables.passive_skills.row(key) {
            unlock_nodes.push(col_uint(ref_row, "PassiveSkillNodeId")?);
        }
    }
    Ok(NodeConstraints {
        unlock_nodes,
        unlock_ascendancy,
        variant_requirement: None,
    })
}

fn read_variant_requirement(
    first_key: usize,
    tables: &TreeTables,
) -> Result<VariantRequirement, String> {
    let first_row = tables
        .passive_skills
        .row(first_key)
        .ok_or_else(|| format!("missing ConstraintNode row {first_key}"))?;
    let effect_id = col_uint(first_row, "PassiveSkillNodeId")?;
    let variant_idx = *tables
        .variant_by_passive
        .get(&first_key)
        .ok_or_else(|| format!("missing PassiveSkillVariants row for passive {effect_id}"))?;
    let variant_row = tables
        .variants
        .row(variant_idx)
        .ok_or_else(|| format!("missing PassiveSkillVariants row {variant_idx}"))?;
    let variant_type = col_key(variant_row, "Type")?
        .ok_or_else(|| format!("PassiveSkillVariants row {variant_idx} has no Type"))?;
    let parent_idx = *tables
        .passive_by_variant_type
        .get(&variant_type)
        .ok_or_else(|| format!("no PassiveSkills row with VariantType {variant_type}"))?;
    let parent_row = tables
        .passive_skills
        .row(parent_idx)
        .ok_or_else(|| format!("missing PassiveSkills row {parent_idx}"))?;
    Ok(VariantRequirement {
        node_id: col_uint(parent_row, "PassiveSkillNodeId")?,
        effect_id: Some(effect_id),
    })
}

pub(super) fn build_node_stats(
    row: DatRow<'_>,
    tables: &TreeTables,
) -> Result<Vec<String>, String> {
    let mut stats = tables.describe_passive_stats(row)?;
    stats.extend(tables.granted_skill_lines(row)?);
    let passive_points = col_int(row, "PassivePointsGranted")?;
    if passive_points > 0 {
        stats.push(format!("Grants {passive_points} Passive Skill Point"));
    }
    let weapon_points = col_int(row, "WeaponPointsGranted")?;
    if weapon_points > 0 {
        stats.push(format!(
            "{weapon_points} Passive Skill Points become Weapon Set Skill Points"
        ));
    }
    Ok(stats)
}

pub(super) fn build_variants(
    row: DatRow<'_>,
    tables: &TreeTables,
) -> Result<Vec<NodeVariant>, String> {
    let Some(variant_type) = col_key(row, "VariantType")? else {
        return Ok(Vec::new());
    };
    if col_bool(row, "Attribute")? {
        return Ok(Vec::new());
    }
    let Some(variant_indices) = tables.variants_by_type.get(&variant_type) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(variant_indices.len());
    for &variant_idx in variant_indices {
        let Some(passive_row) = tables
            .variants
            .row(variant_idx)
            .map(|vr| col_key(vr, "Variant"))
            .transpose()?
            .flatten()
            .and_then(|key| tables.passive_skills.row(key))
        else {
            continue;
        };
        let mut stats = tables.describe_passive_stats(passive_row)?;
        stats.extend(tables.granted_skill_lines(passive_row)?);
        out.push(NodeVariant {
            effect_id: col_uint(passive_row, "PassiveSkillNodeId")?,
            name: escape_ggg_string(&col_str(passive_row, "Name")?),
            stats,
            icon: tables.passive_icon(passive_row)?,
            reminder_text: Vec::new(),
        });
    }
    Ok(out)
}

/// Builds class and ascendancy switch options. Reads every `ClassPassiveSkillOverrides` row for
/// each node (Shadow+Monk, Warrior+Marauder, Duelist+Mercenary), fixing upstream
/// `passivetree.lua:955` which reads only the first row.
pub(super) fn build_switch_options(
    row: DatRow<'_>,
    asc_name: Option<&str>,
    tables: &TreeTables,
    replacements: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, SwitchOption>, String> {
    let mut options = BTreeMap::new();
    if let Some(override_indices) = tables.class_overrides_by_original.get(&row.index()) {
        for &override_idx in override_indices {
            insert_class_override(override_idx, tables, &mut options)?;
        }
    }
    if let Some(replacement) = asc_name.and_then(|name| replacements.get(name))
        && let Some(&override_idx) = tables.ascendancy_override_by_original.get(&row.index())
        && let Some(override_row) = tables.ascendancy_overrides.row(override_idx)
        && let Some(switched_key) = col_key(override_row, "SwitchedNode")?
        && let Some(switched_row) = tables.passive_skills.row(switched_key)
    {
        options.insert(
            replacement.clone(),
            SwitchOption {
                name: escape_ggg_string(&col_str(switched_row, "Name")?),
                stats: tables.describe_passive_stats(switched_row)?,
            },
        );
    }
    Ok(options)
}

fn insert_class_override(
    override_idx: usize,
    tables: &TreeTables,
    options: &mut BTreeMap<String, SwitchOption>,
) -> Result<(), String> {
    let Some(override_row) = tables.class_overrides.row(override_idx) else {
        return Ok(());
    };
    let (Some(char_key), Some(switched_key)) = (
        col_key(override_row, "Character")?,
        col_key(override_row, "SwitchedNode")?,
    ) else {
        return Ok(());
    };
    let (Some(char_row), Some(switched_row)) = (
        tables.characters.row(char_key),
        tables.passive_skills.row(switched_key),
    ) else {
        return Ok(());
    };
    options.insert(
        col_str(char_row, "Name")?,
        SwitchOption {
            name: escape_ggg_string(&col_str(switched_row, "Name")?),
            stats: tables.describe_passive_stats(switched_row)?,
        },
    );
    Ok(())
}
