//! The sources of the exported modifiers as upstream writes them.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, PartyExports, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use crate::calc::setup::Env;

/// `Tree:<id>` of each allocated passive by `Tree:<name>`, the source of its modifiers in
/// `pobrs`. A name that two allocated passives have is left out. Empty without an export.
pub(in crate::calc) fn tree_sources(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    spec: &TreeSpec,
) -> BTreeMap<String, String> {
    if !doc.export_party() {
        return BTreeMap::new();
    }
    let mut by_name: BTreeMap<String, Option<u32>> = BTreeMap::new();
    // Start nodes have no modifiers, and an ascendancy start has the name of a passive.
    let with_mods = spec
        .nodes
        .iter()
        .filter_map(|id| tree.node(*id))
        .filter(|node| !matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart));
    for node in with_mods {
        by_name
            .entry(node.name.clone())
            .and_modify(|id| *id = None)
            .or_insert(Some(node.id));
    }
    by_name
        .into_iter()
        .filter_map(|(name, id)| Some((format!("Tree:{name}"), format!("Tree:{}", id?))))
        .collect()
}

/// `Skill:<id>` of each skill by `Skill:<name>`, the source of its modifiers in `pobrs`. Of the
/// skills of a name, the one whose id is the name without spaces and signs wins, else the first.
/// A name that is the id of a skill is already the source of upstream.
pub(super) fn skill_sources(env: &Env<'_>) -> BTreeMap<String, String> {
    let skills = &env.data.skills;
    let ids: BTreeSet<&str> = skills.iter().map(|skill| skill.id.as_str()).collect();
    let mut sources: BTreeMap<String, String> = BTreeMap::new();
    for skill in skills
        .iter()
        .filter(|skill| !ids.contains(skill.name.as_str()))
    {
        let compact: String = skill
            .name
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        let key = format!("Skill:{}", skill.name);
        let id = format!("Skill:{}", skill.id);
        if skill.id.eq_ignore_ascii_case(&compact) {
            sources.insert(key, id);
        } else {
            sources.entry(key).or_insert(id);
        }
    }
    sources
}

/// The line with the source of upstream.
fn with_source(line: &mut String, sources: &BTreeMap<String, String>) {
    let mut fields: Vec<&str> = line.splitn(3, '|').collect();
    if let Some(source) = fields.get(1).and_then(|source| sources.get(*source)) {
        fields[1] = source;
        *line = fields.join("|");
    }
}

/// Writes the sources of upstream in every modifier line of `exports`.
pub(super) fn rewrite(exports: &mut PartyExports, sources: &BTreeMap<String, String>) {
    if sources.is_empty() {
        return;
    }
    let buffs = [
        &mut exports.auras,
        &mut exports.other_effects,
        &mut exports.curses,
        &mut exports.warcries,
        &mut exports.links,
    ];
    let buff_lines = buffs
        .into_iter()
        .flat_map(|map| map.values_mut())
        .flat_map(|buff| buff.mods.iter_mut());
    let enemy_lines = exports.enemy_mods.values_mut().flatten();
    for line in buff_lines
        .chain(exports.extra_auras.iter_mut())
        .chain(enemy_lines)
    {
        with_source(line, sources);
    }
}
