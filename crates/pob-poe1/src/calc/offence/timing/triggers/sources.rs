//! The skills that can trigger another skill, and their outputs (`findTriggerSkill`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModValue};

use super::super::super::skill::MainSkill;
use super::super::super::skill_misc::enabled_skills;
use super::super::super::{SkillUse, calculate_skill_with, seed_offence_pools};
use super::TriggerContext;
use super::rotation::Package;
use crate::calc::modlib::{skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// A skill of the player.
pub(in super::super::super) struct Candidate<'e> {
    pub(in super::super::super) skill: MainSkill<'e>,
    pub(in super::super::super) db: ModDB<'e>,
    pub(in super::super::super) cfg: EvalConfig,
}

/// The enabled skills of the player, in the order of the socket groups.
pub(in super::super::super) fn candidates<'e>(
    env: &'e Env<'_>,
    player_db: &'e dyn ModStore,
) -> Vec<Candidate<'e>> {
    enabled_skills(env)
        .map(|(skill, _)| {
            let db = skill.mod_db_with_parent(env, player_db);
            let cfg = skill.config();
            Candidate { skill, db, cfg }
        })
        .collect()
}

impl Candidate<'_> {
    pub(super) fn has_type(&self, name: &str) -> bool {
        self.skill.has_type(name)
    }

    pub(super) fn is_named(&self, name: &str) -> bool {
        self.skill.skill.name == name
    }

    pub(super) fn data_flag(&self, key: &str) -> bool {
        skill_data_flag(&self.db, &self.cfg, key)
    }

    pub(super) fn data(&self, key: &str) -> Option<f64> {
        skill_data_num(&self.db, &self.cfg, key)
    }

    pub(super) fn has_flags(&self, flags: ModFlags) -> bool {
        self.cfg.flags.intersects(flags)
    }

    /// Whether something triggers the skill (`isTriggered`).
    pub(in super::super::super) fn is_triggered(&self, env: &Env<'_>) -> bool {
        self.has_type("Triggered")
            || self.has_type("InbuiltTrigger")
            || self.data_flag("triggered")
            || self.data_flag("triggeredByUnique")
            || granted_trigger(env, &self.skill).is_some()
    }

    pub(super) fn package(&self, main: &MainSkill<'_>) -> Package {
        let is_main = is_same_skill(&self.skill, main);
        Package::new(is_main, &self.skill, &self.db, &self.cfg)
    }
}

/// Whether two skills come from the same gem.
pub(in super::super::super) fn is_same_skill(a: &MainSkill<'_>, b: &MainSkill<'_>) -> bool {
    a.skill.id == b.skill.id
        && match (a.group(), b.group()) {
            (Some(a), Some(b)) => std::ptr::eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        }
}

/// Whether the trigger of a skill can use another skill: the skills are in the same socket group,
/// or one of them comes from an item and the other is in the same slot (`slotMatch`).
pub(super) fn slots_match(a: &MainSkill<'_>, b: &MainSkill<'_>) -> bool {
    let (Some(a), Some(b)) = (a.group(), b.group()) else {
        return false;
    };
    let granted = a.source.is_some() || b.source.is_some();
    std::ptr::eq(a, b) || (granted && a.slot == b.slot)
}

/// Whether both skills are in the same slot.
pub(super) fn same_slot(a: &MainSkill<'_>, b: &MainSkill<'_>) -> bool {
    let slot = |skill: &MainSkill<'_>| skill.group().map(|group| group.slot.clone());
    slot(a) == slot(b)
}

/// An item or a passive that triggers the skill that it grants.
pub(super) struct GrantedTrigger {
    /// Trigger chance in percent.
    pub(super) chance: Option<f64>,
}

