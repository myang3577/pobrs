//! The minion that a skill summons, its level, and the skill that it uses
//! (`CalcActiveSkill.lua:711-775` and `894-973`).

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType, ModValue};
use pob_data_gen::game_data::{MinionDef, SkillDef, SupportedActor};

use super::super::{MainSkill, SkillActor, SkillState};
use crate::calc::buffs::gems::GemEffect;
use crate::calc::modlib::{self, skill_data_flag, skill_data_num};
use crate::calc::setup::Env;
use crate::calc::weapon::WeaponData;

/// Skill of a minion that has no other skill.
const FALLBACK_SKILL: &str = "Melee";

/// A minion type that a skill summons.
#[derive(Clone, Copy)]
pub(super) struct MinionKind<'a> {
    pub(super) id: &'a str,
    pub(super) def: &'a MinionDef,
    /// Whether the minion is a spectre of the build.
    pub(super) is_spectre: bool,
    /// Minion level that the support gives that adds the minion to the skill.
    support_level: Option<u32>,
}

impl<'a> MainSkill<'a> {
    /// The minion types that the skill summons: those of the skill, then those of its supports.
    /// The spectres of the build are the minion types of a skill that raises spectres.
    pub(super) fn minion_kinds(&self, env: &Env<'a>) -> Vec<MinionKind<'a>> {
        let is_spectre = self.has_flag("spectre");
        let own = if is_spectre {
            &env.doc.meta.spectres
        } else {
            &self.skill.minion_list
        };
        let mut ids: Vec<(&str, Option<u32>)> = own.iter().map(|id| (id.as_str(), None)).collect();
        for support in &self.supports {
            for id in &support.skill.add_minion_list {
                if ids.iter().all(|(other, _)| other != id) {
                    let level = support.level_def().map(|level| level.level_requirement);
                    ids.push((id, level));
                }
            }
        }
        ids.into_iter()
            .filter_map(|(id, support_level)| {
                let (id, def) = env.data.minions.get_key_value(id)?;
                Some(MinionKind {
                    id,
                    def,
                    is_spectre,
                    support_level,
                })
            })
            .collect()
    }

    /// The minion that the skill summons: the one that the gem selects, or else the first one.
    pub(super) fn minion_kind(&self, env: &Env<'a>) -> Option<MinionKind<'a>> {
        self.minion_kind_for(env, self.gem.and_then(|gem| gem.minion.minion.as_deref()))
    }

    pub(super) fn minion_kind_for(
        &self,
        env: &Env<'a>,
        chosen: Option<&str>,
    ) -> Option<MinionKind<'a>> {
        let kinds = self.minion_kinds(env);
        kinds
            .iter()
            .find(|kind| Some(kind.id) == chosen)
            .or_else(|| kinds.first())
            .copied()
    }

    pub(in crate::calc::offence) fn minion_choice(
        &self,
        env: &Env<'a>,
        chosen: Option<&str>,
    ) -> Option<&'a str> {
        self.minion_kind_for(env, chosen).map(|kind| kind.id)
    }

