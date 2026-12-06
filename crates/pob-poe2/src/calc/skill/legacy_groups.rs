//! Adoption of socket groups that predate item-granted skill groups (`CalcSetup.lua:1880-1960`).

use pob_core::FullDpsSkillRow;
use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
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

    fn merge_groups(
        &mut self,
        set_index: usize,
        granted_index: usize,
        legacy_index: usize,
        data: &GameDataBundle,
    ) {
        let remap = |index| {
            let index = if index == granted_index {
                legacy_index
            } else {
                index
            };
            index - usize::from(index > granted_index)
        };
        let main = usize::try_from(self.doc.meta.main_socket_group)
            .ok()
            .and_then(|main| main.checked_sub(1));
        let granted_is_main = main == Some(granted_index);
        let groups = &mut self.doc.skill_sets[set_index].groups;
        let granted = groups.remove(granted_index);
        let selected_gem = granted_is_main
            .then(|| selected_active_gem_index(&granted, data))
            .flatten();
        merge_granted_group(
            &mut groups[remap(legacy_index)],
            &granted,
            selected_gem,
            data,
        );
        self.original_indices.remove(granted_index);
        for index in &mut self.group_indices {
            *index = remap(*index);
        }
        if let Some(main) = main {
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
        target.merge_groups(set_index, granted_index, legacy_index, data);
    }
    result
}

fn same_granted_gem(left: &GemSpec, right: &GemSpec) -> bool {
    match (&left.skill_id, &right.skill_id) {
        (Some(a), Some(b)) => a == b,
        (None, None) => left.gem_id == right.gem_id && left.name_spec == right.name_spec,
        _ => false,
    }
}

fn is_enabled_active_gem(gem: &GemSpec, data: &GameDataBundle) -> bool {
    gem.enabled && super::gem_skill(data, gem).is_some_and(|skill| !skill.is_support)
}

/// Gem index selected by `group.main_active_skill`, matching `find_main_skill` clamping.
fn selected_active_gem_index(group: &SkillGroup, data: &GameDataBundle) -> Option<usize> {
    let active_indices: Vec<usize> = group
        .gems
        .iter()
        .enumerate()
        .filter_map(|(index, gem)| is_enabled_active_gem(gem, data).then_some(index))
        .collect();
    if active_indices.is_empty() {
        return None;
    }
    let pick = usize::try_from(group.main_active_skill)
        .ok()
        .unwrap_or(1)
        .saturating_sub(1)
        .min(active_indices.len() - 1);
    Some(active_indices[pick])
}

/// 1-based active-skill position of `gem_index` in `group`.
fn active_skill_position(
    group: &SkillGroup,
    gem_index: usize,
    data: &GameDataBundle,
) -> Option<u32> {
    let position = group
        .gems
        .iter()
        .enumerate()
        .filter(|(_, gem)| is_enabled_active_gem(gem, data))
        .position(|(index, _)| index == gem_index)?;
    u32::try_from(position + 1).ok()
}

fn preserve_granted_selection(
    legacy: &mut SkillGroup,
    granted: &SkillGroup,
    selected_index: usize,
    data: &GameDataBundle,
) {
    let Some(source_gem) = granted.gems.get(selected_index) else {
        return;
    };
    let dest_index = if selected_index == 0 {
        (!legacy.gems.is_empty()).then_some(0)
    } else {
        legacy
            .gems
            .iter()
            .position(|gem| same_granted_gem(gem, source_gem))
    };
    let Some(dest_index) = dest_index else {
        return;
    };
    legacy.gems[dest_index].enabled = true;
    if source_gem.skill_part.is_some() {
        legacy.gems[dest_index].skill_part = source_gem.skill_part;
    }
    if let Some(position) = active_skill_position(legacy, dest_index, data) {
        legacy.main_active_skill = position;
    }
}

