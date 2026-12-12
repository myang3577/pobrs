//! The supports that a build from before the granted groups has in the slot of an item.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{GemSpec, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;

use super::item_skills::ItemSkill;
use super::{ItemGroups, add_gem};
use crate::calc::skill::gem_skill;

/// The plain groups with supports in each slot. The supports also support the skills of the item
/// in the slot (`migrateLegacySlotSupports`, `CalcSetup.lua:799-811`).
pub(super) struct SlotSupports<'a> {
    /// Indices of the groups in each slot, in the original build.
    groups: BTreeMap<&'a str, Vec<usize>>,
    original: &'a [SkillGroup],
    data: &'a GameDataBundle,
    /// Slots whose supports a granted group has.
    used: BTreeSet<&'a str>,
}

impl<'a> SlotSupports<'a> {
    pub(super) fn of_groups(groups: &'a [SkillGroup], data: &'a GameDataBundle) -> Self {
        let mut slots: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (index, group) in groups.iter().enumerate() {
            if group.source.is_some() || !has_support(group, data) {
                continue;
            }
            if let Some(slot) = group.slot.as_deref() {
                slots.entry(slot).or_default().push(index);
            }
        }
        Self {
            groups: slots,
            original: groups,
            data,
            used: BTreeSet::new(),
        }
    }

    /// Adds the supports of the plain groups in the slot of `skill` to its group.
    pub(super) fn add_to(&mut self, skill: &ItemSkill<'_>, group: &mut SkillGroup) {
        let Some((&slot, slot_groups)) = self.groups.get_key_value(skill.slot) else {
            return;
        };
        self.used.insert(slot);
        if !skill.supports {
            return;
        }
        let gems = slot_groups
            .iter()
            .flat_map(|&index| &self.original[index].gems);
        for gem in gems {
            if is_support(gem, self.data) {
                add_gem(group, gem);
            }
        }
    }

    /// Clears the slot of the plain groups whose supports a granted group has, also when one of
    /// them became that granted group. The next calculation does not find such a granted group
    /// by its slot, so it replaces the group with a new one (`CalcSetup.lua:2025-2029`).
    pub(super) fn clear_slots(&self, result: &mut ItemGroups) {
        let migrated: BTreeSet<usize> = (self.used.iter())
            .filter_map(|slot| self.groups.get(slot))
            .flatten()
            .copied()
            .collect();
        let set = &mut result.doc.skill_sets[result.set_index];
        for (group, original) in set.groups.iter_mut().zip(&result.original_indices) {
            if original.is_some_and(|original| migrated.contains(&original)) {
                group.slot = None;
            }
        }
    }
}

fn has_support(group: &SkillGroup, data: &GameDataBundle) -> bool {
    group.gems.iter().any(|gem| is_support(gem, data))
}

