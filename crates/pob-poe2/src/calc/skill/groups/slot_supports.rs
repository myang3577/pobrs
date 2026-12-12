//! The supports that a build from before the granted groups has in the slot of an item.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{GemSpec, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;

use super::add_gem;
use super::item_skills::ItemSkill;
use crate::calc::skill::gem_skill;

/// The plain groups with supports in each slot. The supports also support the skills of the item
/// in the slot (`migrateLegacySlotSupports`, `CalcSetup.lua:799-811`).
pub(super) struct SlotSupports<'a> {
    groups: BTreeMap<&'a str, Vec<&'a SkillGroup>>,
    data: &'a GameDataBundle,
    /// Slots whose supports a granted group has.
    used: BTreeSet<String>,
}

impl<'a> SlotSupports<'a> {
    pub(super) fn of_groups(groups: &'a [SkillGroup], data: &'a GameDataBundle) -> Self {
        let mut slots: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for group in groups.iter().filter(|group| group.source.is_none()) {
            if let Some(slot) = group.slot.as_deref().filter(|_| has_support(group, data)) {
                slots.entry(slot).or_default().push(group);
            }
        }
        Self {
            groups: slots,
            data,
            used: BTreeSet::new(),
        }
    }

    /// Adds the supports in the slot of `skill` to its group. `original` is this group in the
    /// original build.
    ///
    /// Returns whether `original` is one of the plain groups with supports in the slot. Upstream
    /// then clears the slot of the group, so the next calculation removes it and adds a new group
    /// that has only the skill (`CalcSetup.lua:2010-2019`, `:2131-2150`).
    pub(super) fn add_to(
        &mut self,
        skill: &ItemSkill<'_>,
        group: &mut SkillGroup,
        original: Option<&SkillGroup>,
    ) -> bool {
        let Some(slot_groups) = self.groups.get(skill.slot) else {
            return false;
        };
        self.used.insert(skill.slot.to_owned());
        if original.is_some_and(|own| slot_groups.contains(&own)) {
            return true;
        }
        if skill.supports {
            for gem in slot_groups.iter().flat_map(|group| &group.gems) {
                if is_support(gem, self.data) {
                    add_gem(group, gem);
                }
            }
        }
        false
    }

    /// Clears the slot of the plain groups whose supports a granted group has.
    pub(super) fn clear_slots(&self, groups: &mut [SkillGroup]) {
        for group in groups.iter_mut().filter(|group| group.source.is_none()) {
            let used = group
                .slot
                .as_ref()
                .is_some_and(|slot| self.used.contains(slot));
            if used && has_support(group, self.data) {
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
    use pob_core::build_xml::BuildDocument;
    use pob_data_gen::game_data::GameDataBundle;

    use crate::calc::skill::groups::tests::{item_groups, multi_skill_data, parse};
    use crate::calc::skill::groups::with_item_groups;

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

    #[test]
    fn a_plain_group_in_the_slot_keeps_only_its_own_supports() -> Result<(), String> {
        let (data, doc) = sigil_in_the_slot()?;
        let granted = item_groups(&doc, &data).ok_or("no change")?;
        let gems = &granted.doc.skill_sets[0].groups[0].gems;
        let ids: Vec<_> = gems.iter().map(|gem| gem.skill_id.as_deref()).collect();
        assert_eq!(ids, [Some("SigilOfPowerPlayer"), Some("LegacyExtra")]);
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
        let groups = &granted.doc.skill_sets[0].groups;
        let ids: Vec<_> = groups
            .iter()
            .map(|group| {
                group
                    .gems
                    .iter()
                    .map(|gem| gem.skill_id.as_deref())
                    .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(
            ids,
            [
                vec![Some("GrantedExtra")],
                vec![Some("GrantedExtra")],
                vec![Some("SigilOfPowerPlayer")]
            ]
        );
        assert_eq!(granted.doc.meta.main_socket_group, 1);
        Ok(())
    }

    #[test]
    fn a_main_group_that_the_tree_moves_also_replaces_a_plain_group_in_the_slot()
    -> Result<(), String> {
        let (data, mut doc) = sigil_in_the_slot()?;
        doc.meta.main_socket_group = 1;
        // The items alone keep main group 1. The tree groups of the same pass moved it from 2,
        // so upstream calculates again (`CalcSetup.lua:2155-2167`).
        let mut start = doc.clone();
        start.meta.main_socket_group = 2;
        let granted = with_item_groups(&doc, &start, &data, |_| false).ok_or("no change")?;
        let groups = &granted.doc.skill_sets[0].groups;
        let sigil = groups.iter().find(|group| {
            group.gems.first().and_then(|gem| gem.skill_id.as_deref()) == Some("SigilOfPowerPlayer")
        });
        let sigil = sigil.ok_or("no sigil group")?;
        assert_eq!(sigil.gems.len(), 1);
        assert!(
            with_item_groups(&doc, &doc, &data, |_| false)
                .is_some_and(|kept| { kept.doc.skill_sets[0].groups[0].gems.len() == 2 })
        );
        Ok(())
    }
}
