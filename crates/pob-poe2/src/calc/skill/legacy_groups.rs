//! Adoption of socket groups that predate item-granted skill groups (`CalcSetup.lua:1880-1960`).

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, SkillGroup};

/// Finds the plain group whose first gem is the skill that `granted` provides at the same level.
fn find_legacy_group(
    groups: &[SkillGroup],
    granted: &SkillGroup,
    adopted: &BTreeSet<usize>,
) -> Option<usize> {
    let gem = granted.gems.first()?;
    let skill_id = gem.skill_id.as_ref()?;
    groups.iter().enumerate().position(|(index, group)| {
        group.source.is_none()
            && !adopted.contains(&index)
            && group.gems.first().is_some_and(|first| {
                first.skill_id.as_ref() == Some(skill_id) && first.level == gem.level
            })
    })
}

/// Lets a plain group that holds the same skill and level as an item-granted group take over the
/// item slot of that group, as upstream does when it generates the granted groups. The
/// duplicate granted group is disabled, and its extra gems move to the adopted group.
///
/// Returns `None` when no group changes.
pub(in crate::calc) fn with_adopted_legacy_groups(doc: &BuildDocument) -> Option<BuildDocument> {
    let mut adopted_doc: Option<BuildDocument> = None;
    let set_index = doc
        .skill_sets
        .iter()
        .position(|set| set.id == doc.active_skill_set)
        .or_else(|| (!doc.skill_sets.is_empty()).then_some(0))?;
    let mut adopted = BTreeSet::new();
    for granted_index in 0..doc.skill_sets[set_index].groups.len() {
        let current = adopted_doc.as_ref().unwrap_or(doc);
        let groups = &current.skill_sets[set_index].groups;
        let granted = &groups[granted_index];
        let is_item_group = granted.enabled
            && granted.slot.is_some()
            && granted
                .source
                .as_deref()
                .is_some_and(|source| source.starts_with("Item:"));
        if !is_item_group {
            continue;
        }
        let Some(legacy_index) = find_legacy_group(groups, granted, &adopted) else {
            continue;
        };
        adopted.insert(legacy_index);
        let granted = granted.clone();
        let target = adopted_doc.get_or_insert_with(|| doc.clone());
        let groups = &mut target.skill_sets[set_index].groups;
        groups[granted_index].enabled = false;
        let legacy = &mut groups[legacy_index];
        legacy.source.clone_from(&granted.source);
        legacy.slot.clone_from(&granted.slot);
        for extra in granted.gems.iter().skip(1) {
            if !legacy.gems.iter().any(|gem| gem.skill_id == extra.skill_id) {
                legacy.gems.push(extra.clone());
            }
        }
        if let (Some(first), Some(source_gem)) = (legacy.gems.first_mut(), granted.gems.first()) {
            first.level = source_gem.level;
            first.quality = Some(0);
            first.enabled = true;
            first.count = 1;
            first.corrupted = false;
            first.corrupt_level = 0;
            first.enable_global1 = true;
            first.enable_global2 = true;
        }
    }
    adopted_doc
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::BuildDocument;

    use super::with_adopted_legacy_groups;

    const BUILD: &str = r#"<PathOfBuilding2><Build level="80"/><Skills activeSkillSet="1">
        <SkillSet id="1">
          <Skill enabled="true"><Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14" quality="7"/>
            <Gem skillId="SupportA" nameSpec="Support A" level="1"/></Skill>
          <Skill enabled="true" slot="Weapon 1 Swap" source="Item:10:Skull Call">
            <Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14" quality="0"/></Skill>
          <Skill enabled="true"><Gem skillId="Other" nameSpec="Other" level="14"/></Skill>
        </SkillSet></Skills></PathOfBuilding2>"#;

    #[test]
    fn plain_group_with_the_granted_skill_takes_the_item_slot() -> Result<(), String> {
        let doc = BuildDocument::parse(BUILD).map_err(|e| e.to_string())?;
        let adopted = with_adopted_legacy_groups(&doc).ok_or("no group adopted")?;
        let groups = &adopted.skill_sets[0].groups;
        assert_eq!(groups[0].slot.as_deref(), Some("Weapon 1 Swap"));
        assert_eq!(groups[0].source.as_deref(), Some("Item:10:Skull Call"));
        assert_eq!(groups[0].gems.len(), 2);
        assert_eq!(groups[0].gems[0].quality, Some(0));
        assert!(!groups[1].enabled);
        assert!(groups[2].slot.is_none());
        Ok(())
    }

    #[test]
    fn groups_with_another_level_are_not_adopted() -> Result<(), String> {
        let xml = BUILD.replacen(
            "level=\"14\" quality=\"7\"",
            "level=\"13\" quality=\"7\"",
            1,
        );
        let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
        assert!(with_adopted_legacy_groups(&doc).is_none());
        Ok(())
    }
}
