//! What the user can choose about the main skill (`Build.lua:2090-2188`).

use pob_core::build_xml::GemSpec;
use pob_core::mod_db::{ModStore, ModValue};
use pob_core::skills::choices::{
    MinionChoices, MinionOption, MinionSource, SkillChoices, choice_names,
};
use pob_data_gen::game_data::{MinionDef, MinionItemSource};

use super::super::super::buffs::gems;
use super::super::super::setup::Env;
use super::MainSkill;

/// Skill of a minion that has no other skill.
const FALLBACK_SKILL: &str = "Melee";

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
            minion: self.minion_choices(env),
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

    fn minion_choices(&self, env: &Env<'_>) -> Option<MinionChoices> {
        let (_, gem, ..) = MainSkill::select(env)?;
        let is_specter = self.has_flag("spectre");
        let ids = if is_specter {
            &env.doc.meta.specters
        } else {
            &self.skill.minion_list
        };
        if !self.enabled() || (!is_specter && ids.is_empty()) {
            return None;
        }
        let minions = &env.data.minions;
        let kinds: Vec<_> = ids
            .iter()
            .filter_map(|id| minions.get_key_value(id.as_str()))
            .collect();
        let chosen = gem.minion.minion.as_ref();
        let kind = kinds.iter().find(|(id, _)| Some(*id) == chosen);
        let kind = kind.or_else(|| kinds.first());
        let skills = kind.map_or_else(Vec::new, |(_, def)| self.minion_skill_names(env, def));
        let last = u32::try_from(skills.len()).unwrap_or(u32::MAX).max(1);
        let mut choices = MinionChoices {
            source: if is_specter {
                MinionSource::Specters
            } else {
                MinionSource::Skill
            },
            options: kinds
                .iter()
                .map(|(id, def)| MinionOption {
                    id: (*id).clone(),
                    name: def.name.clone(),
                })
                .collect(),
            selected: kind.map(|(id, _)| (*id).clone()),
            skills,
            skill: gem.minion.skill.unwrap_or(1).clamp(1, last),
            stat_sets: Vec::new(),
            stat_set: 1,
        };
        if self.skill.minion_item_source == MinionItemSource::ItemSet {
            choices.source = MinionSource::ItemSets;
            choices.options = MinionOption::item_sets(env.doc);
            choices.selected = selected_item_set(gem, &choices.options);
        }
        Some(choices)
    }

    /// Names of the skills of the minion `def` of the skill.
    fn minion_skill_names(&self, env: &Env<'_>, def: &MinionDef) -> Vec<String> {
        let extra = self.mod_db(env).list(&["ExtraMinionSkill"], &self.config());
        let extra = extra.iter().filter_map(|value| match value {
            ModValue::ListEntry(entry) => match entry.get("skillId") {
                Some(ModValue::Text(id)) => Some(id.clone()),
                _ => None,
            },
            _ => None,
        });
        let ids = def.skill_list.iter().cloned().chain(extra);
        let mut names: Vec<_> = ids
            .filter_map(|id| env.data.skill_by_id(&id))
            .map(|skill| skill.name.clone())
            .collect();
        if names.is_empty() {
            let fallback = env.data.skill_by_id(FALLBACK_SKILL);
            names.extend(fallback.map(|skill| skill.name.clone()));
        }
        names
    }
}

/// The item set that `gem` selects of `sets`, or the first one.
fn selected_item_set(gem: &GemSpec, sets: &[MinionOption]) -> Option<String> {
    let chosen = gem.skill_minion_item_set.map(|id| id.to_string());
    let set = sets.iter().find(|set| Some(&set.id) == chosen.as_ref());
    set.or_else(|| sets.first()).map(|set| set.id.clone())
}