fn is_support(gem: &GemSpec, data: &GameDataBundle) -> bool {
    gem_skill(data, gem).is_some_and(|skill| skill.is_support)
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::{BuildDocument, SkillGroup};
    use pob_data_gen::game_data::GameDataBundle;

    use crate::calc::skill::groups::tests::{item_groups, multi_skill_data, parse};

    const BUILD: &str = r#"<PathOfBuilding2><Build level="80"/><Skills activeSkillSet="1">
      <SkillSet id="1">
        <Skill enabled="true"><Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14"/></Skill>
        <Skill enabled="true" slot="Weapon 1 Swap" source="Item:10:Skull Call">
          <Gem skillId="SigilOfPowerPlayer" nameSpec="Sigil" level="14"/></Skill>
        <Skill enabled="false" slot="Weapon 1 Swap">
          <Gem skillId="LegacyExtra" nameSpec="Legacy Extra" level="14"/>
          <Gem skillId="GrantedExtra" nameSpec="Granted Extra" level="1"/></Skill>
        <Skill enabled="true" slot="Helmet">
          <Gem skillId="GrantedExtra" nameSpec="Granted Extra" level="2"/></Skill>
      </SkillSet></Skills></PathOfBuilding2>"#;

    #[test]
    fn supports_in_the_slot_of_an_item_support_its_skill() -> Result<(), String> {
        let mut data = multi_skill_data()?;
        data.skills[2].is_support = true;
        let doc = parse(BUILD)?;
        // The level decides whether the plain sigil adopts the skill of the item.
        for level in [14, 13] {
            let mut doc = doc.clone();
            doc.skill_sets[0].groups[0].gems[0].level = Some(level);
            let granted = item_groups(&doc, &data).ok_or("no change")?;
            let groups = &granted.doc.skill_sets[0].groups;
            let first_id = |index: usize| {
                let first = groups[index].gems.first();
                first.and_then(|gem| gem.skill_id.as_deref())
            };
            let index = (0..groups.len())
                .find(|&index| groups[index].slot.as_deref() == Some("Weapon 1 Swap"))
                .ok_or("no group of the item")?;
            // The plain sigil group adopts the group of the item.
            assert_eq!(index == 0, level == 14);
            let gems: Vec<_> = groups[index].gems.iter().map(|gem| gem.level).collect();
            assert_eq!(gems, [Some(14), Some(1)]);
            let plain = (0..groups.len())
                .find(|&index| first_id(index) == Some("LegacyExtra"))
                .ok_or("no plain group")?;
            assert_eq!(groups[plain].slot, None);
            assert_eq!(groups[plain + 1].slot.as_deref(), Some("Helmet"));
        }
        Ok(())
    }

    /// A build whose plain sigil group is in the slot of the item, with its own support.
    fn sigil_in_the_slot() -> Result<(GameDataBundle, BuildDocument), String> {
        let mut data = multi_skill_data()?;
        data.skills[1].is_support = true;
        data.skills[2].is_support = true;
        let mut doc = parse(BUILD)?;
        let groups = &mut doc.skill_sets[0].groups;
        groups[0].slot = groups[1].slot.clone();
        let mut support = groups[2].gems[0].clone();
        support.skill_id = Some("LegacyExtra".to_owned());
        groups[0].gems.push(support);
        groups[2].gems.remove(0);
        Ok((data, doc))
    }

    fn skill_ids(groups: &[SkillGroup]) -> Vec<Vec<Option<&str>>> {
        (groups.iter())
            .map(|group| {
                group
                    .gems
                    .iter()
                    .map(|gem| gem.skill_id.as_deref())
                    .collect()
            })
            .collect()
    }

    /// The plain sigil group takes over the group of the item, gets the other supports in the
    /// slot, and loses its slot, as all plain groups whose supports moved
    /// (`CalcSetup.lua:2020-2029`). The next pass does not find the group by its slot, so it
    /// removes the group and adds a new one with only the sigil.
    #[test]
    fn a_plain_group_in_the_slot_is_replaced_in_the_next_pass() -> Result<(), String> {
        let (data, doc) = sigil_in_the_slot()?;
        let first = item_groups(&doc, &data).ok_or("no change")?;
        let groups = &first.doc.skill_sets[0].groups;
        assert_eq!(
            skill_ids(groups)[0],
            [
                Some("SigilOfPowerPlayer"),
                Some("LegacyExtra"),
                Some("GrantedExtra")
            ]
        );
        assert_eq!(groups[0].slot, None);
        let second = item_groups(&first.doc, &data).ok_or("no change")?;
        assert_eq!(
            skill_ids(&second.doc.skill_sets[0].groups),
            [
                vec![Some("GrantedExtra")],
                vec![Some("GrantedExtra")],
                vec![Some("SigilOfPowerPlayer")]
            ]
        );
        assert!(item_groups(&second.doc, &data).is_none());
        Ok(())
    }

    #[test]
    fn a_new_calculation_replaces_a_plain_group_in_the_slot() -> Result<(), String> {
        let (data, mut doc) = sigil_in_the_slot()?;
        // The item group merges into the sigil group, so main group 3 becomes group 2. Upstream
        // calculates again, and the sigil group, whose slot it cleared, is replaced by a new group
        // with only the sigil (`CalcSetup.lua:2155-2167`).
        doc.meta.main_socket_group = 3;
        let granted = item_groups(&doc, &data).ok_or("no change")?;
        assert_eq!(
            skill_ids(&granted.doc.skill_sets[0].groups),
            [
                vec![Some("GrantedExtra")],
                vec![Some("GrantedExtra")],
                vec![Some("SigilOfPowerPlayer")]
            ]
        );
        assert_eq!(granted.doc.meta.main_socket_group, 1);
        Ok(())
    }
}
