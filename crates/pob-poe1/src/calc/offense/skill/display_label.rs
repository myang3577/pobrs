//! The display label of a socket group (`group.displayLabel` in `CalcSetup.lua`).

use pob_core::build_xml::{GemSpec, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::super::super::buffs::gems;

/// The label of a group: its own label, or the name of the granted effect of each enabled active
/// gem (`group.displayLabel` in `CalcSetup.lua:1989-2001`).
#[must_use]
pub fn group_display_label(group: &SkillGroup, data: &GameDataBundle) -> String {
    group.display_label(
        group
            .gems
            .iter()
            .filter(|gem| gem.enabled)
            .filter_map(|gem| granted_effect(data, gem))
            .filter(|skill| !skill.is_support)
            .map(|skill| skill.name.as_str()),
    )
}

/// The primary granted effect of the gem (`gemData.grantedEffect`), or the skill of an item
/// (`gemInstance.grantedEffect`). A Vaal gem gives only its Vaal skill.
fn granted_effect<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a SkillDef> {
    gems::resolve_gem(data, gem).map_or_else(
        || gem.skill_id.as_deref().and_then(|id| data.skill_by_id(id)),
        |def| data.skill_by_id(&def.granted_effect_id),
    )
}
