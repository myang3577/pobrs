//! Which support gems support a skill gem, without a build.

use pob_core::Game;
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef};

/// The skills that `gem` grants.
pub(super) fn granted_skills<'a>(
    data: &'a GameDataBundle,
    gem: &'a GemDef,
) -> impl Iterator<Item = &'a SkillDef> {
    [
        Some(&gem.granted_effect_id),
        gem.secondary_granted_effect_id.as_ref(),
    ]
    .into_iter()
    .flatten()
    .chain(&gem.additional_granted_effect_ids)
    .filter_map(|id| data.skill_by_id(id))
}

/// Whether the support gem `support` supports a skill of the skill gem `gem`. No other support and
/// no item changes the skill.
#[must_use]
pub fn gem_supports(data: &GameDataBundle, support: &GemDef, gem: &GemDef) -> bool {
    let supports_skill = match data.game {
        Game::Poe1 => pob_poe1::calc::supports_skill,
        Game::Poe2 => pob_poe2::calc::supports_skill,
    };
    support.is_support
        && !gem.is_support
        && granted_skills(data, support)
            .filter(|skill| skill.is_support)
            .any(|support| {
                granted_skills(data, gem)
                    .filter(|skill| !skill.is_support)
                    .any(|skill| supports_skill(support, skill))
            })
}
