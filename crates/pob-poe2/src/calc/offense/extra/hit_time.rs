//! Time between hits of skills with a fixed hit time or a channeled hit time
//! (`CalcOffence.lua:3133-3158` and `3247-3263`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::game_data::SkillDef;

use crate::calc::skill::SkillSetup;

/// The time between hits and the hit rate of a skill (`output.HitTime` and `output.HitSpeed`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::calc::offense) struct HitTiming {
    pub time: f64,
    pub speed: f64,
}

/// What the hit timing of a hand pass depends on.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct HitTimingInput {
    /// Time of one use of the skill (`output.Time`).
    pub time: f64,
    pub cooldown: Option<f64>,
    pub is_attack: bool,
    pub channel_release: bool,
    pub detonation_interval: Option<f64>,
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
pub(in crate::calc::offense) fn hit_timing(
    setup: &SkillSetup,
    input: &HitTimingInput,
) -> Option<HitTiming> {
    if let Some(time) = hit_time_override(setup) {
        return Some(HitTiming {
            time,
            speed: 1.0 / time,
        });
    }
    if setup.data.contains_key("triggeredOnDeath") || input.time <= 0.0 {
        return None;
    }
    if let Some(interval) = input.detonation_interval {
        let time = input.time.max(interval);
        return Some(HitTiming {
            time,
            speed: 1.0 / time,
        });
    }
    let multiplier = setup.data.get("hitTimeMultiplier")?;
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

/// Detonation time and the active patch limit of a skill.
pub(in crate::calc::offense) struct Detonation {
    pub time: f64,
    pub base_limit: f64,
    pub extra_limit: f64,
}

impl Detonation {
    pub(in crate::calc::offense) fn limit(&self) -> f64 {
        (self.base_limit + self.extra_limit).floor()
    }

    pub(in crate::calc::offense) fn interval(&self) -> Option<f64> {
        let limit = self.limit();
        (self.time > 0.0 && limit > 0.0).then(|| self.time / limit)
    }
}

pub(in crate::calc::offense) fn detonation_time(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let base = db.sum(ModType::Base, &["DetonationTime"], cfg);
    let inc = 1.0 + db.sum(ModType::Inc, &["DetonationTime"], cfg) / 100.0;
    base * inc * db.more(&["DetonationTime"], cfg)
}

/// Active patches each hit once after this delay. The limit constrains their hit rate.
pub(in crate::calc::offense) fn detonation(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    setup: &SkillSetup,
) -> Option<Detonation> {
    let limited = setup
        .data
        .get("hitRateLimitedByDetonation")
        .is_some_and(|&flag| flag != 0.0);
    (limited && setup.types.contains("DetonatesAfterTime")).then(|| Detonation {
        time: detonation_time(db, cfg),
        base_limit: db.sum(ModType::Base, &["ActiveEarthquakeLimit"], cfg),
        extra_limit: db.sum(ModType::Base, &["SkillLimit"], cfg),
    })
}

/// Hits per second for ailment stack potential (`CalcOffence.lua:5257-5261`). A cooldown caps the
/// rate by `HitTime` (or `Time`); otherwise `HitSpeed` (or `Speed`) applies.
pub(in crate::calc::offense) fn hit_rate(
    cooldown: Option<f64>,
    speed: (f64, Option<f64>),
    time: (f64, Option<f64>),
) -> f64 {
    cooldown.map_or(speed.1.unwrap_or(speed.0), |cd| {
        1.0 / cd.max(time.1.unwrap_or(time.0))
    })
}

/// Whether a fixed time replaces the use time of the skill, also when it is triggered.
pub(in crate::calc::offense) fn has_fixed_use_time(setup: &SkillSetup) -> bool {
    ["timeOverride", "fixedCastTime"]
        .iter()
        .any(|name| setup.data.get(*name).is_some_and(|v| *v != 0.0))
}

/// Whether the skill has no use time, so it has no speed (`CalcOffence.lua:2998`).
pub(in crate::calc::offense) fn has_no_use_time(skill: &SkillDef, setup: &SkillSetup) -> bool {
    let flag = |name: &str| setup.data.get(name).is_some_and(|v| *v != 0.0);
    skill.cast_time == Some(0.0) && !flag("castTimeOverride") && !flag("triggered")
}

/// Whether the skill takes its speed from the normal attack or cast time. A fixed time override,
/// a fixed cast time, and a trigger time or rate replace it (`CalcOffence.lua:2850-2868`).
pub(in crate::calc::offense) fn has_normal_speed(skill: &SkillDef, setup: &SkillSetup) -> bool {
    let flag = |name: &str| setup.data.get(name).is_some_and(|v| *v != 0.0);
    !(has_no_use_time(skill, setup)
        || has_fixed_use_time(setup)
        || flag("triggered") && (flag("triggerTime") || flag("triggerRate")))
}

/// Whether a fixed time between hits replaces the time of the skill.
pub(in crate::calc::offense) fn has_fixed_hit_time(setup: &SkillSetup) -> bool {
    let flag = |name: &str| setup.data.get(name).is_some_and(|v| *v != 0.0);
    flag("hitTimeOverride") || flag("maxHitRatePerEnemy") || flag("hitRateLimitedByDetonation")
}

#[cfg(test)]
mod tests {
    use super::{
        HitTiming, HitTimingInput, SkillDef, SkillSetup, has_normal_speed, hit_rate, hit_timing,
    };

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
            detonation_interval: None,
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

    fn skill(cast_time: f64) -> Result<SkillDef, String> {
        serde_json::from_value(pob_fixtures::complete_skill(serde_json::json!({
            "id": "Test", "name": "Test", "is_support": false, "cast_time": cast_time,
            "base_effectiveness": null, "incremental_effectiveness": null,
            "damage_effectiveness": null, "skill_types": [], "require_skill_types": [],
            "add_skill_types": [], "exclude_skill_types": [], "levels": [],
            "quality_stats": [], "alt_quality_stats": [], "stat_sets": []
        })))
        .map_err(|e| e.to_string())
    }

    #[test]
    fn only_skills_without_another_use_time_have_the_normal_speed() -> Result<(), String> {
        let normal = skill(1.0)?;
        assert!(has_normal_speed(&normal, &setup(&[])));
        assert!(has_normal_speed(&normal, &setup(&[("triggered", 1.0)])));
        for other_speed in [
            &[("timeOverride", 1.0)][..],
            &[("fixedCastTime", 1.0)],
            &[("triggered", 1.0), ("triggerRate", 2.0)],
            &[("triggered", 1.0), ("triggerTime", 2.0)],
        ] {
            assert!(!has_normal_speed(&normal, &setup(other_speed)));
        }
        let instant = skill(0.0)?;
        assert!(!has_normal_speed(&instant, &setup(&[])));
        assert!(has_normal_speed(
            &instant,
            &setup(&[("castTimeOverride", 1.0)])
        ));
        assert!(has_normal_speed(&instant, &setup(&[("triggered", 1.0)])));
        Ok(())
    }
}
