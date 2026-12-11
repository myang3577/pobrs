//! The copy of a skill that a mirage uses.

use super::super::super::setup::Env;
use super::{MainSkill, support_gem_bonuses};

impl MainSkill<'_> {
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