    pub(in crate::calc::offence) fn saved_minion_choice(&self) -> Option<&'a str> {
        self.gem.and_then(|gem| gem.minion.minion.as_deref())
    }

    /// The skills of the minion `kind`. `summon_db` and `cfg` belong to the skill that summons the
    /// minion.
    pub(super) fn minion_skills(
        env: &Env<'a>,
        kind: &MinionKind<'a>,
        (summon_db, cfg): (&dyn ModStore, &EvalConfig),
    ) -> Vec<&'a SkillDef> {
        let extra = extra_skills(summon_db, cfg);
        let ids = kind.def.skill_list.iter().chain(&extra);
        let mut skills: Vec<&SkillDef> = ids.filter_map(|id| env.data.skill_by_id(id)).collect();
        if skills.is_empty() {
            skills.extend(env.data.skill_by_id(FALLBACK_SKILL));
        }
        skills
    }

    /// The skill that the main minion of the skill uses and its level (the active effect of
    /// `activeSkill.minion.mainSkill`). `None` when the skill summons no friendly minion.
    pub(in crate::calc::offence) fn main_minion_skill(
        &self,
        env: &Env<'a>,
    ) -> Option<(&'a SkillDef, u32)> {
        let kind = self.minion_kind(env).filter(|kind| !kind.def.hostile)?;
        let summon_db = self.mod_db_with_parent(env, &env.db);
        let cfg = self.config();
        let level = minion_level(env, self, &kind, &summon_db, &cfg);
        let skills = Self::minion_skills(env, &kind, (&summon_db, &cfg));
        let skill = self.chosen_minion_skill(&skills)?;
        Some((skill, skill.level_for_minion(level)))
    }

    /// The one of `skills` that the minion uses.
    pub(super) fn chosen_minion_skill(&self, skills: &[&'a SkillDef]) -> Option<&'a SkillDef> {
        let number = self.gem.and_then(|gem| gem.minion.skill).unwrap_or(1);
        let last = skills.len().checked_sub(1)?;
        let index = usize::try_from(number).map_or(last, |number| number.saturating_sub(1));
        skills.get(index.min(last)).copied()
    }

    /// The skill `skill` when the minion `kind` uses it.
    pub(super) fn used_by_minion(
        &self,
        env: &Env<'a>,
        skill: &'a SkillDef,
        kind: &MinionKind<'_>,
        (summon_db, cfg): (&dyn ModStore, &EvalConfig),
        minion_level: u32,
        weapon: WeaponData,
    ) -> Self {
        // A support of the summoning skill also supports the skills of its minions, but a minion
        // cannot trigger its skills.
        let supports: Vec<_> = if skill.cannot_be_supported {
            Vec::new()
        } else {
            let supports = self.supports.iter();
            let supports = supports.filter(|s| s.skill.supported_actor == SupportedActor::Any);
            supports.cloned().collect()
        };
        let added = supports.iter().flat_map(|s| &s.skill.add_skill_types);
        let skill_types = skill.skill_types.iter().chain(added).cloned().collect();
        let level = skill.level_for_minion(minion_level);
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
            state: SkillState::Enabled,
            off_hand: false,
            effect: GemEffect {
                skill,
                level,
                quality: 0,
                enable_global: true,
                skill_part: None,
                skill_mine_count: None,
                skill_stage_count: None,
                actor_level: Some(minion_level),
                tags: &[],
                source: None,
            },
            own_level_quality: (level, 0),
            supports,
            gem: None,
            summon_name: Some(self.skill.name.clone()),
            actor_mods: damage_fixup(kind.def),
        };
        main.resolve_flags(env);
        main.level = main.effect.level_def();
        main.actor_mods.extend(player_skill_data(env, &main));
        let effectiveness = skill_data_num(summon_db, cfg, "minionDamageEffectiveness");
        main.actor_mods.push(modlib::skill_data(
            "damageEffectiveness",
            ModValue::Number(1.0 + effectiveness.unwrap_or(0.0) / 100.0),
        ));
        main
    }
}

/// The skill data that the modifiers of the player give to the skill of a minion.
fn player_skill_data(env: &Env<'_>, skill: &MainSkill<'_>) -> Vec<Mod> {
    let values = env.db.list(&["SkillData"], &skill.config());
    values
        .into_iter()
        .map(|value| Mod::new("SkillData", ModType::List, value))
        .collect()
}

/// Skills that the modifiers of the summoning skill give to its minions.
fn extra_skills(summon_db: &dyn ModStore, cfg: &EvalConfig) -> Vec<String> {
    let entries = summon_db.list(&["ExtraMinionSkill"], cfg);
    entries
        .into_iter()
        .filter_map(|value| match value {
            ModValue::ListEntry(mut entry) => match entry.remove("skillId")? {
                ModValue::Text(id) => Some(id),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Some monsters attack faster and deal less damage (`CalcActiveSkill.lua:532-537`).
fn damage_fixup(def: &MinionDef) -> Vec<Mod> {
    let Some(share) = def.damage_fixup else {
        return Vec::new();
    };
    [("Damage", -100.0), ("Speed", 100.0)]
        .map(|(name, factor)| {
            Mod::number(name, ModType::More, factor * share)
                .with_source("Damage Fixup")
                .with_flags(ModFlags::ATTACK)
        })
        .to_vec()
}

/// Level of the minion `kind` that the skill `summon` with the modifiers `summon_db` summons.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the minion level is clamped to 1..=100"
)]
pub(super) fn minion_level(
    env: &Env<'_>,
    summon: &MainSkill<'_>,
    kind: &MinionKind<'_>,
    summon_db: &dyn ModStore,
    cfg: &EvalConfig,
) -> u32 {
    let own = || {
        let requirement = summon.level.map_or(1, |level| level.level_requirement);
        skill_data_num(summon_db, cfg, "minionLevel").unwrap_or_else(|| f64::from(requirement))
    };
    let level = if skill_data_flag(summon_db, cfg, "minionLevelIsEnemyLevel") {
        f64::from(env.enemy_level)
    } else if let Some(limit) = skill_data_num(summon_db, cfg, "minionLevelIsPlayerLevel") {
        f64::from(env.doc.meta.level).min(limit)
    } else {
        kind.support_level.map_or_else(own, f64::from)
    };
    level.clamp(1.0, 100.0) as u32
}
