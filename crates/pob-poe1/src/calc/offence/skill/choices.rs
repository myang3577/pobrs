//! What the user can choose about the main skill (`Build.lua:2090-2188`).

use pob_core::skill_choices::{SkillChoices, choice_names};

use super::super::super::buffs::gems;
use super::super::super::setup::Env;
use super::MainSkill;

impl MainSkill<'_> {
    /// The choices of the skill. `None` for the default attack, which no gem grants.
    pub(in super::super) fn choices(&self, env: &Env<'_>) -> Option<SkillChoices> {
        if self.is_default_attack {
            return None;
        }
        let part = self.effect.skill_part.unwrap_or(1);
        Some(SkillChoices {
            parts: choice_names(self.skill.parts.iter().map(|p| p.name.clone()).collect()),
            part,
            stages: self.stages(env, part),
            mines: self
                .has_flag("mine")
                .then(|| self.effect.skill_mine_count.unwrap_or(0)),
            stat_sets: Vec::new(),
            stat_set: 1,
            minion: None,
        })
    }

    /// Number of stages of the skill or of its part `part`.
    fn stages(&self, env: &Env<'_>, part: u32) -> Option<u32> {
        let max = gems::max_stages(&self.mod_db(env), self.skill, &self.config());
        let has_stages = if self.skill.part_count() > 1 {
            let part = usize::try_from(part).ok()?.checked_sub(1)?;
            self.skill.parts.get(part)?.flags.get("stages") == Some(&true)
        } else {
            max.is_some()
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a stage limit is a small positive number"
        )]
        let default = max.map_or(1, |max| max as u32);
        has_stages.then(|| self.effect.skill_stage_count.unwrap_or(default))
    }
}
