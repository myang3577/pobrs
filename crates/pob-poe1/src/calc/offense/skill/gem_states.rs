//! The level and the quality of the gems of a socket group, why a gem does nothing, and the
//! effects of each active skill.

use std::cell::OnceCell;
use std::iter;

use pob_core::CalcMode;
use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::skills::gem_state::{
    ActiveSkillEffects, GemBonusSource, GemState, GroupGemStates, InactiveGem, SkillEffect,
    explode_source_names, gem_bonuses,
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
    let env = setup::build_env(doc, &own_doc, &game, (CalcMode::Effective, None, None))?;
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
    let explode_sources =
        explode_source_names(group.source.as_deref(), &env.explode_sources, |id| {
            game.tree.node(id).map(|node| node.name.as_str())
        });
    let no_supports = setup::granted_skills::of_group(&env.granted_skills, group)
        .is_some_and(|skill| skill.no_supports);
    Ok(GroupGemStates {
        active_skills: gems.active_skills(&states),
        gems: states,
        explode_sources,
        no_supports,
        gemling_quality: false,
    })
}

/// A sum of gem property modifiers as a whole number.
#[expect(
    clippy::cast_possible_truncation,
    reason = "gem property bonuses are small whole numbers"
)]
fn whole(value: f64) -> i64 {
    value.round() as i64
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
        // Upstream sums the item and the global modifiers before it limits the level.
        let sources = |key| {
            let (item, global) = socketing.gem_property_sources((self.group, index), skill, key);
            [
                (GemBonusSource::Item, whole(item)),
                (GemBonusSource::Global, whole(global)),
            ]
        };
        let [item_level, global_level] = sources("level");
        let [item_quality, global_quality] = sources("quality");
        GemState {
            level,
            quality,
            level_bonuses: gem_bonuses(&[
                item_level,
                global_level,
                (GemBonusSource::Supports, difference(level, values.level)),
            ]),
            quality_bonuses: gem_bonuses(&[
                item_quality,
                global_quality,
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
        own.peek().is_some()
            && own.all(|(_, main)| main.equipment_disable_reason(self.env).is_some())
    }

    /// Why a gem that only supports does nothing. A support whose effect `addBestSupport` did not
    /// keep, for a better gem, item support, or plus version, is superseded (`CalcSetup.lua:440`).
    fn inactive_support(
        &self,
        spec: &GemSpec,
        skills: &[(&'a SkillDef, bool)],
    ) -> Option<InactiveGem> {
        if skills.iter().any(|(skill, _)| !skill.is_support) {
            return None;
        }
        let gives =
            |effect: &GemEffect<'_>| effect.source.is_some_and(|gem| std::ptr::eq(gem, spec));
        if !self.supports.iter().any(gives) {
            return Some(InactiveGem::Superseded);
        }
        let applies = self
            .actives
            .iter()
            .any(|(_, main)| main.supports.iter().any(gives))
            || self.granted.iter().any(|linked| linked.iter().any(gives));
        let has_skill = !self.actives.is_empty() || !self.granted.is_empty();
        (has_skill && !applies).then_some(InactiveGem::CannotApply)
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
