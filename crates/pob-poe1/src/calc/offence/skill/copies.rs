//! Copies of a skill that another actor uses: the mirage copy and the minion skill of a
//! summoning skill.

use std::collections::BTreeSet;

use pob_data_gen::game_data::SkillDef;

use super::super::super::buffs::gems::GemEffect;
use super::super::super::setup::Env;
use super::super::super::weapon::WeaponData;
use super::{MainSkill, SkillActor, support_gem_bonuses};

impl<'a> MainSkill<'a> {
    /// The skill of the minion of this summoning skill at the highest level that `minion_level`
    /// allows, linked to the supports of the socket group (`calcs.createMinionSkills`,
    /// `CalcActiveSkill.lua:930-955`).
    pub(in super::super) fn minion_skill(
        &self,
        env: &Env<'a>,
        skill: &'a SkillDef,
        minion_level: u32,
        weapon: WeaponData,
    ) -> Self {
        // A support of the summoning skill also supports the skills of its minions.
        let supports = self.supports.clone();
        let added = supports.iter().flat_map(|s| &s.skill.add_skill_types);
        let skill_types = skill.skill_types.iter().chain(added).cloned().collect();
        let level = skill
            .levels
            .iter()
            .filter(|l| l.level_requirement <= minion_level)
            .map(|l| l.level)
            .next_back()
            .unwrap_or(1);
        let mut main = MainSkill {
            skill,
            level: None,
            weapon: Some(weapon),
            skill_types,
            flags: BTreeSet::new(),
            slot: None,
            group: None,
            gem_keywords: BTreeSet::new(),
            is_default_attack: false,
            actor: SkillActor::Minion,
            enabled: true,
            off_hand: false,
            effect: GemEffect {
                skill,
                level,
                quality: 0,
                enable_global: true,
                skill_part: None,
                skill_mine_count: None,
                skill_stage_count: None,
                skill_minion_item_set: None,
            },
            own_level_quality: (level, 0),
            supports,
        };
        main.resolve_flags(env);
        main.level = main.effect.level_def();
        main
    }

    /// Copy of the skill that a mirage uses (`calcs.copyActiveSkill`,
    /// `CalcActiveSkill.lua:176-192`). The copy starts from the gem's own level and quality, so it
    /// loses the item and socket bonuses (`applyGemMods`) and keeps only the support gem bonuses.
    pub(in super::super) fn mirage_copy(&self, env: &Env<'_>) -> Self {
        let mut copy = self.clone();
        let (support_lvl, support_qual) = support_gem_bonuses(env, &copy.supports, &copy.config());
        (copy.effect.level, copy.effect.quality) = self.own_level_quality;
        copy.effect.add_support_bonus(support_lvl, support_qual);
        copy.level = copy.effect.level_def();
        copy.used_by_mirage()
    }

    /// The skill, when only mirages use it.
    pub(in super::super) fn used_by_mirage(&self) -> Self {
        let mut copy = self.clone();
        copy.skill_types.insert("OtherThingUsesSkill".to_owned());
        copy
    }
}