/// Returns the trigger of a skill that an item or a passive grants (`srcInstance.triggered`).
pub(super) fn granted_trigger(env: &Env<'_>, skill: &MainSkill<'_>) -> Option<GrantedTrigger> {
    let source = skill.group()?.source.as_deref()?;
    if source == "Explode" {
        return Some(GrantedTrigger { chance: None });
    }
    env.db
        .tabulate(None, &["ExtraSkill"], &EvalConfig::default())
        .into_iter()
        .filter(|entry| entry.source_mod.source.as_deref() == Some(source))
        .find_map(|entry| {
            let ModValue::ListEntry(fields) = &entry.value else {
                return None;
            };
            let text = |key: &str| match fields.get(key) {
                Some(ModValue::Text(text)) => text.as_str(),
                _ => "",
            };
            let is_skill = text("skillName").eq_ignore_ascii_case(&skill.skill.name)
                || text("skillId") == skill.skill.id;
            let triggered = fields.get("triggered").is_some_and(ModValue::is_truthy);
            (is_skill && triggered).then(|| GrantedTrigger {
                chance: fields.get("triggerChance").and_then(ModValue::as_number),
            })
        })
}

/// The skill that triggers, with its outputs.
pub(super) struct Source<'c, 'e> {
    pub(super) candidate: &'c Candidate<'e>,
    /// Outputs of the skill. Empty for a skill that the rule does not search.
    pub(super) out: Poe1CalcOutput,
}

/// How a rule compares the skills that can trigger.
#[derive(Clone, Copy)]
pub(super) enum Preference {
    /// The skill that hits most often.
    Fastest,
    /// The skill that hits most often of those that set the output.
    FastestWith(&'static str),
    /// The skill with the highest output.
    Highest(&'static str),
}

impl Preference {
    /// Whether a skill is better than one with the trigger rate `best`.
    fn accepts(self, out: &Poe1CalcOutput, best: Option<f64>) -> bool {
        let value = match self {
            Self::Highest(name) => out.stats.get(name).copied(),
            Self::Fastest => Some(super::super::hit_rate(out)),
            Self::FastestWith(name) => out
                .stats
                .contains_key(name)
                .then(|| super::super::hit_rate(out)),
        };
        value.is_some_and(|value| best.is_none_or(|best| value > best))
    }
}

impl<'e> TriggerContext<'e, '_> {
    /// Calculates a skill that can trigger this one.
    pub(super) fn evaluate(&self, skill: &MainSkill<'_>, pools: &Poe1CalcOutput) -> Poe1CalcOutput {
        self.evaluate_with(skill, &[], pools)
    }

    /// Like [`Self::evaluate`], with more modifiers.
    pub(super) fn evaluate_with(
        &self,
        skill: &MainSkill<'_>,
        extra_mods: &[Mod],
        pools: &Poe1CalcOutput,
    ) -> Poe1CalcOutput {
        let mut out = Poe1CalcOutput::default();
        seed_offence_pools(&mut out, pools);
        let usage = SkillUse {
            extra_mods,
            waiting: self.waiting + 1,
            ..SkillUse::default()
        };
        calculate_skill_with(self.env, self.player_db, skill, usage, &mut out, None);
        out
    }

    /// Finds the best of the skills that can trigger this one.
    pub(super) fn find_source<'c>(
        &self,
        candidates: &'c [Candidate<'e>],
        accepts: &dyn Fn(&Candidate<'_>) -> bool,
        preference: Preference,
        minimum_cost: Option<(&str, f64)>,
        pools: &Poe1CalcOutput,
    ) -> Option<(Source<'c, 'e>, f64)> {
        let mut best: Option<(Source<'c, 'e>, f64)> = None;
        for candidate in candidates {
            if is_same_skill(&candidate.skill, self.skill)
                || candidate.has_type("OtherThingUsesSkill")
                || candidate.is_triggered(self.env)
                || !accepts(candidate)
            {
                continue;
            }
            let out = self.evaluate(&candidate.skill, pools);
            let pays = minimum_cost.is_none_or(|(name, minimum)| out.stat(name) >= minimum);
            if pays && preference.accepts(&out, best.as_ref().map(|(_, rate)| *rate)) {
                let rate = super::super::hit_rate(&out);
                best = Some((Source { candidate, out }, rate));
            }
        }
        best
    }
}
