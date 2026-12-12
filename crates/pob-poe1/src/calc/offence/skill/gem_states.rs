//! The level and the quality of the gems of a socket group, why a gem does nothing, and the
//! effects of each active skill.

use std::cell::OnceCell;
use std::iter;

use pob_core::CalcMode;
use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::skills::gem_state::{
    ActiveSkillEffects, GemBonusSource, GemState, GroupGemStates, InactiveGem, SkillEffect,
    gem_bonuses,
};
use pob_data_gen::game_data::SkillDef;

use super::super::super::Poe1GameData;
use super::super::super::buffs::gems::{self, GemEffect};
use super::super::super::error::CalcError;
use super::super::super::setup::{self, Env};
use super::{MainSkill, active_list, build_active_skill};

/// The states of the gems of socket group `group_index` of the active skill set and the effects
/// of its active skills. Empty when the group does not exist.
///
/// # Errors
///
/// Returns the errors of [`calculate_build`](crate::calc::calculate_build).
pub fn gem_states(
    doc: &BuildDocument,
    game: Poe1GameData<'_>,
    group_index: usize,
) -> Result<GroupGemStates, CalcError> {
    let own_doc = OnceCell::new();
    let env = setup::build_env(doc, &own_doc, &game, (CalcMode::Effective, None))?;
    let group_of = |doc| gems::active_skill_set(doc)?.groups.get(group_index);
    // The calculation has no gems in a group that nothing grants any more.
    let group = group_of(env.doc).filter(|group| !group.gems.is_empty());
    let Some(group) = group.or_else(|| group_of(doc)) else {
        return Ok(GroupGemStates::default());
    };
    let gems = GroupGems::new(&env, group);
    let states: Vec<_> = (0..group.gems.len())
        .map(|index| gems.state(index))
        .collect();
    Ok(GroupGemStates {
        active_skills: gems.active_skills(&states),
        gems: states,
    })
}

/// The gems of a socket group, with the skills that they give.
struct GroupGems<'e, 'a> {
    env: &'e Env<'a>,
    group: &'a SkillGroup,
    /// The active skills, each with its gem.
    actives: Vec<(&'a GemSpec, MainSkill<'a>)>,
    /// The support effects that can apply.
    supports: Vec<GemEffect<'a>>,
    /// The supports of each active skill that items grant in the slot of the group.
    granted: Vec<Vec<GemEffect<'a>>>,
}

impl<'e, 'a> GroupGems<'e, 'a> {
    fn new(env: &'e Env<'a>, group: &'a SkillGroup) -> Self {
        let supports = gems::group_supports(env.socketing(), group);
        let actives = active_list::group_active_skills(env.data, group)
            .into_iter()
            .map(|(spec, skill)| (spec, build_active_skill(env, group, spec, skill, &supports)))
            .collect();
        let granted = gems::active_skill_set(env.doc)
            .into_iter()
            .flat_map(|set| &set.groups)
            .filter(|other| other.source.is_some() && other.slot.is_some())
            .filter(|other| !std::ptr::eq(*other, group) && other.slot == group.slot)
            .flat_map(|other| {
                let supports = gems::group_supports(env.socketing(), other);
                active_list::group_active_skills(env.data, other)
                    .into_iter()
                    .map(move |(_, skill)| gems::link_supports(&supports, skill, &env.gear).0)
            })
            .collect();
        Self {
            env,
            group,
            actives,
            supports,
            granted,
        }
    }

    fn state(&self, index: usize) -> GemState {
        let spec = &self.group.gems[index];
        let skills = gems::resolve_gem_skills(self.env.data, spec);
        let inactive = self.inactive(spec, &skills);
        let (own_level, own_quality) = (spec.level.unwrap_or(1), spec.quality.unwrap_or(0));
        let mut active = self
            .actives
            .iter()
            .filter(|(gem, _)| std::ptr::eq(*gem, spec));
        let active = active.next().map(|(_, main)| main);
        let Some(skill) = active
            .map(|main| main.skill)
            .or_else(|| Some(skills.first()?.0))
        else {
            return GemState {
                level: own_level,
                quality: own_quality,
                level_bonuses: Vec::new(),
                quality_bonuses: Vec::new(),
                inactive,
            };
        };
        let socketing = self.env.socketing();
        let values = socketing.gem_values((self.group, index), skill);
        let (level, quality) = active.map_or((values.level, values.quality()), |main| {
            (main.effect.level, main.effect.quality)
        });
        let difference = |value: u32, base: u32| i64::from(value) - i64::from(base);
        GemState {
            level,
            quality,
            level_bonuses: gem_bonuses(&[
                (
                    GemBonusSource::Modifiers,
                    difference(values.level, own_level),
                ),
                (GemBonusSource::Supports, difference(level, values.level)),
            ]),
            quality_bonuses: gem_bonuses(&[
                (
                    GemBonusSource::Modifiers,
                    i64::from(values.modifier_quality),
                ),
                (GemBonusSource::Socket, i64::from(values.socket_quality)),
                (
                    GemBonusSource::Supports,
                    difference(quality, values.quality()),
                ),
            ]),
            inactive,
        }
    }

