//! Adoption of socket groups that predate item-granted skill groups (`CalcSetup.lua:1880-1960`).

use pob_core::FullDpsSkillRow;
use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;

use crate::calc::output::GroupSpiritReservation;

pub(in crate::calc) struct AdoptedLegacyGroups {
    pub(in crate::calc) doc: BuildDocument,
    original_indices: Vec<usize>,
    group_indices: Vec<usize>,
}

impl AdoptedLegacyGroups {
    /// Returns the resulting index and whether this group merged into another group.
    pub(super) fn map_group_index(&self, original_index: usize) -> (usize, bool) {
        let index = self.group_indices[original_index];
        (index, self.original_indices[index] != original_index)
    }

    pub(in crate::calc) fn align_full_dps_rows(&self, rows: &mut [FullDpsSkillRow]) {
        for row in rows {
            if let Some(&original) = self.original_indices.get(row.group_index) {
                row.group_index = original;
            }
        }
    }

    pub(in crate::calc) fn align_reservations(
        &self,
        reservations: &mut Vec<GroupSpiritReservation>,
    ) {
        // A granted group that merged into an adopted legacy group keeps an inactive zero row.
        // The row of the adopted group holds the reservation.
        let mut aligned: Vec<_> = (0..self.group_indices.len())
            .map(|group_index| GroupSpiritReservation {
                group_index,
                ..GroupSpiritReservation::default()
            })
            .collect();
        for (mut entry, &original_index) in reservations.drain(..).zip(&self.original_indices) {
            entry.group_index = original_index;
            aligned[original_index] = entry;
        }
        *reservations = aligned;
    }

    fn merge_groups(&mut self, set_index: usize, granted_index: usize, legacy_index: usize) {
        let remap = |index| {
            let index = if index == granted_index {
                legacy_index
            } else {
                index
            };
            index - usize::from(index > granted_index)
        };
        let groups = &mut self.doc.skill_sets[set_index].groups;
        let granted = groups.remove(granted_index);
        merge_granted_group(&mut groups[remap(legacy_index)], &granted);
        self.original_indices.remove(granted_index);
        for index in &mut self.group_indices {
            *index = remap(*index);
        }
        if let Some(main) = usize::try_from(self.doc.meta.main_socket_group)
            .ok()
            .and_then(|main| main.checked_sub(1))
        {
            self.doc.meta.main_socket_group = u32::try_from(remap(main) + 1).unwrap_or(1);
        }
    }
}

/// Level of the granted skill after it is limited to the levels that the skill defines
/// (`getNormalizedSkillLevel`, `CalcSetup.lua:667-676`).
fn normalized_level(data: &GameDataBundle, skill_id: &str, level: u32) -> u32 {
    data.skill_by_id(skill_id)
        .and_then(|skill| skill.levels.iter().map(|l| l.level).max())
        .map_or(level, |highest| level.clamp(1, highest.max(1)))
}

/// Finds the plain group whose first gem is the skill that `granted` provides at the same level,
/// or at the normalized level when the exact level does not match.
fn find_legacy_group(
    groups: &[SkillGroup],
    granted: &SkillGroup,
    data: &GameDataBundle,
) -> Option<usize> {
    let gem = granted.gems.first()?;
    let skill_id = gem.skill_id.as_ref()?;
    let normalized = gem
        .level
        .map(|level| normalized_level(data, skill_id, level));
    groups.iter().position(|group| {
        group.source.is_none()
            && group.gems.first().is_some_and(|first| {
                first.skill_id.as_ref() == Some(skill_id)
                    && (first.level == gem.level || first.level == normalized)
            })
    })
}

