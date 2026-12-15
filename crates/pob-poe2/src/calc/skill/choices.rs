//! What the user can choose about the main skill (`Build.lua:2059-2195`).

use pob_core::build_xml::BuildDocument;
use pob_core::skills::choices::{
    MinionChoices, MinionOption, MinionSource, SkillChoices, choice_names,
};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, MinionItemSource, SkillDef};

use super::minions::{Origin, minion_kind, minion_kinds, minion_skill, minion_skills};
use super::{MainSkill, selected_stat_set_index};
use crate::calc::offence::{ResolvedSkill, resolve_skill};
use crate::calc::setup::Env;

/// 1-based position of the index `index`.
fn position(index: usize) -> u32 {
    u32::try_from(index).map_or(u32::MAX, |index| index.saturating_add(1))
}

/// Labels of the stat sets of `skill`. `PoE` 2 always shows the stat set dropdown for an active
/// effect, disabling it when there is a single choice (`Build.lua:2112-2118,2188-2195`).
fn stat_set_names(skill: &SkillDef) -> Vec<String> {
    skill
        .stat_sets
        .iter()
        .map(|set| set.label.clone().unwrap_or_else(|| skill.name.clone()))
        .collect()
}

/// The choices of the skill `main` in the slot `slot`.
pub(in crate::calc) fn skill_choices(
    env: &Env,
    main: &MainSkill<'_>,
    slot: Option<&str>,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> SkillChoices {
    let resolved = resolve_skill(env, main, slot, data, constants);
    let stages = main.gem.and_then(|gem| gem.skill_stage_count).unwrap_or(1);
    let mines = main.gem.and_then(|gem| gem.skill_mine_count).unwrap_or(0);
    let parts = choice_names(
        main.skill
            .parts
            .iter()
            .map(|part| part.name.clone())
            .collect(),
    );
    let part = main
        .gem
        .and_then(|gem| gem.skill_part)
        .filter(|_| !parts.is_empty())
        .unwrap_or(1);
    SkillChoices {
        parts,
        part,
        stages: resolved.has_stages.then_some(stages),
        mines: resolved.setup.skill_flags.contains("mine").then_some(mines),
        stat_sets: stat_set_names(main.skill),
        stat_set: position(selected_stat_set_index(main.skill, main.gem)),
        minion: minion_choices(env, main, &resolved, doc, data),
    }
}

fn minion_choices(
    env: &Env,
    main: &MainSkill<'_>,
    resolved: &ResolvedSkill,
    doc: &BuildDocument,
    data: &GameDataBundle,
) -> Option<MinionChoices> {
    let origin = Origin::of(main.skill);
    if resolved.disabled || (origin == Origin::Summoned && main.skill.minion_list.is_empty()) {
        return None;
    }
    let choice = main.gem.map(|gem| &gem.minion);
    let kind = minion_kind(env, main.skill, choice, data);
    let skills = kind.map_or_else(Vec::new, |kind| minion_skills(&kind, &resolved.setup, data));
    let used = kind.and_then(|kind| minion_skill(&kind, main.skill, &resolved.setup, choice, data));
    let (source, options, selected) = if main.skill.minion_item_source == MinionItemSource::ItemSet
    {
        let sets = MinionOption::item_sets(doc);
        let chosen = main
            .gem
            .and_then(|gem| Some(gem.skill_minion_item_set?.to_string()));
        let selected = sets.iter().find(|set| Some(&set.id) == chosen.as_ref());
        let selected = selected.or_else(|| sets.first()).map(|set| set.id.clone());
        (MinionSource::ItemSets, sets, selected)
    } else {
        let options = minion_kinds(env, main.skill, data)
            .into_iter()
            .map(|kind| MinionOption {
                id: kind.id.to_owned(),
                name: kind.def.name.clone(),
            })
            .collect();
        let source = match origin {
            Origin::Summoned => MinionSource::Skill,
            Origin::Spectre => MinionSource::Spectres,
            Origin::Beast => MinionSource::Beasts,
        };
        (source, options, kind.map(|kind| kind.id.to_owned()))
    };
    Some(MinionChoices {
        source,
        options,
        selected,
        skills: skills.iter().map(|skill| skill.name.clone()).collect(),
        skill: used.map_or(1, |used| position(used.index)),
        stat_sets: used.map_or_else(Vec::new, |used| stat_set_names(used.skill)),
        stat_set: used.map_or(1, |used| position(used.stat_set_index)),
    })
}
