//! The effects that a gem grants, and the global effect toggles that enable them.

use pob_core::build_xml::GemSpec;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use crate::calc::skill;

/// The effects that `gem` grants, each with whether it is enabled.
pub(in crate::calc) fn granted_effects<'a>(
    data: &'a GameDataBundle,
    gem: &GemSpec,
) -> Vec<(&'a SkillDef, bool)> {
    let Some(primary) = skill::gem_skill(data, gem) else {
        return Vec::new();
    };
    let additional = skill::gem_def(data, gem)
        .map_or(&[][..], |def| def.additional_granted_effect_ids.as_slice())
        .iter()
        .filter_map(|id| data.skill_by_id(id));
    // `CalcSetup.lua:2268`: the `enableGlobal<index>` toggle only gates effects with a global
    // effect. The game data has no `grantedEffectDisplayOrder`, which upstream uses to move a
    // later effect to the second toggle, so the effects after the second stay enabled.
    std::iter::once(primary)
        .chain(additional)
        .enumerate()
        .map(|(idx, effect)| {
            let toggle = match idx {
                0 => gem.enable_global1,
                1 => gem.enable_global2,
                _ => true,
            };
            (effect, toggle || !has_global_effect(effect))
        })
        .collect()
}

/// Upstream `hasGlobalEffect` (`Data.lua:72-82`): a base modifier or a skill stat map entry of
/// the effect has a `GlobalEffect` tag.
fn has_global_effect(effect: &SkillDef) -> bool {
    effect.stat_sets.iter().any(|set| {
        set.base_mods
            .iter()
            .chain(set.stat_map.values().flat_map(|mapping| {
                mapping
                    .mods
                    .iter()
                    .chain(mapping.groups.iter().flat_map(|group| &group.mods))
            }))
            .any(|template| template.tags.iter().any(|t| t.tag_type == "GlobalEffect"))
    })
}
