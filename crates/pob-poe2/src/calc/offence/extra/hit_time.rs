//! Time between hits of skills with a fixed hit time or a channelled hit time
//! (`CalcOffence.lua:3133-3158` and `3247-3263`).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use crate::calc::skill::{MainSkill, SkillSetup};

/// Skills whose `preDamageFunc` sets `hitTimeMultiplier` and `channelTimeMultiplier` to
/// `channelPercentOfAttackTime` (`act_dex.lua:7277`, `act_int.lua:10497`, `act_str.lua:15070`).
/// Other skills with that stat, such as Plasma Blast, keep their normal hit rate.
const CHANNEL_PERCENT_HIT_TIME_SKILLS: [&str; 3] =
    ["SnipePlayer", "GatheringStormPlayer", "PerfectStrikePlayer"];

/// Applies the `preDamageFunc` of the skills that release a channel after a percent of their
/// attack time.
pub(in crate::calc::offence) fn apply_channel_hit_time(skill_id: &str, setup: &mut SkillSetup) {
    if !CHANNEL_PERCENT_HIT_TIME_SKILLS.contains(&skill_id) {
        return;
    }
    let Some(percent) = setup.data.get("channelPercentOfAttackTime").copied() else {
        return;
    };
    setup.data.insert("hitTimeMultiplier".to_owned(), percent);
    setup
        .data
        .insert("channelTimeMultiplier".to_owned(), percent);
}

/// Applies stage multipliers for multi-stage skills (`CalcActiveSkill.lua:890-900`), defaulting to
/// stage 1 when no saved `skillStageCount` is present, and configures Detonating Arrow timing
/// (`act_dex.lua:1186`).
pub(in crate::calc::offence) fn apply_stage_modifiers(
    main: &MainSkill<'_>,
    base_db: &mut ModDB<'_>,
    base_cfg: &EvalConfig,
    setup: &mut SkillSetup,
) {
    let skill_tag = main.skill.name.replace(' ', "");
    let max_stages = base_db.sum(
        ModType::Base,
        &[&format!("Multiplier:{skill_tag}MaxStages")],
        base_cfg,
    );
    if max_stages <= 0.0 {
        return;
    }
    let min_stage = 1.0
        + base_db.sum(
            ModType::Base,
            &[&format!("Multiplier:{skill_tag}MinimumStage")],
            base_cfg,
        );
    let saved = main
        .gem
        .and_then(|g| g.skill_stage_count)
        .map_or(1.0, f64::from);
    let raw_stage = saved.max(min_stage);
    if raw_stage <= 0.0 {
        return;
    }
    let stage = raw_stage.min(max_stages);
    base_db
        .state
        .set_multiplier(&format!("{skill_tag}Stage"), stage);
    base_db.state.set_multiplier(
        &format!("{skill_tag}StageAfterFirst"),
        (raw_stage - 1.0).clamp(0.0, (max_stages - 1.0).max(0.0)),
    );
    if main.skill.id == "DetonatingArrowPlayer" {
        setup.data.insert("hitTimeMultiplier".to_owned(), stage);
        setup.data.insert("channelTimeMultiplier".to_owned(), stage);
    }
}

/// The time between hits and the hit rate of a skill (`output.HitTime` and `output.HitSpeed`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::calc::offence) struct HitTiming {
    pub time: f64,
    pub speed: f64,
}

/// What the hit timing of a hand pass depends on.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc::offence) struct HitTimingInput {
    /// Time of one use of the skill (`output.Time`).
    pub time: f64,
    pub cooldown: Option<f64>,
    pub is_attack: bool,
    pub channel_release: bool,
    pub tick_rate: f64,
}

/// The fixed time between hits of a skill with `hitTimeOverride`. A skill with a
/// `maxHitRatePerEnemy` hits at most that often (`CalcOffence.lua:3133-3141`).
fn hit_time_override(setup: &SkillSetup) -> Option<f64> {
    if setup.data.contains_key("triggeredOnDeath") {
        return None;
    }
    let time = setup.data.get("hitTimeOverride").copied();
    let max_rate = setup.data.get("maxHitRatePerEnemy").copied();
    match (time, max_rate) {
        (Some(time), Some(max_rate)) => Some(time.max(max_rate)),
        (time, max_rate) => time.or(max_rate),
    }
    .filter(|time| *time > 0.0)
}

