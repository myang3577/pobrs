//! Skills that trigger when the player focuses (`helmetFocusHandler`).

use super::super::tick_round;
use super::{Trigger, TriggerContext, own_cooldown};
use crate::calc::breakdown::calcs::triggers::skill_rate::{self, Focus};
use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;

const MILLISECONDS: f64 = 1000.0;

/// The player focuses again as soon as the cooldown of Focus allows.
pub(super) fn calculate(ctx: &TriggerContext<'_, '_>, out: &mut Poe1CalcOutput) -> Option<Trigger> {
    ctx.skill.trigger_support()?;
    let focus = ctx.env.data.skill_by_id("Focus")?;
    let duration = focus.stat_sets.first()?.constant_stats.first()?.value / MILLISECONDS;
    let recovery = modifier(ctx.db, ctx.cfg, &["FocusCooldownRecovery"]);
    let base = focus.levels.first()?.cooldown?;
    let cooldown = base / recovery;
    let support = ctx.support_cooldown().unwrap_or(0.0);
    let trigger = support / ctx.cooldown_recovery();
    let own_cooldown = own_cooldown(ctx.skill, ctx.db, ctx.cfg);
    let own = own_cooldown.unwrap_or(0.0);
    let limit = tick_round(own.max(trigger), ctx.env.constants.misc.server_tick_rate);
    if let Some(b) = out.breakdown() {
        let values = Focus {
            own: own_cooldown,
            trigger: support,
            recovery: (ctx.cooldown_recovery(), recovery),
            ignores_tick_rate: false,
            base: (base, duration),
        };
        skill_rate::focus(b, &values, ctx.env.constants.misc.server_tick_rate);
    }
    if limit != 0.0 {
        out.set("TriggerRateCap", 1.0 / limit);
    }
    let rate = 1.0 / (duration + cooldown);
    out.set("SkillTriggerRate", rate);
    Some(Trigger::at_rate(rate, ctx.db, ctx.cfg))
}
