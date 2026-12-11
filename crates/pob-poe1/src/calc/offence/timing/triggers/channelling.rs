//! Cast while Channelling (`CWCHandler`).

use super::rotation;
use super::sources::{is_same_skill, slots_match};
use super::{SERVER_TICK_RATE, Trigger, TriggerContext, added_cast_time, own_cooldown};
use crate::calc::buffs::gems;
use crate::calc::output::Poe1CalcOutput;

/// The channelling skill triggers the skill at a fixed interval.
pub(super) fn calculate(ctx: &TriggerContext<'_, '_>, out: &mut Poe1CalcOutput) -> Option<Trigger> {
    let support = ctx.skill.trigger_support()?;
    // The support effect of the gem that supports the channelling skill.
    let channelling = ctx
        .env
        .data
        .gems
        .iter()
        .find(|gem| gem.secondary_granted_effect_id.as_deref() == Some(support.skill.id.as_str()))
        .and_then(|gem| ctx.env.data.skill_by_id(&gem.granted_effect_id))?;
    let candidates = ctx.candidates();
    let linked = || {
        candidates
            .iter()
            .filter(|c| slots_match(ctx.skill, &c.skill))
    };
    let interval = linked()
        .filter(|c| {
            !is_same_skill(&c.skill, ctx.skill)
                && c.skill.can_be_supported_by(channelling)
                && !c.is_triggered(ctx.env)
        })
        .find_map(|c| c.data("triggerTime"))?;
    let packages: Vec<_> = linked()
        .filter(|c| c.data_flag("triggeredWhileChannelling"))
        .map(|c| c.package(ctx.skill))
        .collect();
    if packages.is_empty() {
        return None;
    }
    let cast_time = added_cast_time(ctx.skill, ctx.db, ctx.cfg);
    if let Some(time) = cast_time {
        out.set("addsCastTime", time);
    }
    let own = own_cooldown(ctx.skill, ctx.db, ctx.cfg).unwrap_or(0.0);
    let cooldown = ctx
        .cooldown_override()
        .unwrap_or_else(|| own.max(cast_time.unwrap_or(0.0)) / ctx.cooldown_recovery());
    let cooldown = (cooldown * SERVER_TICK_RATE).ceil() / SERVER_TICK_RATE;
    let source_rate = 1.0 / interval;
    let waits = (cooldown * source_rate).ceil() / source_rate;
    out.set("TriggerRateCap", (1.0 / waits).min(source_rate));
    let mut rate = rotation::trigger_rate(&packages, source_rate, 0.0, 100.0);
    if ctx.doubles_triggers() {
        rate *= 2.0;
    }
    out.set("SkillTriggerRate", rate);
    out.set("ChannelTimeToTrigger", interval);
    Some(Trigger::at_rate(rate, ctx.db, ctx.cfg))
}

impl super::super::super::skill::MainSkill<'_> {
    /// Whether a support effect can support the skill.
    pub(super) fn can_be_supported_by(&self, support: &pob_data_gen::game_data::SkillDef) -> bool {
        gems::can_support_types(support, self.types())
    }
}
