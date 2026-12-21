//! The names and values that the breakdowns of a trigger show.

use pob_core::breakdown::Breakdowns;
use pob_core::mod_db::{ModStore, ModType};

use super::super::super::skill::{MainSkill, SkillActor};
use super::super::super::skill_funcs::brands::attached_text;
use super::engine::{Cooldowns, Rule, Trait};
use super::sources::Source;
use super::{TriggerContext, added_cast_time};
use crate::calc::breakdown::calcs::triggers::rate_cap::{self, RateCap};
use crate::calc::breakdown::calcs::triggers::{self as breakdown, TriggerText};
use crate::calc::buffs::gems::active_skill_set;
use crate::calc::modlib::skill_data_num;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// `cacheSkillUUID`: the name of the skill, its slot, and the positions of its gem and of its
/// socket group, which name the skills of the trigger simulation.
pub(super) fn cache_name(env: &Env<'_>, skill: &MainSkill<'_>) -> String {
    let strip = |text: &str| text.split_whitespace().collect::<String>();
    let group = skill.group();
    let slot = group
        .and_then(|group| group.slot.as_deref())
        .map_or_else(|| "NO_SLOT".to_owned(), |slot| strip(&slot.to_uppercase()));
    let gem = skill.gem_index().map_or(1, |index| index + 1);
    let position = group.and_then(|group| {
        let groups = &active_skill_set(env.doc)?.groups;
        groups.iter().position(|other| std::ptr::eq(other, group))
    });
    let group = position.map_or(1, |index| index + 1);
    format!("{}_{slot}_{gem}_{group}", strip(&skill.skill.name))
}

/// The name of the support gem that triggers the skill, or the name of the skill.
fn support_or_skill_name(skill: &MainSkill<'_>) -> String {
    skill.trigger_support().map_or_else(
        || skill.skill.name.clone(),
        |support| support.skill.name.clone(),
    )
}

/// `config.triggerName`: the name that the rule gives, or the name of the support gem that
/// triggers the skill, or the name of the skill.
pub(super) fn trigger_name(ctx: &TriggerContext<'_, '_>, rule: &Rule<'_>) -> String {
    rule.text
        .trigger_name
        .clone()
        .unwrap_or_else(|| support_or_skill_name(ctx.skill))
}

/// `infoMessage` of a triggered skill (`CalcTriggers.lua:900-909`): the trigger and the skill
/// that triggers, or the trigger alone.
pub(super) fn info_message(
    ctx: &TriggerContext<'_, '_>,
    text: &TriggerText,
    trigger_name: &str,
    source: Option<&Source<'_, '_>>,
) -> String {
    let message = match source {
        Some(source) => {
            let source_name = &source.candidate.skill.skill.name;
            let prefix = text.custom_trigger_name.map_or_else(
                || {
                    let minion = ctx.skill.actor == SkillActor::Minion;
                    let name = if trigger_name == source_name {
                        if minion {
                            "Triggered skill"
                        } else {
                            ctx.skill.skill.name.as_str()
                        }
                    } else {
                        trigger_name
                    };
                    let trigger = if minion {
                        "'s attack Trigger: "
                    } else {
                        "'s Trigger: "
                    };
                    format!("{name}{trigger}")
                },
                str::to_owned,
            );
            format!("{prefix}{source_name}")
        }
        None => ctx.skill.trigger_support().map_or_else(
            || format!("{trigger_name} Trigger"),
            |support| support.skill.name.clone(),
        ),
    };
    match &text.brand {
        Some(brand) => format!("{message}:{}", attached_text(brand.attached)),
        None => message,
    }
}

/// `breakdown.TriggerRateCap` of a rule.
pub(super) fn rate_cap(
    ctx: &TriggerContext<'_, '_>,
    rule: &Rule<'_>,
    cooldowns: &Cooldowns,
    trigger_name: &str,
) -> Vec<String> {
    let minion = ctx.skill.actor == SkillActor::Minion;
    let triggered = if minion {
        "Triggered skill"
    } else {
        ctx.skill.skill.name.as_str()
    };
    let added = cooldowns.added;
    rate_cap::lines(&RateCap {
        names: (triggered, trigger_name),
        minion,
        recovery: ctx.cooldown_recovery(),
        cooldown_override: ctx.cooldown_override(),
        own: (cooldowns.own, (added != 0.0).then_some(added)),
        trigger: (cooldowns.trigger, cooldowns.cast_time),
        own_ticks: !rule.has(Trait::IgnoreTickRate),
        trigger_ticks: ctx.skill.trigger_support().is_some() && !rule.has(Trait::FixedCooldown),
        action: cooldowns.action,
        tick_time: ctx.env.constants.misc.server_tick_time,
    })
}