/// Gives the plain group the item slot, the extra gems, and the active gem settings of the
/// granted group. When `selected_gem` is set, preserves the granted group's selected active skill
/// and explicit skill part on the adopted group.
fn merge_granted_group(
    legacy: &mut SkillGroup,
    granted: &SkillGroup,
    selected_gem: Option<usize>,
    data: &GameDataBundle,
) {
    legacy.source.clone_from(&granted.source);
    legacy.slot.clone_from(&granted.slot);
    for extra in granted.gems.iter().skip(1) {
        if !legacy.gems.iter().any(|gem| same_granted_gem(gem, extra)) {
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
    if let Some(selected_index) = selected_gem {
        preserve_granted_selection(legacy, granted, selected_index, data);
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

    fn skill_entry(id: &str, name: &str, highest: u32) -> serde_json::Value {
        let levels: Vec<_> = (1..=highest)
            .map(|level| {
                serde_json::json!({ "level": level, "level_requirement": 1,
                    "cost": {}, "reservation": {} })
            })
            .collect();
        serde_json::json!({
            "id": id, "name": name, "is_support": false,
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
        })
    }

    /// Game data with one skill that defines levels 1 to `highest`.
    fn data(highest: u32) -> Result<GameDataBundle, String> {
        serde_json::from_value(serde_json::json!({
            "game": "poe2", "upstream_commit": "t", "gems": [], "bases": [],
            "skills": [skill_entry("SigilOfPowerPlayer", "Sigil", highest)]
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

    fn multi_skill_data() -> Result<GameDataBundle, String> {
        serde_json::from_value(serde_json::json!({
            "game": "poe2", "upstream_commit": "t", "gems": [], "bases": [],
            "skills": [
                skill_entry("SigilOfPowerPlayer", "Sigil", 20),
                skill_entry("LegacyExtra", "Legacy Extra", 20),
                skill_entry("GrantedExtra", "Granted Extra", 20),
            ]
        }))
        .map_err(|e| e.to_string())
    }

    #[test]
    fn explicit_active_skill_and_part_on_adopted_granted_group_survive_adoption()
    -> Result<(), String> {
        let bundle = multi_skill_data()?;
        let xml = r#"<PathOfBuilding2><Build level="80" mainSocketGroup="2"/>
          <Skills activeSkillSet="1"><SkillSet id="1">
            <Skill enabled="true" mainActiveSkill="2">
              <Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14" skillPart="1"/>
              <Gem skillId="LegacyExtra" nameSpec="Legacy Extra" level="14"/>
            </Skill>
            <Skill enabled="true" mainActiveSkill="2" slot="Weapon 1 Swap" source="Item:10:Skull Call">
              <Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14" skillPart="3"/>
              <Gem skillId="GrantedExtra" nameSpec="Granted Extra" level="14" skillPart="2"/>
            </Skill>
          </SkillSet></Skills></PathOfBuilding2>"#;
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let adopted = with_adopted_legacy_groups(&doc, &bundle).ok_or("no group adopted")?;
        let group = &adopted.doc.skill_sets[0].groups[0];
        // GrantedExtra appended after LegacyExtra shifts from active index 2 to 3.
        assert_eq!(adopted.doc.meta.main_socket_group, 1);
        assert_eq!(group.main_active_skill, 3);
        assert_eq!(group.gems[2].skill_id.as_deref(), Some("GrantedExtra"));
        assert_eq!(group.gems[2].skill_part, Some(2));

        // Selecting active skill 1 on the granted group keeps its explicit skill part over legacy.
        let xml_first = xml.replacen(
            "mainActiveSkill=\"2\" slot",
            "mainActiveSkill=\"1\" slot",
            1,
        );
        let doc_first = BuildDocument::parse(&xml_first).map_err(|e| e.to_string())?;
        let adopted_first =
            with_adopted_legacy_groups(&doc_first, &bundle).ok_or("no group adopted")?;
        let first_group = &adopted_first.doc.skill_sets[0].groups[0];
        assert_eq!(first_group.main_active_skill, 1);
        assert_eq!(first_group.gems[0].skill_part, Some(3));

        // When the legacy group is already the main group, its own selection stays intact.
        let xml_legacy = xml.replacen("mainSocketGroup=\"2\"", "mainSocketGroup=\"1\"", 1);
        let doc_legacy = BuildDocument::parse(&xml_legacy).map_err(|e| e.to_string())?;
        let adopted_legacy =
            with_adopted_legacy_groups(&doc_legacy, &bundle).ok_or("no group adopted")?;
        let legacy_group = &adopted_legacy.doc.skill_sets[0].groups[0];
        assert_eq!(legacy_group.main_active_skill, 2);
        assert_eq!(legacy_group.gems[0].skill_part, Some(1));
        Ok(())
    }
}
