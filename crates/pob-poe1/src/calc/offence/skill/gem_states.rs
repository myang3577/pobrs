//! The level and the quality of the gems of a socket group, and why a gem does nothing.

use pob_core::CalcMode;
use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::skills::gem_state::{GemBonusSource, GemState, InactiveGem, gem_bonuses};
use pob_data_gen::game_data::SkillDef;

use super::super::super::Poe1GameData;
use super::super::super::buffs::gems::{self, GemEffect};
use super::super::super::buffs::socket_quality;
use super::super::super::error::CalcError;
use super::super::super::setup::{self, Env};
use super::{MainSkill, active_list, build_active_skill};

/// The states of the gems of socket group `group_index` of the active skill set. Empty when the
/// group does not exist.
///
/// # Errors
///
/// Returns the errors of [`calculate_build`](crate::calc::calculate_build).
pub fn gem_states(
    doc: &BuildDocument,
    game: Poe1GameData<'_>,
    group_index: usize,
) -> Result<Vec<GemState>, CalcError> {
    let env = setup::build_env(doc, &game, CalcMode::Effective)?;
    let set = gems::active_skill_set(doc);
    let Some(group) = set.and_then(|set| set.groups.get(group_index)) else {
        return Ok(Vec::new());
    };
    let gems = GroupGems::new(&env, group);
    Ok((0..group.gems.len())
        .map(|index| gems.state(index))
        .collect())
}

/// The gems of a socket group, with the skills that they give.
struct GroupGems<'e, 'a> {
    env: &'e Env<'a>,
    group: &'a SkillGroup,
    /// The active skills, each with its gem.
    actives: Vec<(&'a GemSpec, MainSkill<'a>)>,
    /// The support effects that can apply.
    supports: Vec<GemEffect<'a>>,
    /// The active skills that items grant in the slot of the group.
    granted: Vec<&'a SkillDef>,
}

impl<'e, 'a> GroupGems<'e, 'a> {
    fn new(env: &'e Env<'a>, group: &'a SkillGroup) -> Self {
        let supports = gems::group_supports(env.doc, env.data, &env.db, group);
        let actives = active_list::group_active_skills(env.data, group)
            .into_iter()
            .map(|(spec, skill)| (spec, build_active_skill(env, group, spec, skill, &supports)))
            .collect();
        let granted = gems::active_skill_set(env.doc)
            .into_iter()
            .flat_map(|set| &set.groups)
            .filter(|other| other.source.is_some() && other.slot.is_some())
            .filter(|other| !std::ptr::eq(*other, group) && other.slot == group.slot)
            .flat_map(|other| active_list::group_active_skills(env.data, other))
            .map(|(_, skill)| skill)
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
        let slot = self.group.slot.as_deref().map(gems::effective_slot);
        let slot = slot.as_deref();
        let db = &self.env.db;
        let tags = gems::gem_tags(self.env.data, spec);
        let item_level = gems::gem_level(db, skill, tags, slot, own_level);
        let item_quality = gems::quality_bonus(db, skill, tags, slot);
        let socket_quality =
            socket_quality::bonus(self.env.doc, self.env.data, db, self.group, index);
        let without_supports = own_quality + item_quality + socket_quality;
        let (level, quality) = active.map_or((item_level, without_supports), |main| {
            (main.effect.level, main.effect.quality)
        });
        let difference = |value: u32, base: u32| i64::from(value) - i64::from(base);
        GemState {
            level,
            quality,
            level_bonuses: gem_bonuses(&[
                (GemBonusSource::Modifiers, difference(item_level, own_level)),
                (GemBonusSource::Supports, difference(level, item_level)),
            ]),
            quality_bonuses: gem_bonuses(&[
                (GemBonusSource::Modifiers, i64::from(item_quality)),
                (GemBonusSource::Socket, i64::from(socket_quality)),
                (
                    GemBonusSource::Supports,
                    difference(quality, without_supports),
                ),
            ]),
            inactive,
        }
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
            || self.granted.iter().any(|skill| {
                let linked = gems::link_supports(&self.supports, skill, &self.env.gear).0;
                linked.iter().any(|effect| gives(effect.skill))
            });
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
