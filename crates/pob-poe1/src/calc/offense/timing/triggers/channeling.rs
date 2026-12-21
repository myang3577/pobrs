//! Cast while Channelling (`CWCHandler`).

use super::super::tick_round;
use super::sources::{is_same_skill, slots_match};
use super::{Trigger, TriggerContext, own_cooldown};
use super::{rotation, text};
use crate::calc::breakdown::calcs::triggers::skill_rate::{self, Channeling};
use crate::calc::buffs::gems::can_support;
use crate::calc::output::Poe1CalcOutput;

/// Name of the trigger (`triggerName`).
pub(super) const NAME: &str = "Cast While Channeling";

/// The channeling skill triggers the skill at a fixed interval.
pub(super) fn calculate(ctx: &TriggerContext<'_, '_>, out: &mut Poe1CalcOutput) -> Option<Trigger> {
    let support = ctx.skill.trigger_support()?;
    // The support effect of the gem that supports the channeling skill.
    let channeling = ctx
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
    let (interval, channeled) = linked()
        .filter(|c| {
            !is_same_skill(&c.skill, ctx.skill)
                && can_support(channeling, c.skill.skill, c.skill.types(), &ctx.env.gear)
                && !c.is_triggered(ctx.env)
        })
        .find_map(|c| Some((c.data("triggerTime")?, &c.skill.skill.name)))?;
    let (packages, names): (Vec<_>, Vec<_>) = linked()
        .filter(|c| c.data_flag("triggeredWhileChannelling"))
        .map(|c| (c.package(ctx.skill), text::cache_name(ctx.env, &c.skill)))
        .unzip();
    if packages.is_empty() {
        return None;
    }
    let cast_time = text::record_added_cast_time(ctx, out);
    let own_cooldown = own_cooldown(ctx.skill, ctx.db, ctx.cfg);
    let own = own_cooldown.unwrap_or(0.0);
    let total = ctx
        .cooldown_override()
        .unwrap_or_else(|| own.max(cast_time.unwrap_or(0.0)) / ctx.cooldown_recovery());
    let cooldown = tick_round(total, ctx.env.constants.misc.server_tick_rate);
    let source_rate = 1.0 / interval;
    let waits = (cooldown * source_rate).ceil() / source_rate;
    let cap = (1.0 / waits).min(source_rate);
    out.set("TriggerRateCap", cap);
    let sim = rotation::simulate(
        &packages,
        source_rate,
        0.0,
        100.0,
        ctx.env.constants.misc.server_tick_time,
    );
    let mut rate = sim.main_rate();
    let doubled = ctx.doubles_triggers();
    if doubled {
        rate *= 2.0;
    }
    out.set("SkillTriggerRate", rate);
    if let Some(b) = out.breakdown() {
        let cwc = Channeling {
            names: (&ctx.skill.skill.name, channeled),
            interval,
            own: (own_cooldown, cast_time),
            cooldown_override: ctx.cooldown_override(),
            recovery: ctx.cooldown_recovery(),
            cooldown: (total, cooldown),
            rates: (cap, rate),
            doubled,
        };
        skill_rate::channeling(b, &cwc, &sim.named(names));
    }
    out.set("ChannelTimeToTrigger", interval);
    out.skill.info_message = Some(format!("{NAME}'s Trigger: {channeled}"));
    Some(Trigger::at_rate(rate, ctx.db, ctx.cfg))
}