/// Sets `addsCastTime`, the cast time that the skill adds to the cooldown of its trigger, with
/// its breakdown.
pub(super) fn record_added_cast_time(
    ctx: &TriggerContext<'_, '_>,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    let time = added_cast_time(ctx.skill, ctx.db, ctx.cfg)?;
    out.set("addsCastTime", time);
    if let Some(b) = out.breakdown() {
        cast_time_breakdown(b, ctx, time);
    }
    Some(time)
}

/// `breakdown.TriggerRateCap` that the rule writes itself, or the one of its cooldowns, and
/// `breakdown.SkillTriggerRate` that the rule writes itself.
pub(super) fn preset_or_rate_cap(
    b: &mut Breakdowns,
    (ctx, rule): (&TriggerContext<'_, '_>, &mut Rule<'_>),
    cooldowns: &Cooldowns,
    trigger_name: &str,
) {
    let lines = rule
        .text
        .rate_cap
        .take()
        .unwrap_or_else(|| rate_cap(ctx, rule, cooldowns, trigger_name));
    b.set("TriggerRateCap", lines);
    if let Some(lines) = rule.text.skill_rate.take() {
        b.set("SkillTriggerRate", lines);
    }
}

/// `breakdown.EffectiveSourceRate`, which upstream shows when it has lines.
pub(super) fn effective_source_rate(b: &mut Breakdowns, lines: Vec<String>) {
    if !lines.is_empty() {
        b.set("EffectiveSourceRate", lines);
    }
}

/// `breakdown.AddedCastTime` of the skill.
fn cast_time_breakdown(b: &mut Breakdowns, ctx: &TriggerContext<'_, '_>, time: f64) {
    let base = skill_data_num(ctx.db, ctx.cfg, "castTimeOverride")
        .or(ctx.skill.skill.cast_time)
        .unwrap_or(1.0);
    let inc = 1.0 + ctx.db.sum(ModType::Inc, &["Speed"], ctx.cfg) / 100.0;
    let more = ctx.db.more(&["Speed"], ctx.cfg);
    breakdown::added_cast_time(b, (&ctx.skill.skill.name, base), (inc, more), time);
}

/// What the effective source rate of the simulation is.
pub(super) fn source_label(
    ctx: &TriggerContext<'_, '_>,
    text: &TriggerText,
    source: Option<&Source<'_, '_>>,
    has_rate: bool,
) -> String {
    let source = source.map(|source| source.candidate.skill.skill.name.as_str());
    if let (Some(_), Some(source)) = (&text.brand, source) {
        return format!("{source} activations per second");
    }
    if has_rate {
        return "Effective source rate".to_owned();
    }
    let name = source.map_or_else(|| support_or_skill_name(ctx.skill), str::to_owned);
    format!("{name} triggers per second")
}

impl Rule<'_> {
    /// The rule shows `name` as the name of the trigger (`config.triggerName`).
    pub(super) fn trigger_named(mut self, name: &str) -> Self {
        self.text.trigger_name = Some(name.to_owned());
        self
    }

    /// The rate of the skill that triggers is a cast rate (`config.useCastRate`).
    pub(super) const fn cast_rate(mut self) -> Self {
        self.text.use_cast_rate = true;
        self
    }

    /// The trigger assumes that every hit kills (`config.assumingEveryHitKills`).
    pub(super) const fn every_hit_kills(mut self) -> Self {
        self.text.every_hit_kills = true;
        self
    }

    /// The rate of the skill that triggers has no total line (`skillData.sourceRateIsFinal`).
    pub(super) const fn final_source_rate(mut self) -> Self {
        self.text.final_source_rate = true;
        self
    }
}
