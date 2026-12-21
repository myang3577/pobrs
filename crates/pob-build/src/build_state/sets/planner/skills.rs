//! Skill groups from a build planner file.

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup, SkillSet, Unmodeled};
use pob_data_gen::game_data::{GameDataBundle, GemDef};
use serde_json::Value;

use super::wire;
use crate::build_state::gems::new_gem_defaults;

fn gem(
    doc: &BuildDocument,
    data: &GameDataBundle,
    entry: &Value,
    support: bool,
    unknown: &mut Vec<String>,
) -> Option<GemSpec> {
    let id = wire::id(entry);
    let Some(def) = id.and_then(|id| find_gem(data, id, support)) else {
        unknown.push(id.unwrap_or("(missing id)").to_owned());
        return None;
    };
    let mut gem = GemSpec {
        gem_id: Some(def.id.clone()),
        skill_id: Some(def.granted_effect_id.clone()),
        name_spec: def.name.clone(),
        enabled: true,
        enable_global1: true,
        enable_global2: true,
        ..GemSpec::default()
    };
    new_gem_defaults(doc, data, def).apply(&mut gem);
    Some(gem)
}

fn find_gem<'a>(data: &'a GameDataBundle, id: &str, support: bool) -> Option<&'a GemDef> {
    data.gems
        .iter()
        .filter(|gem| gem.game_id == id && gem.is_support == support)
        .min_by(|left, right| left.id.cmp(&right.id))
}

pub(super) fn read(
    doc: &BuildDocument,
    data: &GameDataBundle,
    file: &Value,
    id: u32,
) -> (SkillSet, Vec<String>) {
    let mut unknown = Vec::new();
    let groups = wire::final_entries(&file["skills"])
        .filter_map(|entry| {
            let active = gem(doc, data, entry, false, &mut unknown)?;
            let mut gems = vec![active];
            gems.extend(
                wire::final_entries(&entry["support_skills"])
                    .filter_map(|support| gem(doc, data, support, true, &mut unknown)),
            );
            Some(SkillGroup {
                enabled: true,
                main_active_skill: 1,
                main_active_skill_calcs: 1,
                gems,
                ..SkillGroup::default()
            })
        })
        .collect();
    let warnings = if unknown.is_empty() {
        Vec::new()
    } else {
        vec![format!(
            "{} unknown gem(s) were skipped:\n{}",
            unknown.len(),
            unknown.join("\n")
        )]
    };
    (
        SkillSet {
            id,
            title: wire::title(file),
            groups,
            unmodeled: Unmodeled::default(),
        },
        warnings,
    )
}
