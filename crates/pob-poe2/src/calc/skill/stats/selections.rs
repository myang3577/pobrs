//! The selected stat set of a skill, and the replacement of saved selections whose skill no longer
//! has that set.

use std::collections::BTreeMap;

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_data_gen::game_data::SkillDef;

use super::super::granted_effects::active_skills;
use super::super::minions::{minion_kind, minion_skills};
use super::super::{BuildOptions, SkillSetup};
use crate::calc::Poe2GameData;
use crate::calc::buffs;
use crate::calc::setup::Env;

/// Zero-based index of a saved one-based stat set number. Missing sets select the first set.
pub(in crate::calc) fn resolved_index(skill: &SkillDef, saved: Option<u32>) -> usize {
    saved
        .and_then(|set| usize::try_from(set.checked_sub(1)?).ok())
        .filter(|&index| index < skill.stat_sets.len())
        .unwrap_or(0)
}

/// Resolves the 0-based active `stat_sets` index for `skill` from `gem.stat_set_indexes`.
pub(in crate::calc) fn selected_stat_set_index(skill: &SkillDef, gem: Option<&GemSpec>) -> usize {
    let saved = gem.and_then(|g| g.stat_set_indexes.get(&skill.id)).copied();
    resolved_index(skill, saved)
}

/// The setup of the selected stat set of a skill, before its supports and levels.
pub(in crate::calc::skill) fn selected_stat_set(
    skill: &SkillDef,
    gem: Option<&GemSpec>,
    options: &BuildOptions<'_>,
) -> SkillSetup {
    let index = options.minion.map_or_else(
        || selected_stat_set_index(skill, gem),
        |minion| minion.stat_set_index,
    );
    let mut setup = SkillSetup {
        types: skill.skill_types.iter().cloned().collect(),
        skill_flags: super::base_flags(skill, index),
        stat_set_index: index,
        info_message: skill
            .stat_sets
            .get(index)
            .and_then(|set| set.info_message.clone()),
        summon_name: options.minion.map(|minion| minion.summon.name.clone()),
        ..SkillSetup::default()
    };
    // Burning ground and other ignite spells set fakeHit directly in their base flags.
    if setup.skill_flags.contains("fakeHit") {
        setup
            .text_data
            .insert("fakeHitAilment".to_owned(), "Ignite".to_owned());
    }
    setup
}

fn reset_missing<K: Ord>(selections: &mut BTreeMap<K, u32>, key: &K, skill: &SkillDef) {
    if let Some(saved) = selections.get_mut(key)
        && resolved_index(skill, Some(*saved)) == 0
    {
        *saved = 1;
    }
}

fn normalize_group(group: &mut SkillGroup, env: &Env<'_>, game: &Poe2GameData<'_>) {
    let mut fixed = group.gems.clone();
    for (index, main) in active_skills(&group.gems, game.data) {
        let gem = &mut fixed[index];
        reset_missing(&mut gem.stat_set_indexes, &main.skill.id, main.skill);
        let Some(selections) = gem.minion.stat_sets.get_mut(&main.skill.id) else {
            continue;
        };
        let Some(kind) = minion_kind(env, main.skill, main.gem.map(|gem| &gem.minion), game.data)
        else {
            continue;
        };
        let (setup, _) = buffs::build_group_skill(env, &main, game.data, game.constants);
        for (index, minion_skill) in minion_skills(&kind, &setup, game.data)
            .into_iter()
            .enumerate()
        {
            if let Ok(number) = u32::try_from(index + 1) {
                reset_missing(selections, &number, minion_skill);
            }
        }
    }
    group.gems = fixed;
}

/// Repairs the sidebar and Calcs selections independently before the build is saved.
pub(in crate::calc) fn with_valid_stat_sets(
    doc: &BuildDocument,
    env: &Env<'_>,
    game: &Poe2GameData<'_>,
) -> Option<BuildDocument> {
    let mut fixed = None;
    for (set_index, set) in doc.skill_sets.iter().enumerate() {
        for (group_index, group) in set.groups.iter().enumerate() {
            let has_selection = group.gems.iter().any(|gem| {
                !gem.stat_set_indexes.is_empty()
                    || !gem.calcs.stat_set_indexes.is_empty()
                    || !gem.minion.stat_sets.is_empty()
                    || !gem.calcs.minion.stat_sets.is_empty()
            });
            if !has_selection {
                continue;
            }
            let env = env.of_group(doc, group);
            let mut normalized = group.clone();
            normalize_group(&mut normalized, env, game);
            normalized.swap_calcs_choices();
            normalize_group(&mut normalized, env, game);
            normalized.swap_calcs_choices();
            if normalized != *group {
                let fixed = fixed.get_or_insert_with(|| doc.clone());
                fixed.skill_sets[set_index].groups[group_index] = normalized;
            }
        }
    }
    fixed
}
