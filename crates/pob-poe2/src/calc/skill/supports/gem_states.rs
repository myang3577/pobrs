//! The level and the quality of the gems of a skill group, and why a gem does nothing.

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::skills::gem_state::{GemBonusSource, GemState, InactiveGem, gem_bonuses};
use pob_data_gen::game_data::SkillDef;

use super::super::granted_effects::active_skills;
use super::super::{MainSkill, active_skill_set, gem_skill};
use super::{gem_level, link_supports, support_candidates, support_effects};
use crate::calc::offence::resolve_skill;
use crate::calc::setup::{Env, weapon_sets};
use crate::calc::{Poe2GameData, with_changed_gems};

/// The states of the gems of skill group `group_index` of the active skill set. Empty when the
/// group does not exist.
#[must_use]
pub fn gem_states(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    group_index: usize,
) -> Vec<GemState> {
    let (resolved, env) = weapon_sets::resolve(doc, game, pob_core::CalcMode::Effective);
    let changed = with_changed_gems(&resolved, &env, game);
    let group = |doc| active_skill_set(doc).and_then(|set| set.groups.get(group_index));
    let (Some(own), Some(group)) = (group(doc), group(changed.as_ref())) else {
        return Vec::new();
    };
    let gems = GroupGems {
        env: env.of_group(&changed, group),
        group,
        actives: active_skills(&group.gems, game.data).collect(),
        game,
    };
    let pairs = own.gems.iter().zip(&group.gems).enumerate();
    pairs
        .map(|(index, (own, gem))| gems.state(index, own, gem))
        .collect()
}

/// The gems of a skill group, with the skills that they give.
struct GroupGems<'e, 'a> {
    env: &'e Env<'e>,
    group: &'a SkillGroup,
    /// The active skills, each with the index of its gem.
    actives: Vec<(usize, MainSkill<'a>)>,
    game: Poe2GameData<'a>,
}

impl GroupGems<'_, '_> {
    /// The state of the gem `gem`, which the modifiers of the build changed from `own`.
    fn state(&self, index: usize, own: &GemSpec, gem: &GemSpec) -> GemState {
        let Poe2GameData {
            data, constants, ..
        } = self.game;
        let (own_level, own_quality) = (own.level.unwrap_or(1), own.quality.unwrap_or(0));
        let quality = gem.quality.unwrap_or(0);
        let slot = self.group.slot.as_deref();
        let actives = self.actives.iter().filter(|(owner, _)| *owner == index);
        let resolved: Vec<_> = actives
            .map(|(_, main)| resolve_skill(self.env, main, slot, data, constants))
            .collect();
        let unusable = !resolved.is_empty() && resolved.iter().all(|skill| skill.disabled);
        let resolved = resolved.into_iter().next();
        let skill = gem_skill(data, gem);
        let level = resolved.as_ref().map_or_else(
            || skill.map_or(own_level, |skill| gem_level(skill, Some(gem), 0.0)),
            |resolved| resolved.level,
        );
        let (support_level, support_quality) = resolved.map_or((0, 0), |resolved| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a level bonus is a small whole number"
            )]
            let levels = resolved.setup.support_level_bonus as i64;
            (levels, resolved.setup.support_quality_bonus)
        });
        let corruption = i64::from(gem.corrupt_level);
        let modifiers = i64::from(level) - i64::from(own_level) - corruption - support_level;
        let inactive = self
            .inactive(gem, skill)
            .or_else(|| unusable.then_some(InactiveGem::Unusable));
        GemState {
            level,
            quality: quality + support_quality,
            level_bonuses: gem_bonuses(&[
                (GemBonusSource::Corruption, corruption),
                (GemBonusSource::Modifiers, modifiers),
                (GemBonusSource::Supports, support_level),
            ]),
            quality_bonuses: gem_bonuses(&[
                (
                    GemBonusSource::Modifiers,
                    i64::from(quality) - i64::from(own_quality),
                ),
                (GemBonusSource::Supports, i64::from(support_quality)),
            ]),
            inactive,
            supporting: if inactive.is_none() && skill.is_some_and(|skill| skill.is_support) {
                self.actives
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, main))| self.supports(main, gem))
                    .map(|(index, _)| index)
                    .collect()
            } else {
                Vec::new()
            },
        }
    }

    fn supports(&self, main: &MainSkill<'_>, gem: &GemSpec) -> bool {
        let mut types = main.skill.skill_types.iter().cloned().collect();
        let linked = link_supports(main.group_gems, self.game.data, main.skill, &mut types);
        linked.iter().any(|(_, linked)| std::ptr::eq(*linked, gem))
    }

    fn inactive(&self, gem: &GemSpec, skill: Option<&SkillDef>) -> Option<InactiveGem> {
        let Some(skill) = skill else {
            return Some(InactiveGem::Unsupported);
        };
        if !gem.enabled {
            return Some(InactiveGem::Disabled);
        }
        if !self.group.enabled {
            return Some(InactiveGem::GroupDisabled);
        }
        if !skill.is_support {
            return None;
        }
        let data = self.game.data;
        let mut candidates = support_candidates(&self.group.gems, data).into_iter();
        if !candidates.any(|(_, candidate)| std::ptr::eq(candidate, gem)) {
            let is_support = !support_effects(data, gem).is_empty();
            return is_support.then_some(InactiveGem::Superseded);
        }
        let mut actives = self
            .actives
            .iter()
            .filter(|(_, main)| !main.granted_by_support);
        let has_skill = !self.actives.is_empty();
        (has_skill && !actives.any(|(_, main)| self.supports(main, gem)))
            .then_some(InactiveGem::CannotApply)
    }
}