/// The hit timing of a skill with a fixed hit time or a `hitTimeMultiplier`. Spells use the
/// timing of their pass. Attacks use the timing that upstream calculates again after it combines
/// the hands, which adds the cooldown also for channel release skills and limits the hit rate to
/// the server tick rate.
pub(in crate::calc::offence) fn hit_timing(
    setup: &SkillSetup,
    input: &HitTimingInput,
) -> Option<HitTiming> {
    if let Some(time) = hit_time_override(setup) {
        return Some(HitTiming {
            time,
            speed: 1.0 / time,
        });
    }
    let multiplier = setup.data.get("hitTimeMultiplier")?;
    if setup.data.contains_key("triggeredOnDeath") || input.time <= 0.0 {
        return None;
    }
    let mut time = input.time * multiplier;
    if input.channel_release
        && let Some(min_time) = setup.data.get("minChannelTime")
    {
        time = time.max(*min_time);
    }
    let triggered = setup.data.get("triggered").is_some_and(|v| *v != 0.0);
    let speed = match input.cooldown {
        Some(cooldown) if triggered => 1.0 / time.max(cooldown),
        Some(cooldown) if input.is_attack || !input.channel_release => 1.0 / (time + cooldown),
        _ if input.is_attack => (1.0 / time).min(input.tick_rate),
        _ => 1.0 / time,
    };
    Some(HitTiming { time, speed })
}

/// Hits per second for ailment stack potential (`CalcOffence.lua:5257-5261`). A cooldown caps the
/// rate by `HitTime` (or `Time`); otherwise `HitSpeed` (or `Speed`) applies.
pub(in crate::calc::offence) fn hit_rate(
    cooldown: Option<f64>,
    speed: (f64, Option<f64>),
    time: (f64, Option<f64>),
) -> f64 {
    cooldown.map_or(speed.1.unwrap_or(speed.0), |cd| {
        1.0 / cd.max(time.1.unwrap_or(time.0))
    })
}

#[cfg(test)]
mod tests {
    use super::{HitTiming, HitTimingInput, hit_rate, hit_timing};

    use crate::calc::skill::SkillSetup;

    fn setup(entries: &[(&str, f64)]) -> SkillSetup {
        let mut setup = SkillSetup::default();
        for (key, value) in entries {
            setup.data.insert((*key).to_owned(), *value);
        }
        setup
    }

    fn input(cooldown: Option<f64>, is_attack: bool, channel_release: bool) -> HitTimingInput {
        HitTimingInput {
            time: 0.5,
            cooldown,
            is_attack,
            channel_release,
            tick_rate: 30.0,
        }
    }

    #[test]
    fn hit_rate_prefers_hit_speed_over_speed() {
        assert_eq!(hit_rate(None, (2.0, Some(4.0)), (0.5, Some(0.25))), 4.0);
        assert_eq!(hit_rate(None, (2.0, None), (0.5, None)), 2.0);
    }

    #[test]
    fn hit_rate_with_cooldown_uses_hit_time_over_time() {
        assert_eq!(
            hit_rate(Some(0.1), (2.0, Some(4.0)), (0.5, Some(0.25))),
            4.0
        );
        assert_eq!(hit_rate(Some(0.1), (2.0, None), (0.5, None)), 2.0);
        assert_eq!(
            hit_rate(Some(1.0), (2.0, Some(4.0)), (0.5, Some(0.25))),
            1.0
        );
    }

    #[test]
    fn channel_release_spell_ignores_the_cooldown_and_attack_adds_it() {
        let snipe = setup(&[("hitTimeMultiplier", 2.0), ("minChannelTime", 1.5)]);
        let spell = hit_timing(&snipe, &input(Some(1.0), false, true));
        assert_eq!(
            spell,
            Some(HitTiming {
                time: 1.5,
                speed: 1.0 / 1.5
            })
        );
        let attack = hit_timing(&snipe, &input(Some(1.0), true, true));
        assert_eq!(
            attack,
            Some(HitTiming {
                time: 1.5,
                speed: 1.0 / 2.5
            })
        );
    }

    #[test]
    fn triggered_skill_hits_at_the_slower_of_hit_time_and_cooldown() {
        let skill = setup(&[("hitTimeMultiplier", 2.0), ("triggered", 1.0)]);
        let timing = hit_timing(&skill, &input(Some(4.0), true, false));
        assert_eq!(timing.map(|t| t.speed), Some(0.25));
    }

    #[test]
    fn attack_hit_rate_is_limited_to_the_server_tick_rate() {
        let skill = setup(&[("hitTimeMultiplier", 0.01)]);
        assert_eq!(
            hit_timing(&skill, &input(None, true, false)).map(|t| t.speed),
            Some(30.0)
        );
        let spell_speed = hit_timing(&skill, &input(None, false, false)).map_or(0.0, |t| t.speed);
        assert!((spell_speed - 200.0).abs() < 1e-9, "{spell_speed}");
    }
}
