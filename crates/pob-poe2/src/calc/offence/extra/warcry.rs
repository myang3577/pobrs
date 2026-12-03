//! Infernal Cry exerted attacks: empowered attack count, uptime, and extra fire damage
//! (`CalcPerform.lua:1411` and `2195-2216`, `CalcOffence.lua:3482-3512` and `3730-3767`).

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;

use super::super::mechanics::compute_cooldown;
use super::super::{PassContext, prepare_skill_setup, skill_cfg, unarmed_weapon};
use super::mod_mult_full;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::{defence, skill};

/// Base time of a warcry in seconds (`CalcSetup.lua:64`).
const WARCRY_CAST_TIME: f64 = 0.8;
/// Skill types of a skill that no warcry exerts (`CalcOffence.lua:3458`).
const NEVER_EXERTED_TYPES: [&str; 4] = [
    "NeverExertable",
    "Triggered",
    "OtherThingUsesSkill",
    "Retaliation",
];

/// What an enabled Infernal Cry contributes. It does not depend on the attack that it exerts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::calc) struct InfernalCry {
    duration: f64,
    cooldown: f64,
    /// `1 / WarcryCastTime` scaled by the warcry speed. The action speed applies per attack.
    cast_speed: f64,
    instant: bool,
    empowered_count: f64,
    stored_uses: f64,
    /// Percent of damage that exerted attacks gain as extra fire damage.
    extra_fire_percent: f64,
}

/// Finds the first enabled Infernal Cry and calculates the part of it that does not depend on
/// the exerted attack.
pub(in crate::calc) fn infernal_cry(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
) -> Option<InfernalCry> {
    let unarmed = unarmed_weapon(env, constants);
    let weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
    for group in skill::active_groups(doc) {
        for entry in skill::group_active_skills(group, data) {
            if entry.skill.name != "Infernal Cry" {
                continue;
            }
            let (db, setup, level) =
                prepare_skill_setup(env, &entry, weapon, group.slot.as_deref(), data, constants);
            let cfg = skill_cfg(
                env,
                entry.skill,
                &setup,
                Some(weapon),
                None,
                group.slot.clone(),
            );
            let level_def = skill::level_def(entry.skill, level);
            let tick_rate = env.misc("ServerTickRate", super::super::SERVER_TICK_RATE);
            let duration_names = ["Duration", "PrimaryDuration", "DamagingAilmentDuration"];
            let duration = (setup.data.get("duration").copied().unwrap_or(0.0)
                + db.sum(ModType::Base, &["Duration", "PrimaryDuration"], &cfg))
                * mod_mult_full(&db, &cfg, &duration_names).max(0.0);
            let stored_uses = level_def.and_then(|l| l.stored_uses).map_or_else(
                || db.sum(ModType::Base, &["AdditionalCooldownUses"], &cfg),
                f64::from,
            );
            return Some(InfernalCry {
                duration,
                cooldown: compute_cooldown(&db, &cfg, &setup, level_def, tick_rate).unwrap_or(0.0),
                cast_speed: mod_mult_full(&db, &cfg, &["WarcrySpeed"]) / WARCRY_CAST_TIME,
                instant: db.flag(&["InstantWarcry"], &cfg)
                    || setup.data.contains_key("SupportedByAutoexertion"),
                empowered_count: empowered_attacks(env, &db, &cfg),
                stored_uses,
                extra_fire_percent: db.sum(
                    ModType::Base,
                    &["InfernalExtraFireDamageMultiplier"],
                    &cfg,
                ),
            });
        }
    }
    None
}

/// Attacks that the warcry empowers: one per `WarcryPowerPer` of enemy power up to
/// `WarcryPowerCap`, plus the extra empowered attacks (`CalcPerform.lua:2200-2210`).
fn empowered_attacks(env: &Env, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let power = defence::warcry_power(env);
    let per = db.sum(ModType::Base, &["WarcryPowerPer"], cfg);
    let cap = db.sum(ModType::Base, &["WarcryPowerCap"], cfg);
    if per <= 0.0 {
        return 0.0;
    }
    let base = (power.min(cap) / per).floor();
    if base <= 0.0 {
        return 0.0;
    }
    let extra = env.db.sum(ModType::Base, &["ExtraEmpoweredAttacks"], cfg);
    (base + extra) * env.db.more(&["ExtraEmpoweredAttacks"], cfg)
}

/// The exerted attack outputs of one attack pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::calc::offence) struct ExertedAttacks {
    /// The Infernal Cry that exerts this attack.
    cry: Option<InfernalCry>,
    cast_time: f64,
    cry_uptime: f64,
    uptime: f64,
    /// `calcLib.mod` of the exerted attack damage (`ExertedAttackAvgDmg`).
    average_damage: f64,
    increased_damage: f64,
    max_hit: bool,
}

/// Percent of attacks that the warcry empowers: its empowered attacks per attack rate against its
/// cooldown and cast time (`CalcOffence.lua:3488-3490`).
fn cry_uptime_ratio(cry: &InfernalCry, speed: f64, cast_time: f64) -> f64 {
    let base = ((cry.empowered_count / speed) / (cry.cooldown + cast_time)).min(1.0) * 100.0;
    (base * cry.stored_uses).min(100.0)
}

