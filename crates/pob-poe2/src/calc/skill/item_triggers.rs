//! Skills that a unique item grants and triggers. The item grants its own version of a skill gem,
//! which shares the name of the gem.

use pob_core::build_xml::{BuildDocument, GemSpec, RawItem, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::gem_skill;

/// Skill name of `Trigger <skill> Skill on <event>` and `Trigger <skill> every # metres travelled`,
/// in lower case.
fn triggered_skill_name(line: &str) -> Option<String> {
    let text = line.rsplit_once('}').map_or(line, |(_, text)| text);
    let lower = text.trim().to_lowercase();
    let rest = lower.strip_prefix("trigger ")?;
    let (name, _) = rest
        .split_once(" skill on ")
        .or_else(|| rest.split_once(" every "))?;
    Some(name.to_owned())
}

/// The triggered version of `skill` that the items have, if the item of the group triggers it.
fn triggered_version<'a>(
    group: &SkillGroup,
    skill: &SkillDef,
    items: &[RawItem],
    data: &'a GameDataBundle,
) -> Option<&'a SkillDef> {
    let source = group.source.as_deref()?.strip_prefix("Item:")?;
    let id: u32 = source.split(':').next()?.parse().ok()?;
    let item = items.iter().find(|item| item.id == id)?;
    let is_triggered = item
        .text
        .lines()
        .filter_map(triggered_skill_name)
        .any(|name| name.eq_ignore_ascii_case(&skill.name));
    if !is_triggered {
        return None;
    }
    data.gems
        .iter()
        .filter(|gem| gem.name.eq_ignore_ascii_case(&skill.name))
        .filter_map(|gem| data.skill_for_gem(gem))
        .find(|version| {
            !version.is_support && version.skill_types.iter().any(|t| t == "InbuiltTrigger")
        })
}

/// Returns a copy of `doc` where the skills that unique items trigger are the triggered versions
/// (`ExtraSkillVariant`). `None` when no skill changes.
pub(in crate::calc) fn with_item_triggered_skills(
    doc: &BuildDocument,
    data: &GameDataBundle,
) -> Option<BuildDocument> {
    let version_id = |group: &SkillGroup| -> Option<String> {
        let gem: &GemSpec = group.gems.first()?;
        let skill = gem_skill(data, gem)?;
        let version = triggered_version(group, skill, &doc.items, data)?;
        (version.id != skill.id).then(|| version.id.clone())
    };
    let mut changed = None;
    for (set_index, set) in doc.skill_sets.iter().enumerate() {
        for (group_index, group) in set.groups.iter().enumerate() {
            let Some(id) = version_id(group) else {
                continue;
            };
            let doc = changed.get_or_insert_with(|| doc.clone());
            let gem = &mut doc.skill_sets[set_index].groups[group_index].gems[0];
            gem.skill_id = Some(id);
            gem.gem_id = None;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::triggered_skill_name;

    #[test]
    fn trigger_lines_name_the_skill() {
        let name = |line: &str| triggered_skill_name(line);
        assert_eq!(
            name("Trigger Lightning Bolt Skill on Critical Hit").as_deref(),
            Some("lightning bolt")
        );
        assert_eq!(
            name("{tags:chaos}Trigger Decompose every 1.5 metres travelled").as_deref(),
            Some("decompose")
        );
        assert_eq!(
            name("Trigger Elemental Storm on Critical Hit with Spells"),
            None
        );
    }
}
