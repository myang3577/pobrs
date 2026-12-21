//! Whether a skill shows its average hit instead of its damage per second (`skillData.showAverage`
//! and `skillFlags.showAverage` of `CalcOffence.lua`).

use super::HandResult;
use crate::calc::offense::extra::{has_fixed_hit_time, has_fixed_use_time, has_normal_speed};
use crate::calc::offense::mechanics::is_self_cast;
use crate::calc::skill::{MainSkill, SkillSetup};

/// `skillData.showAverage`, which crossbow skills clear after the hands calculate their leech
/// (`CalcOffence.lua:4840`, `:5130-5133`).
#[derive(Debug, Clone, Copy)]
pub(in crate::calc::offense) struct ShowAverage {
    /// While the hands calculate.
    pub hands: bool,
    /// At the end of the calculation.
    pub skill: bool,
}

/// Whether a skill shows its average hit instead of its DPS.
pub(in crate::calc::offense) struct Average {
    /// `skillData.combinesHitsWhenDualWielding`.
    pub combines_hits: bool,
    /// `skillData.showAverage`.
    pub data: ShowAverage,
    /// `skillFlags.showAverage`.
    pub flag: bool,
}

/// The average of the skill. A fixed hit time hides the average in the normal speed branch only
/// (`CalcOffence.lua:3233`). A trigger rate clears only the data: upstream sets the skill flags
/// from it before (`CalcOffence.lua:703`, `3088`).
pub(in crate::calc::offense) fn average(
    main: &MainSkill<'_>,
    setup: &SkillSetup,
    first: &HandResult,
) -> Average {
    let flag = |name: &str| setup.data.get(name).is_some_and(|v| *v != 0.0);
    let normal_speed = has_normal_speed(main.skill, setup);
    let fixed_hit_time = normal_speed && has_fixed_hit_time(setup);
    let before_reload = flag("showAverage")
        && (!normal_speed || first.cooldown.is_none() || !is_self_cast(setup))
        && !fixed_hit_time;
    let shown = before_reload && first.reload.is_none();
    let by_trigger_rate = flag("triggered")
        && flag("triggerRate")
        && !flag("triggerTime")
        && !has_fixed_use_time(setup);
    Average {
        combines_hits: flag("combinesHitsWhenDualWielding"),
        data: ShowAverage {
            hands: before_reload && !by_trigger_rate,
            skill: shown && !by_trigger_rate,
        },
        flag: shown,
    }
}
