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
/// the socket to the class start. A socket in a cluster jewel changes nothing.
pub(super) fn abyss_conquests(
    conquest: &Conquest,
    socket: u32,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    spec: &TreeSpec,
    class_start: Option<u32>,
) -> AbyssModifications {
    if tree.node(socket).is_none() || is_child_expansion_socket(socket) {
        return AbyssModifications::new();
    }
    let jewel_type = conquest.jewel_type();
    let mut path = Vec::new();
    if jewel_type == ZORATH {
        let alloc: HashSet<u32> = spec.nodes.iter().copied().collect();
        let found = class_start.and_then(|start| {
            let mut path = path_to_class_start(tree, &SubgraphLinks::new(), &alloc, start, socket)?;
            path.push(start);
            Some(path)
        });
        // Upstream reads no passives without a path.
        let Some(found) = found else {
            return AbyssModifications::new();
        };
        path = found;
    }
    data.abyss_lookup(jewel_type, conquest.seed, socket, &path)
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