/// Lets a plain group that holds the same skill and level as an item-granted group take over the
/// item slot of that group, as upstream does when it generates the granted groups. The
/// duplicate granted group is removed, its extra gems move to the adopted group, and the adopted
/// group becomes the main group when the granted group was the main group
/// (`CalcSetup.lua:1904-1909`, `:2081-2101`). The main group keeps pointing at the same group
/// when a removed group precedes it.
///
/// Returns `None` when no group changes.
pub(in crate::calc) fn with_adopted_legacy_groups(
    doc: &BuildDocument,
    data: &GameDataBundle,
) -> Option<AdoptedLegacyGroups> {
    let mut result: Option<AdoptedLegacyGroups> = None;
    let set_index = doc
        .skill_sets
        .iter()
        .position(|set| set.id == doc.active_skill_set)
        .or_else(|| (!doc.skill_sets.is_empty()).then_some(0))?;
    let mut granted_index = 0;
    let original_group_count = doc.skill_sets[set_index].groups.len();
    loop {
        let current = result.as_ref().map_or(doc, |adopted| &adopted.doc);
        let groups = &current.skill_sets[set_index].groups;
        let Some(granted) = groups.get(granted_index) else {
            break;
        };
        let original_index = result.as_ref().map_or(granted_index, |adopted| {
            adopted.original_indices[granted_index]
        });
        let original = &doc.skill_sets[set_index].groups[original_index];
        let is_item_group = original.slot.is_some()
            && original
                .source
                .as_deref()
                .is_some_and(|source| source.starts_with("Item:"));
        let Some(legacy_index) = is_item_group
            .then(|| find_legacy_group(groups, granted, data))
            .flatten()
        else {
            granted_index += 1;
            continue;
        };
        let target = result.get_or_insert_with(|| AdoptedLegacyGroups {
            doc: doc.clone(),
            original_indices: (0..original_group_count).collect(),
            group_indices: (0..original_group_count).collect(),
        });
        target.merge_groups(set_index, granted_index, legacy_index);
    }
    result
}

