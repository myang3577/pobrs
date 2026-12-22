//! Skill groups from a build planner file.

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup, SkillSet, Unmodeled};
use pob_data_gen::game_data::{GameDataBundle, GemDef};
use serde_json::Value;

use super::wire;
use crate::build_state::gems::new_gem_defaults;
use crate::export::set_gem_note;

fn gem(
    doc: &BuildDocument,
    data: &GameDataBundle,
    entry: &Value,
    unknown: &mut Vec<String>,
) -> Option<GemSpec> {
    let id = wire::id(entry);
    let Some(def) = id.and_then(|id| find_gem(data, id)) else {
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
    let text = entry["additional_text"].as_str().unwrap_or_default();
    let text = wire::strip_markup(text).trim().to_owned();
    if let Some((level, quality)) = level_and_quality(&text) {
        gem.level = Some(level);
        gem.quality = Some(quality);
    } else if !text.is_empty() {
        set_gem_note(&mut gem, Some(text));
    }
    Some(gem)
}

/// The level and quality in the gem text that `PoB` exports, for example `Level 12, 20% Quality`.
fn level_and_quality(text: &str) -> Option<(u32, u32)> {
    let text = text.strip_prefix("Level ")?;
    let (level, quality) = match text.split_once(", ") {
        Some((level, quality)) => (level, quality.strip_suffix("% Quality")?.parse().ok()?),
        None => (text, 0),
    };
    Some((level.parse().ok()?, quality))
}

/// A support entry can hold an active gem: a meta gem such as Spell Totem sockets its spells as
/// supports.
fn find_gem<'a>(data: &'a GameDataBundle, id: &str) -> Option<&'a GemDef> {
    data.gems.iter().find(|gem| gem.game_id == id)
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
            let active = gem(doc, data, entry, &mut unknown)?;
            let mut gems = vec![active];
            gems.extend(
                wire::final_entries(&entry["support_skills"])
                    .filter_map(|support| gem(doc, data, support, &mut unknown)),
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
