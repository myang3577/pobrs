//! Keystones that modifiers grant (`mergeKeystones` in `Modules/ModTools.lua`).

use std::collections::BTreeSet;

use pob_core::build_xml::TreeSpec;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::passive_tree::Conquests;
use crate::calc::modlib::minion_modifier;
use crate::mod_parser::ModParser;

/// Passive tree node IDs and names of active keystones.
///
/// Engine rules key on `ids` (passive tree node IDs); `names` tracks every applied keystone
/// (including conquered timeless keystones without a tree node ID) so recursive `Keystone`
/// modifiers apply each keystone once.
#[derive(Default)]
pub(super) struct ActiveKeystones {
    pub(super) ids: BTreeSet<u32>,
    names: BTreeSet<String>,
}

fn tree_keystone_id(tree: &PassiveTreeData, name: &str) -> Option<u32> {
    tree.nodes
        .iter()
        .find(|node| node.kind == NodeKind::Keystone && node.name == name)
        .map(|node| node.id)
}

/// Keystones that the allocated nodes give. Keystone tattoos replace small nodes.
pub(super) fn allocated(
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    spec: &TreeSpec,
    conquests: &Conquests,
) -> ActiveKeystones {
    let mut active = ActiveKeystones::default();
    for node in spec.nodes.iter().filter_map(|id| tree.node(*id)) {
        let replaced = spec.overrides.iter().find(|over| over.node_id == node.id);
        match replaced {
            Some(over) => {
                if let Some(name) = &over.name {
                    if let Some(id) = tree_keystone_id(tree, name) {
                        active.ids.insert(id);
                    }
                    active.names.insert(name.clone());
                }
            }
            None if node.kind == NodeKind::Keystone => {
                let effective = conquests.effective_name(data, node);
                if effective == node.name {
                    active.ids.insert(node.id);
                }
                active.names.insert(effective);
            }
            None => {}
        }
    }
    active
}

/// Adds the keystones of the player and of its minions.
pub(super) fn add(
    db: &mut ModDB<'_>,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    keystones: &mut ActiveKeystones,
    parser: &ModParser,
) {
    merge(db, tree, data, keystones, parser);
    give_to_minions(db, tree, data, parser);
}

/// Flags that upstream reads when it builds a skill (`CalcActiveSkill.lua:541`).
const SKILL_BUILD_FLAGS: [&str; 2] = ["DisableSkill", "EnableSkill"];

/// Adds the modifiers of every keystone that a `Keystone` modifier grants, once for each
/// keystone. `keystones` are those that the tree gives already.
pub(super) fn merge(
    db: &mut ModDB<'_>,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    keystones: &mut ActiveKeystones,
    parser: &ModParser,
) {
    // A keystone can grant another one.
    while let Some((name, source)) = granted_keystones(db)
        .into_iter()
        .find(|(name, _)| !keystones.names.contains(name))
    {
        let late = !source.to_lowercase().contains("tree");
        for m in keystone_mods(tree, data, &name, &source, parser) {
            // Upstream merges the keystones of items and custom modifiers after it builds the
            // skills (`CalcPerform.lua:1315`), and reads these flags only then.
            if late && SKILL_BUILD_FLAGS.contains(&m.name.as_str()) {
                continue;
            }
            db.add_mod(m);
        }
        if let Some(id) = tree_keystone_id(tree, &name) {
            keystones.ids.insert(id);
        }
        keystones.names.insert(name);
    }
}

/// Replaces the keystones that the player gives to its minions with their modifiers.
fn give_to_minions(
    db: &mut ModDB<'_>,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    parser: &ModParser,
) {
    let mut given = Vec::new();
    db.visit_mods("MinionModifier", &mut |m| {
        let ModValue::ListEntry(entry) = &m.value else {
            return;
        };
        let Some(ModValue::Text(json)) = entry.get("mod") else {
            return;
        };
        if let Ok(inner) = serde_json::from_str::<Mod>(json)
            && inner.name == "Keystone"
            && let ModValue::Text(name) = &inner.value
        {
            let source = m.source.as_deref().unwrap_or_default();
            for keystone_mod in keystone_mods(tree, data, name, source, parser) {
                let mut copy = minion_modifier(keystone_mod, source);
                copy.tags.clone_from(&m.tags);
                given.push(copy);
            }
        }
    });
    db.add_list(&given);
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
    parser: &ModParser,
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
    stats.map_or_default(|stats| parser.parse_stats_strings(stats, source))
}