/// Gives the plain group the item slot, the extra gems, and the active gem settings of the
/// granted group.
fn merge_granted_group(legacy: &mut SkillGroup, granted: &SkillGroup) {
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

#[cfg(test)]
mod tests {
    use pob_core::FullDpsSkillRow;
    use pob_core::build_xml::BuildDocument;
    use pob_data_gen::game_data::GameDataBundle;

    use super::with_adopted_legacy_groups;

    const BUILD: &str = r#"<PathOfBuilding2><Build level="80" mainSocketGroup="2"/><Skills activeSkillSet="1">
        <SkillSet id="1">
          <Skill enabled="true"><Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14" quality="7"/>
            <Gem skillId="SupportA" nameSpec="Support A" level="1"/></Skill>
          <Skill enabled="true" slot="Weapon 1 Swap" source="Item:10:Skull Call">
            <Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14" quality="0"/></Skill>
          <Skill enabled="true"><Gem skillId="Other" nameSpec="Other" level="14"/></Skill>
        </SkillSet></Skills></PathOfBuilding2>"#;

    /// Game data with one skill that defines levels 1 to `highest`.
    fn data(highest: u32) -> Result<GameDataBundle, String> {
        let levels: Vec<_> = (1..=highest)
            .map(|level| {
                serde_json::json!({ "level": level, "level_requirement": 1,
                    "cost": {}, "reservation": {} })
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "game": "poe2", "upstream_commit": "t", "gems": [], "bases": [],
            "skills": [{
                "id": "SigilOfPowerPlayer", "name": "Sigil", "is_support": false,
                "cast_time": null, "base_effectiveness": null,
                "incremental_effectiveness": null, "damage_effectiveness": null,
                "skill_types": [], "require_skill_types": [], "add_skill_types": [],
                "exclude_skill_types": [], "levels": levels,
                "stat_sets": [{
                    "levels": [{ "level": 1, "actor_level": 1.0, "values": [],
                        "stat_interpolation": [] }],
                    "stat_map": {}, "constant_stats": [], "stat_keys": [], "base_flags": [],
                    "label": null
                }]
            }]
        }))
        .map_err(|e| e.to_string())
    }

    #[test]
    fn plain_group_with_the_granted_skill_takes_the_item_slot() -> Result<(), String> {
        let doc = BuildDocument::parse(BUILD).map_err(|e| e.to_string())?;
        let adopted = with_adopted_legacy_groups(&doc, &data(20)?).ok_or("no group adopted")?;
        let groups = &adopted.doc.skill_sets[0].groups;
        assert_eq!(groups[0].slot.as_deref(), Some("Weapon 1 Swap"));
        assert_eq!(groups[0].source.as_deref(), Some("Item:10:Skull Call"));
        assert_eq!(groups[0].gems.len(), 2);
        assert_eq!(groups[0].gems[0].quality, Some(0));
        assert_eq!(groups.len(), 2);
        assert!(groups[1].slot.is_none());
        assert_eq!(adopted.map_group_index(0), (0, false));
        assert_eq!(adopted.map_group_index(1), (0, true));
        assert_eq!(adopted.map_group_index(2), (1, false));
        Ok(())
    }

    #[test]
    fn granted_group_adopts_only_the_first_matching_plain_group() -> Result<(), String> {
        let xml = r#"<PathOfBuilding2><Build/><Skills><SkillSet id="1">
            <Skill enabled="true" slot="Weapon 1" source="Item:1:Staff">
                <Gem skillId="SigilOfPowerPlayer" level="14"/>
            </Skill>
            <Skill enabled="true"><Gem skillId="SigilOfPowerPlayer" level="14"/>
                <Gem skillId="SupportA" level="1"/></Skill>
            <Skill enabled="true"><Gem skillId="SigilOfPowerPlayer" level="14"/>
                <Gem skillId="SupportB" level="1"/></Skill>
        </SkillSet></Skills></PathOfBuilding2>"#;
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let adopted = with_adopted_legacy_groups(&doc, &data(20)?).ok_or("no group adopted")?;
        let groups = &adopted.doc.skill_sets[0].groups;
        assert_eq!(groups.len(), 2);
        assert_eq!(adopted.map_group_index(0), (0, true));
        assert_eq!(adopted.map_group_index(1), (0, false));
        assert_eq!(adopted.map_group_index(2), (1, false));
        assert_eq!(groups[0].gems[1].skill_id.as_deref(), Some("SupportA"));
        assert_eq!(groups[1].gems[1].skill_id.as_deref(), Some("SupportB"));

        let mut rows = [0, 1, 3].map(|index| FullDpsSkillRow::new(index, "Sigil", "Sigil", 1.0));
        adopted.align_full_dps_rows(&mut rows);
        assert_eq!(rows.map(|row| row.group_index), [1, 2, 3]);
        Ok(())
    }

    #[test]
    fn adopted_group_replaces_the_merged_granted_group_as_main_group() -> Result<(), String> {
        let doc = BuildDocument::parse(BUILD).map_err(|e| e.to_string())?;
        assert_eq!(doc.meta.main_socket_group, 2);
        let adopted = with_adopted_legacy_groups(&doc, &data(20)?).ok_or("no group adopted")?;
        assert_eq!(adopted.doc.meta.main_socket_group, 1);
        Ok(())
    }

    #[test]
    fn removed_granted_group_shifts_a_later_main_group() -> Result<(), String> {
        let xml = BUILD
            .replace("mainSocketGroup=\"2\"", "mainSocketGroup=\"3\"")
            .replace("</SkillSet>", "<Skill enabled=\"true\"/></SkillSet>");
        let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
        let adopted = with_adopted_legacy_groups(&doc, &data(20)?).ok_or("no group adopted")?;
        assert_eq!(adopted.doc.skill_sets[0].groups.len(), 3);
        assert_eq!(adopted.doc.meta.main_socket_group, 2);
        Ok(())
    }

    #[test]
    fn disabled_granted_group_still_adopts() -> Result<(), String> {
        let xml = BUILD.replacen(
            "<Skill enabled=\"true\" slot",
            "<Skill enabled=\"false\" slot",
            1,
        );
        let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
        let adopted = with_adopted_legacy_groups(&doc, &data(20)?).ok_or("no group adopted")?;
        assert_eq!(
            adopted.doc.skill_sets[0].groups[0].slot.as_deref(),
            Some("Weapon 1 Swap")
        );
        Ok(())
    }

    #[test]
    fn granted_level_above_the_skill_levels_matches_the_normalized_level() -> Result<(), String> {
        let xml = BUILD.replace("level=\"14\" quality=\"0\"", "level=\"21\" quality=\"0\"");
        let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
        assert!(with_adopted_legacy_groups(&doc, &data(14)?).is_some());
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
        assert!(with_adopted_legacy_groups(&doc, &data(20)?).is_none());
        Ok(())
    }
}