/// Calculates the exerted attacks of an attack pass. `speed` is the combined attack rate of all
/// hands (`globalOutput.Speed`). The empowered uptime override applies without an Infernal Cry
/// (`CalcOffence.lua:3730-3767`).
pub(in crate::calc::offence) fn exerted_attacks(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
    speed: f64,
) -> ExertedAttacks {
    let cry = ctx.env.infernal_cry.filter(|_| {
        ctx.setup.types.contains("Melee")
            && !NEVER_EXERTED_TYPES
                .iter()
                .any(|kind| ctx.setup.types.contains(*kind))
    });
    let cast_time = cry.map_or(0.0, |cry| {
        if cry.instant {
            0.0
        } else {
            1.0 / (cry.cast_speed * ctx.action_speed).min(ctx.tick_rate)
        }
    });
    let cry_uptime = cry.map_or(0.0, |cry| cry_uptime_ratio(&cry, speed, cast_time));
    let always_empowered = ctx
        .db
        .flag(&["MaxBoostedUptimeRatio", "MaxEmpoweredUptimeRatio"], cfg);
    let uptime = if always_empowered { 100.0 } else { cry_uptime };
    ExertedAttacks {
        cry,
        cast_time,
        cry_uptime,
        uptime,
        average_damage: mod_mult_full(ctx.db, cfg, &["EmpoweredIncrease"]),
        increased_damage: ctx.db.sum(ModType::Inc, &["EmpoweredIncrease"], cfg),
        max_hit: ctx.db.flag(&["Condition:WarcryMaxHit"], cfg),
    }
}

impl ExertedAttacks {
    /// Whether an Infernal Cry exerts the attack.
    pub(in crate::calc::offence) fn has_cry(&self) -> bool {
        self.cry.is_some()
    }

    /// The modifiers that the exerted attacks add to the attack, scaled by the uptime.
    pub(in crate::calc::offence) fn mods(&self) -> Vec<Mod> {
        let scale = if self.max_hit {
            1.0
        } else {
            self.uptime / 100.0
        };
        let mut mods = Vec::new();
        let extra_fire_percent = self.cry.map_or(0.0, |cry| cry.extra_fire_percent);
        if extra_fire_percent > 0.0 {
            let infernal_scale = if self.max_hit {
                1.0
            } else {
                self.cry_uptime / 100.0
            };
            mods.push(
                Mod::number(
                    "DamageGainAsFire",
                    ModType::Base,
                    extra_fire_percent * infernal_scale,
                )
                .with_flags(ModFlags::MELEE)
                .with_source("Uptime Scaled Infernal Cry"),
            );
        }
        if self.uptime > 0.0 && self.increased_damage != 0.0 {
            mods.push(
                Mod::number("Damage", ModType::Inc, self.increased_damage * scale)
                    .with_flags(ModFlags::ATTACK)
                    .with_source("Uptime Scaled Empowered Attacks"),
            );
        }
        mods
    }

    /// Writes the Infernal Cry and exerted attack outputs.
    pub(in crate::calc::offence) fn record(&self, out: &mut CalcOutput) {
        if let Some(cry) = &self.cry {
            out.set_flag("CreateWarcryOffensiveCalcSection", true);
            out.set("InfernalCryDuration", cry.duration);
            out.set("InfernalCryCooldown", cry.cooldown);
            out.set("InfernalCryCastTime", self.cast_time);
            out.set("InfernalEmpoweredCount", cry.empowered_count);
            out.set("InfernalCryUptimeRatio", self.cry_uptime);
            out.set("GlobalWarcryUptimeRatio", self.cry_uptime);
            out.set_flag("InfernalCryCalculated", true);
        }
        out.set("ExertedAttackUptimeRatio", self.uptime);
        if self.uptime > 0.0 {
            out.set("ExertedAttackAvgDmg", self.average_damage);
            out.set(
                "ExertedAttackHitEffect",
                self.average_damage * self.uptime / 100.0,
            );
            out.set("ExertedAttackMaxHitEffect", self.average_damage);
            out.set_flag("ExertedAttackUptimeRatioCalculated", true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ExertedAttacks, InfernalCry, cry_uptime_ratio};
    use pob_core::mod_db::{ModFlags, ModValue};

    fn cry() -> InfernalCry {
        InfernalCry {
            duration: 8.0,
            cooldown: 10.263,
            cast_speed: 1.25 * 1.33,
            instant: false,
            empowered_count: 2.0,
            stored_uses: 1.0,
            extra_fire_percent: 40.0,
        }
    }

    #[test]
    fn uptime_is_empowered_attacks_per_cooldown_and_cast_time() {
        let cast_time = 1.0 / (cry().cast_speed);
        let uptime = cry_uptime_ratio(&cry(), 1.432, cast_time);
        assert!((uptime - 12.855).abs() < 0.001, "{uptime}");
        // Slow attackers empower for the whole cooldown, and stored uses cap at 100%.
        assert_eq!(cry_uptime_ratio(&cry(), 0.01, cast_time), 100.0);
        let stored = InfernalCry {
            stored_uses: 20.0,
            ..cry()
        };
        assert_eq!(cry_uptime_ratio(&stored, 1.432, cast_time), 100.0);
    }

    #[test]
    fn extra_fire_damage_scales_with_uptime_unless_the_hit_is_maximum() {
        let exerted = |max_hit| ExertedAttacks {
            cry: Some(cry()),
            cast_time: 0.6,
            cry_uptime: 25.0,
            uptime: 25.0,
            average_damage: 1.0,
            increased_damage: 0.0,
            max_hit,
        };
        let value = |max_hit| {
            let mods = exerted(max_hit).mods();
            assert_eq!(mods.len(), 1);
            assert_eq!(mods[0].name, "DamageGainAsFire");
            assert_eq!(mods[0].flags, ModFlags::MELEE);
            mods[0].value.clone()
        };
        assert_eq!(value(false), ModValue::Number(10.0));
        assert_eq!(value(true), ModValue::Number(40.0));
    }
}
