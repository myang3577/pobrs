//! Skills that trigger when the player focuses (`helmetFocusHandler`).

use super::{SERVER_TICK_RATE, Trigger, TriggerContext, own_cooldown};
use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;

const MILLISECONDS: f64 = 1000.0;

/// The player focuses again as soon as the cooldown of Focus allows.
pub(super) fn calculate(ctx: &TriggerContext<'_, '_>, out: &mut Poe1CalcOutput) -> Option<Trigger> {
    ctx.skill.trigger_support()?;
    let focus = ctx.env.data.skill_by_id("Focus")?;
    let duration = focus.stat_sets.first()?.constant_stats.first()?.value / MILLISECONDS;
    let recovery = modifier(ctx.db, ctx.cfg, &["FocusCooldownRecovery"]);
    let cooldown = focus.levels.first()?.cooldown? / recovery;
    let trigger = ctx.support_cooldown().unwrap_or(0.0) / ctx.cooldown_recovery();
    let own = own_cooldown(ctx.skill, ctx.db, ctx.cfg).unwrap_or(0.0);
    let limit = (own.max(trigger) * SERVER_TICK_RATE).ceil() / SERVER_TICK_RATE;
    if limit != 0.0 {
        out.set("TriggerRateCap", 1.0 / limit);
    }
    let rate = 1.0 / (duration + cooldown);
    out.set("SkillTriggerRate", rate);
    Some(Trigger::at_rate(rate, ctx.db, ctx.cfg))
}