    /// The active skills whose gem does something, each with the active effect and then the
    /// supports that apply in upstream order (`activeSkill.effectList`).
    fn active_skills(&self, states: &[GemState]) -> Vec<ActiveSkillEffects> {
        let does_something = |spec: &GemSpec| {
            let index = self.gem_index(spec);
            index
                .and_then(|index| states.get(index))
                .is_some_and(|state| state.inactive.is_none())
        };
        self.actives
            .iter()
            .filter(|(spec, _)| does_something(spec))
            .map(|(_, main)| ActiveSkillEffects {
                effects: iter::once(&main.effect)
                    .chain(&main.supports)
                    .map(|effect| self.skill_effect(effect))
                    .collect(),
                minion: main
                    .main_minion_skill(self.env)
                    .map(|(skill, level)| minion_effect(skill, level)),
            })
            .collect()
    }

    /// The tooltip row of `effect`. The base level and quality are those of the gem that gives it.
    fn skill_effect(&self, effect: &GemEffect<'_>) -> SkillEffect {
        let (base_level, base_quality) =
            effect.source.map_or((effect.level, effect.quality), |gem| {
                (gem.level.unwrap_or(1), gem.quality.unwrap_or(0))
            });
        SkillEffect {
            name: effect.skill.name.clone(),
            color: effect_color(effect.skill),
            gem: effect.source.and_then(|gem| self.gem_index(gem)),
            base_level,
            level: effect.level,
            base_quality,
            quality: effect.quality,
        }
    }

    /// The index of `spec` in the gems of the group.
    fn gem_index(&self, spec: &GemSpec) -> Option<usize> {
        self.group
            .gems
            .iter()
            .position(|gem| std::ptr::eq(gem, spec))
    }

    fn inactive(&self, spec: &GemSpec, skills: &[(&'a SkillDef, bool)]) -> Option<InactiveGem> {
        let use_second = gems::use_second_weapon_set(self.env.doc);
        if skills.is_empty() {
            Some(InactiveGem::Unsupported)
        } else if !spec.enabled {
            Some(InactiveGem::Disabled)
        } else if !self.group.enabled {
            Some(InactiveGem::GroupDisabled)
        } else if !gems::slot_in_active_set(self.group.slot.as_deref(), use_second) {
            Some(InactiveGem::WeaponSet)
        } else if self.is_unusable(spec) {
            Some(InactiveGem::Unusable)
        } else {
            self.inactive_support(spec, skills)
        }
    }

    /// Whether the equipped items can use no active skill of the gem.
    fn is_unusable(&self, spec: &GemSpec) -> bool {
        let gems = self.actives.iter();
        let mut own = gems.filter(|(gem, _)| std::ptr::eq(*gem, spec)).peekable();
        own.peek().is_some() && own.all(|(_, main)| !main.equipment_usable(self.env))
    }

    /// Why a gem that only supports does nothing.
    fn inactive_support(
        &self,
        spec: &GemSpec,
        skills: &[(&'a SkillDef, bool)],
    ) -> Option<InactiveGem> {
        if skills.iter().any(|(skill, _)| !skill.is_support) {
            return None;
        }
        let gives = |skill: &SkillDef| {
            let mut own = skills.iter();
            own.any(|(own, _)| own.id == skill.id) && self.is_best(spec, skill)
        };
        if !self.supports.iter().any(|effect| gives(effect.skill)) {
            return Some(InactiveGem::Superseded);
        }
        let applies = self
            .actives
            .iter()
            .any(|(_, main)| main.supports.iter().any(|effect| gives(effect.skill)))
            || self
                .granted
                .iter()
                .any(|linked| linked.iter().any(|effect| gives(effect.skill)));
        let has_skill = !self.actives.is_empty() || !self.granted.is_empty();
        (has_skill && !applies).then_some(InactiveGem::CannotApply)
    }

    /// Whether `spec` is the gem that counts of the enabled gems that give the support `skill`.
    fn is_best(&self, spec: &GemSpec, skill: &SkillDef) -> bool {
        let rank = |gem: &GemSpec| (gem.level.unwrap_or(1), gem.quality.unwrap_or(0));
        let mut best: Option<&GemSpec> = None;
        for gem in self.group.gems.iter().filter(|gem| gem.enabled) {
            let mut skills = gems::resolve_gem_skills(self.env.data, gem).into_iter();
            if skills.any(|(other, _)| other.id == skill.id)
                && best.is_none_or(|best| rank(gem) > rank(best))
            {
                best = Some(gem);
            }
        }
        best.is_some_and(|best| std::ptr::eq(best, spec))
    }
}

/// The color of an effect (`skillColorMap`).
fn effect_color(skill: &SkillDef) -> Option<String> {
    skill.color.map(|color| color.attribute().to_owned())
}

/// The tooltip row of the skill of a minion at `level`. It has no gem and no quality.
fn minion_effect(skill: &SkillDef, level: u32) -> SkillEffect {
    SkillEffect {
        name: skill.name.clone(),
        color: effect_color(skill),
        gem: None,
        base_level: level,
        level,
        base_quality: 0,
        quality: 0,
    }
}
