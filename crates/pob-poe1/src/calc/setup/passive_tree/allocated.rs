//! Effects of the allocated passives that do not come from their own lines: the mastery
//! effects, the multipliers of allocated notables, keystones, masteries, and tattoos, and the
//! conditions of the class starts.

use std::collections::{BTreeMap, HashSet};

use pob_core::build_xml::TreeSpec;
use pob_core::mod_db::{Mod, ModDB, ModStore, ModType};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::Conquests;
use crate::calc::cluster;
use crate::calc::setup::add_lines;
use crate::mod_parser::ModParser;

/// Adds the masteries, and the multipliers and conditions of the allocated passives.
pub(in crate::calc::setup) fn add_tree_effects(
    db: &mut ModDB<'_>,
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    (data, conquests, parser): (&GameDataBundle, &Conquests, &ModParser),
) {
    add_masteries(db, tree, spec, parser);
    add_tree_multipliers(db, tree, spec);
    add_tattoo_multipliers(db, (tree, spec), (data, conquests));
    add_class_start_conditions(db, tree, spec);
}

/// Multipliers of the allocated tattoos of each kind, such as `ValakoTattoo`
/// (`CalcSetup.lua:749, 807`). A node that a timeless jewel replaces is no tattoo any more.
fn add_tattoo_multipliers(
    db: &mut ModDB<'_>,
    (tree, spec): (&PassiveTreeData, &TreeSpec),
    (data, conquests): (&GameDataBundle, &Conquests),
) {
    let mut counts: BTreeMap<&str, f64> = BTreeMap::new();
    for over in spec
        .overrides
        .iter()
        .filter(|over| spec.nodes.contains(&over.node_id))
    {
        let Some(node) = tree.node(over.node_id) else {
            continue;
        };
        let tattoo = over
            .name
            .as_deref()
            .and_then(|name| data.tattoos.iter().find(|tattoo| tattoo.name == name));
        if let Some(tattoo) = tattoo.filter(|_| !conquests.replaces_tattoo(data, node)) {
            *counts.entry(&tattoo.override_type).or_default() += 1.0;
        }
    }
    for (kind, count) in counts {
        db.state.set_multiplier(kind, count);
    }
}

/// Adds the stats of the selected mastery effects of allocated mastery nodes.
fn add_masteries(db: &mut ModDB<'_>, tree: &PassiveTreeData, spec: &TreeSpec, parser: &ModParser) {
    for (node_id, effect_id) in &spec.mastery_effects {
        // A Runegraft or tattoo override replaces the selected effect text.
        let overridden = spec.overrides.iter().any(|over| over.node_id == *node_id);
        let node = spec.nodes.contains(node_id).then(|| tree.node(*node_id));
        let (Some(Some(node)), false) = (node, overridden) else {
            continue;
        };
        if let Some(stats) = tree.mastery_effect_stats(*effect_id) {
            add_lines(db, stats, &format!("Tree:{}", node.name), parser);
        }
    }
}

/// Type name of an allocated mastery. Only Runegrafts replace masteries, and upstream names every
/// one of them `Runegraft Mastery` (`TattooPassives.lua`, `PassiveSpec:ReplaceNode`).
fn mastery_type<'a>(node: &'a TreeNode, spec: &TreeSpec) -> &'a str {
    if spec.overrides.iter().any(|over| over.node_id == node.id) {
        "Runegraft Mastery"
    } else {
        node.name.as_str()
    }
}

fn add_tree_multipliers(db: &mut ModDB<'_>, tree: &PassiveTreeData, spec: &TreeSpec) {
    let (mut notables, mut keystones, mut masteries, mut life_masteries) = (0u32, 0u32, 0u32, 0u32);
    let mut mastery_types: HashSet<&str> = HashSet::new();
    for node in spec.nodes.iter().filter_map(|id| tree.node(*id)) {
        match node.kind {
            NodeKind::Notable => notables += 1,
            NodeKind::Keystone => keystones += 1,
            // Upstream de-allocates masteries without a selected effect.
            NodeKind::Mastery if spec.mastery_effects.iter().any(|(n, _)| *n == node.id) => {
                masteries += 1;
                let name = mastery_type(node, spec);
                mastery_types.insert(name);
                if name == "Life Mastery" {
                    life_masteries += 1;
                }
            }
            _ => {}
        }
    }
    for (name, count) in [
        ("AllocatedNotable", notables),
        ("AllocatedKeystone", keystones),
        ("AllocatedMastery", masteries),
        ("AllocatedLifeMastery", life_masteries),
    ] {
        if count > 0 {
            db.add_mod(Mod::number(
                &format!("Multiplier:{name}"),
                ModType::Base,
                f64::from(count),
            ));
        }
    }
    if !mastery_types.is_empty() {
        db.add_mod(Mod::number(
            "Multiplier:AllocatedMasteryType",
            ModType::Base,
            f64::from(u32::try_from(mastery_types.len()).unwrap_or(u32::MAX)),
        ));
    }
}

/// Sets the conditions of the class starts that the allocated nodes connect to.
fn add_class_start_conditions(db: &mut ModDB<'_>, tree: &PassiveTreeData, spec: &TreeSpec) {
    for class in &tree.classes {
        let Some(start) = cluster::class_start_id(tree, class) else {
            continue;
        };
        let connected = spec
            .nodes
            .iter()
            .filter_map(|id| tree.node(*id))
            .filter(|node| node.kind == NodeKind::Normal)
            .any(|node| node.out_edges.contains(&start) || node.in_edges.contains(&start));
        if connected {
            let condition = format!("ConnectedTo{}Start", class.name);
            db.state.set_condition(&condition, true);
        }
    }
}
