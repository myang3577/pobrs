//! `PoE` 1 Abyss timeless jewels (`Glinting Despair`, `Extinguishing Grasp`, `Baleful Dominion`,
//! `Destructive Aspiration`, `Reclaimed Malevolence`): the passives that their lookup tables
//! change (`PassiveSpec.lua:1133-1150` and `PassiveSpec.lua:1278-1294`).

use std::collections::HashSet;

use pob_core::build_xml::TreeSpec;
use pob_data_gen::game_data::{AbyssComponent, AbyssModifications, GameDataBundle, ZORATH};
use pob_data_gen::tree::PassiveTreeData;

use super::timeless::{Change, Conquest, roll_line};
use crate::calc::cluster::{SubgraphLinks, is_child_expansion_socket, path_to_class_start};

/// The passives that an Abyss jewel in `socket` changes. Zorath reads the allocated path from
/// the socket to the class start. A socket in a cluster jewel changes nothing. The error names a
/// table file that cannot be read.
pub(super) fn abyss_conquests(
    conquest: &Conquest,
    socket: u32,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    spec: &TreeSpec,
    class_start: Option<u32>,
) -> Result<AbyssModifications, String> {
    let jewel_type = conquest.jewel_type();
    let Some(path) = abyss_path(jewel_type, socket, tree, spec, class_start) else {
        return Ok(AbyssModifications::new());
    };
    let lut = data.abyss_lut(jewel_type)?;
    Ok(lut.lookup(&data.timeless_index, conquest.seed, socket, &path))
}

/// The path that the lookup table of an Abyss jewel in `socket` reads: the allocated path from
/// the socket to the class start for Zorath, else no passives. `None` when the jewel changes
/// nothing: the socket is not in the tree or is in a cluster jewel, or Zorath has no path.
pub(super) fn abyss_path(
    jewel_type: u8,
    socket: u32,
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    class_start: Option<u32>,
) -> Option<Vec<u32>> {
    if tree.node(socket).is_none() || is_child_expansion_socket(socket) {
        return None;
    }
    if jewel_type != ZORATH {
        return Some(Vec::new());
    }
    let alloc: HashSet<u32> = spec.nodes.iter().copied().collect();
    // Upstream reads no passives without a path.
    let start = class_start?;
    let mut path = path_to_class_start(tree, &SubgraphLinks::new(), &alloc, start, socket)?;
    path.push(start);
    Some(path)
}

/// Applies the parts of an Abyss modification in order. A replacing part takes the name and
/// the rolled lines of its Legion passive and drops the lines before it. An adding part appends
/// its rolled lines. Parts without a Legion passive are skipped.
pub(super) fn abyss_change(parts: &[AbyssComponent], data: &GameDataBundle) -> Option<Change> {
    let mut name = None;
    let mut lines = Vec::new();
    for part in parts {
        let Some((def, replaces)) = part.resolve(&data.legion) else {
            continue;
        };
        let rolled = def.stat_lines.iter().map(|line| {
            def.stats
                .iter()
                .fold(line.clone(), |text, stat| match part.roll(stat) {
                    Some(roll) => roll_line(&text, &stat.key, stat, f64::from(roll)),
                    None => text,
                })
        });
        if replaces {
            name = Some(def.name.clone());
            lines = rolled.collect();
        } else {
            lines.extend(rolled);
        }
    }
    match name {
        Some(name) => Some(Change::Replace(name, lines)),
        None if lines.is_empty() => None,
        None => Some(Change::Add(lines)),
    }
}
