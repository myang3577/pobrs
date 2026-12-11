//! Keystones that modifiers grant (`mergeKeystones` in `Modules/ModTools.lua`).

use pob_core::build_xml::TreeSpec;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::passive_tree::Conquests;
use crate::mod_parser::parse_stats_strings;

/// Names of the keystones that the allocated nodes give. Keystone tattoos replace small nodes.
pub(super) fn allocated(
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    spec: &TreeSpec,
    conquests: &Conquests,
) -> Vec<String> {
    let nodes = spec.nodes.iter().filter_map(|id| tree.node(*id));
    nodes
        .filter_map(|node| {
            let replaced = spec.overrides.iter().find(|over| over.node_id == node.id);
            match replaced {
                Some(over) => over.name.clone(),
                None if node.kind == NodeKind::Keystone => {
                    Some(conquests.effective_name(data, node))
                }
                None => None,
            }
        })
        .collect()
}

/// Adds the modifiers of every keystone that a `Keystone` modifier grants, once for each
/// keystone. `keystones` are those that the tree gives already. Returns all keystones.
pub(super) fn merge(
    db: &mut ModDB<'_>,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    mut keystones: Vec<String>,
) -> Vec<String> {
    // A keystone can grant another one.
    while let Some((name, source)) = granted_keystones(db)
        .into_iter()
        .find(|(name, _)| !keystones.contains(name))
    {
        for m in keystone_mods(tree, data, &name, &source) {
            db.add_mod(m);
        }
        keystones.push(name);
    }
    keystones
}

/// Names of the granted keystones, with the source of the modifier that grants each.
fn granted_keystones(db: &ModDB<'_>) -> Vec<(String, String)> {
    db.tabulate(Some(ModType::List), &["Keystone"], &EvalConfig::default())
        .into_iter()
        .filter_map(|tab| match &tab.value {
            ModValue::Text(name) => {
                let source = tab.source_mod.source.clone();
                Some((name.clone(), source.unwrap_or_default()))
            }
            _ => None,
        })
        .collect()
}

/// Modifiers of a keystone of the passive tree or of a timeless jewel (`keystoneMap`).
fn keystone_mods(
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    name: &str,
    source: &str,
) -> Vec<Mod> {
    let in_tree = tree
        .nodes
        .iter()
        .find(|node| node.kind == NodeKind::Keystone && node.name == name)
        .map(|node| &node.stats);
    let conquered = || {
        let nodes = data.legion.nodes.iter();
        let mut found = nodes.filter(|node| node.name == name);
        found.next().map(|node| &node.stat_lines)
    };
    let stats = in_tree.or_else(conquered);
    stats.map_or_default(|stats| parse_stats_strings(stats, source))
}
