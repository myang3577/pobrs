//! Ascendancy arc placement for the `PoE` 2 passive skill tree, matching upstream
//! `Export/Scripts/passivetree.lua:1192-1317`.

use std::collections::BTreeMap;

use pob_game_files::PassiveGraph;

use super::super::super::{Orbits, TreeClass, TreeGroup, TreeNode};
use super::classes::ClassData;
use super::nodes::{AscendancyGroupInfo, BuiltGraph};
use crate::extract::lua_number;

/// Translates ascendancy groups and positions ascendancy backgrounds on arcs around the main
/// tree, matching upstream `passivetree.lua`.
pub(super) fn place_ascendancies(
    psg: &PassiveGraph,
    built: &mut BuiltGraph,
    class_data: &mut ClassData,
    orbits: Orbits,
) -> Result<(), String> {
    let nodes_by_id: BTreeMap<u32, &TreeNode> =
        built.nodes.iter().map(|node| (node.id, node)).collect();
    let slots = skills_per_orbit(&built.orbits_max);
    let radius = f64::midpoint(built.bounds.span(), 700.0) + 2800.0;

    for &class_start_id in &psg.roots {
        place_class_start_arc(
            class_start_id,
            &nodes_by_id,
            &slots,
            (radius, orbits),
            &built.ascendancy_groups,
            &mut built.groups,
            class_data,
        )?;
    }

    place_replacements(&mut class_data.classes, &class_data.replacements);

    for group in built.groups.values_mut() {
        group.x = lua_number(group.x);
        group.y = lua_number(group.y);
    }
    for background in class_data
        .classes
        .iter_mut()
        .flat_map(|class| &mut class.ascendancies)
        .filter_map(|asc| asc.background.as_mut())
    {
        background.x = lua_number(background.x);
        background.y = lua_number(background.y);
    }
    Ok(())
}

fn place_class_start_arc(
    class_start_id: u32,
    nodes_by_id: &BTreeMap<u32, &TreeNode>,
    slots: &BTreeMap<u32, u32>,
    (radius, orbits): (f64, Orbits),
    ascendancy_groups: &BTreeMap<String, AscendancyGroupInfo>,
    groups: &mut BTreeMap<u32, TreeGroup>,
    class_data: &mut ClassData,
) -> Result<(), String> {
    let Some(start_group_id) = nodes_by_id
        .get(&class_start_id)
        .and_then(|node| node.group_id)
    else {
        return Ok(());
    };
    let start_group = group_at(groups, start_group_id)?;
    let direction = start_group.y.atan2(start_group.x);

    let matching: Vec<_> = class_data
        .classes
        .iter_mut()
        .filter(|class| class.start_node == Some(class_start_id))
        .collect();
    let total: u32 = matching
        .iter()
        .map(|class| u32::try_from(class.ascendancies.len()).unwrap_or(0))
        .sum();
    let span = 12.0 * f64::from(total.saturating_sub(1));
    let start_angle = direction - (span / 2.0).to_radians();
    let angle_step = if total > 1 {
        (span / f64::from(total - 1)).to_radians()
    } else {
        0.0
    };

    let mut slot = 0u32;
    for asc in matching.into_iter().flat_map(|c| &mut c.ascendancies) {
        let Some(info) = ascendancy_groups.get(&asc.id) else {
            continue;
        };
        let Some(asc_start_node) = info.start_id.and_then(|id| nodes_by_id.get(&id)).copied()
        else {
            continue;
        };
        let Some(background) = asc.background.as_mut() else {
            continue;
        };

        let angle = start_angle + f64::from(slot) * angle_step;
        background.x = radius * angle.cos();
        background.y = radius * angle.sin();
        let distance = asc
            .internal_id
            .as_deref()
            .and_then(|id| class_data.distances.get(id).copied())
            .unwrap_or(1332);
        let inner = (
            background.x + direction.cos() * f64::from(distance),
            background.y + direction.sin() * f64::from(distance),
        );
        translate_groups(info, asc_start_node, groups, (slots, orbits), inner)?;
        slot += 1;
    }
    Ok(())
}

fn skills_per_orbit(orbits_max: &BTreeMap<u32, u32>) -> BTreeMap<u32, u32> {
    orbits_max
        .iter()
        .map(|(&orbit, &max_pos)| {
            let count = if orbit == 0 {
                max_pos
            } else {
                max_pos.div_ceil(12) * 12
            };
            (orbit, count)
        })
        .collect()
}

fn translate_groups(
    info: &AscendancyGroupInfo,
    start: &TreeNode,
    groups: &mut BTreeMap<u32, TreeGroup>,
    (slots, orbits): (&BTreeMap<u32, u32>, Orbits),
    (inner_x, inner_y): (f64, f64),
) -> Result<(), String> {
    let orbit = start.orbit.unwrap_or(0);
    let orbit_index = start.orbit_index.unwrap_or(0);
    let orbit_radius = *orbits
        .radii()
        .get(orbit as usize)
        .ok_or_else(|| format!("unknown orbit {orbit}"))?;
    let slot_count = *slots
        .get(&orbit)
        .ok_or_else(|| format!("missing orbit {orbit}"))?;
    let node_angle = (360.0 * f64::from(orbit_index) / f64::from(slot_count.max(1))).to_radians();
    let start_group_id = start
        .group_id
        .ok_or_else(|| format!("ascendancy start {} has no group", start.id))?;
    let start_group = group_at(groups, start_group_id)?;
    let offset_x = inner_x - node_angle.sin() * orbit_radius - start_group.x;
    let offset_y = inner_y + node_angle.cos() * orbit_radius - start_group.y;
    for &id in &info.groups {
        let group = groups
            .get_mut(&id)
            .ok_or_else(|| format!("missing group {id}"))?;
        group.x += offset_x;
        group.y += offset_y;
    }
    Ok(())
}

fn place_replacements(classes: &mut [TreeClass], replacements: &BTreeMap<String, String>) {
    for (from, to) in replacements {
        let anchor = classes
            .iter()
            .flat_map(|class| &class.ascendancies)
            .find(|asc| asc.name == *from)
            .and_then(|asc| asc.background.as_ref())
            .map(|bg| (bg.x, bg.y));
        if let Some((x, y)) = anchor
            && let Some(background) = classes
                .iter_mut()
                .flat_map(|class| &mut class.ascendancies)
                .find(|asc| asc.name == *to)
                .and_then(|asc| asc.background.as_mut())
        {
            background.x = x;
            background.y = y;
        }
    }
}

fn group_at(groups: &BTreeMap<u32, TreeGroup>, id: u32) -> Result<&TreeGroup, String> {
    groups.get(&id).ok_or_else(|| format!("missing group {id}"))
}
