//! Infernal Cry exerted attacks: empowered attack count, uptime, and extra fire damage
//! (`CalcPerform.lua:1411` and `2195-2216`, `CalcOffence.lua:3482-3512` and `3730-3767`).

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModDB, ModFlags, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use super::super::mechanics::skill_cooldown;
use super::super::{PassContext, prepare_skill_setup, skill_cfg, unarmed_weapon};
use super::ancestral_boost::{AncestralBoosts, ancestral_boosts};
use super::mod_mult_full;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;
use crate::calc::{defence, skill};

/// Skill types of a skill that no warcry exerts (`CalcOffence.lua:3458`).
const NEVER_EXERTED_TYPES: [&str; 4] = [
    "NeverExertable",
    "Triggered",
    "OtherThingUsesSkill",
    "Retaliation",
];

/// `1 / WarcryCastTime` of a warcry scaled by its warcry speed.
fn base_cast_speed(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    mod_mult_full(db, cfg, &["WarcrySpeed"]) / db.sum(ModType::Base, &["WarcryCastTime"], cfg)
}

/// Whether a warcry takes no time to use.
fn is_instant(db: &dyn ModStore, cfg: &EvalConfig, setup: &SkillSetup) -> bool {
    db.flag(&["InstantWarcry"], cfg) || setup.data.contains_key("SupportedByAutoexertion")
}

fn cast_time(cast_speed: f64, instant: bool, action_speed: f64, tick_rate: f64) -> f64 {
    if instant {
        0.0
    } else {
        1.0 / (cast_speed * action_speed).min(tick_rate)
    }
}

/// The cast time of a warcry (`calcWarcryCastTime`, `CalcOffence.lua:435-443`).
pub(in crate::calc::offence) fn warcry_cast_time(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    setup: &SkillSetup,
    action_speed: f64,
    tick_rate: f64,
) -> f64 {
    cast_time(
        base_cast_speed(db, cfg),
        is_instant(db, cfg, setup),
        action_speed,
        tick_rate,
    )
}

/// The timing of an enabled warcry. It does not depend on the attack that it exerts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::calc) struct WarcryTiming {
    duration: f64,
    cooldown: f64,
    /// `1 / WarcryCastTime` scaled by the warcry speed. The action speed applies per attack.
    cast_speed: f64,
    instant: bool,
    stored_uses: f64,
}

impl WarcryTiming {
    /// The cast time of the warcry at an action speed (`calcWarcryCastTime`).
    fn cast_time(&self, ctx: &PassContext<'_>) -> f64 {
        cast_time(
            self.cast_speed,
            self.instant,
            ctx.action_speed,
            ctx.tick_rate,
        )
    }

    /// Percent of attacks that the warcry exerts: its exerted attacks per attack rate against its
    /// cooldown and cast time (`CalcOffence.lua:3464-3466`).
    fn uptime_ratio(&self, exerted: f64, speed: f64, cast_time: f64) -> f64 {
        let base = ((exerted / speed) / (self.cooldown + cast_time)).min(1.0) * 100.0;
        (base * self.stored_uses).min(100.0)
    }
}

/// What an enabled Infernal Cry contributes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::calc) struct InfernalCry {
    timing: WarcryTiming,
    empowered_count: f64,
    /// Percent of damage that exerted attacks gain as extra fire damage.
    extra_fire_percent: f64,
}

/// What an enabled Ancestral Cry contributes to the outputs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::calc) struct AncestralCry {
    timing: WarcryTiming,
    exerts_count: f64,
}

/// The enabled warcries that exert the attacks of the main skill.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::calc) struct Warcries {
    pub(in crate::calc) infernal: Option<InfernalCry>,
    pub(in crate::calc) ancestral: Option<AncestralCry>,
}

/// Finds the enabled warcries of a name and calculates the part of them that does not depend on
/// the exerted attack.
fn find_warcries<T>(
    (env, doc, data, constants): (&Env, &BuildDocument, &GameDataBundle, &Poe2Constants),
    name: &str,
    build: impl Fn(WarcryTiming, &dyn ModStore, &EvalConfig) -> T,
) -> Vec<T> {
    let mut found = Vec::new();
    for group in skill::enabled_groups(doc) {
        let env = env.of_group(doc, group);
        let unarmed = unarmed_weapon(env, constants);
        let weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
        for entry in skill::group_active_skills(group, data) {
            if entry.skill.name != name {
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
            let tick_rate = env.misc.server_tick_rate;
            let duration_names = ["Duration", "PrimaryDuration", "DamagingAilmentDuration"];
            let duration = (setup.data.get("duration").copied().unwrap_or(0.0)
                + db.sum(ModType::Base, &["Duration", "PrimaryDuration"], &cfg))
                * mod_mult_full(&db, &cfg, &duration_names).max(0.0);
            let stored_uses = level_def.and_then(|l| l.stored_uses).map_or_else(
                || db.sum(ModType::Base, &["AdditionalCooldownUses"], &cfg),
                f64::from,
            );
            let timing = WarcryTiming {
                duration,
                cooldown: skill_cooldown(&db, &cfg, &setup, level_def, tick_rate)
                    .map_or(0.0, |cooldown| cooldown.value),
                cast_speed: base_cast_speed(&db, &cfg),
                instant: is_instant(&db, &cfg, &setup),
                stored_uses,
            };
            found.push(build(timing, &db, &cfg));
        }
    }
    found
}

/// Finds the enabled Infernal Cry and Ancestral Cry.
pub(in crate::calc) fn warcries(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Warcries {
    let inputs = (env, doc, data, constants);
    Warcries {
        // The first warcry sets the timing. All of them empower attacks.
        infernal: find_warcries(inputs, "Infernal Cry", |timing, db, cfg| InfernalCry {
            timing,
            empowered_count: empowered_attacks(env, db, cfg),
            extra_fire_percent: db.sum(ModType::Base, &["InfernalExtraFireDamageMultiplier"], cfg),
        })
        .into_iter()
        .reduce(|first, other| InfernalCry {
            empowered_count: first.empowered_count + other.empowered_count,
            ..first
        }),
        ancestral: find_warcries(inputs, "Ancestral Cry", |timing, _, _| AncestralCry {
            timing,
            exerts_count: env.db.sum(
                ModType::Base,
                &["NumAncestralExerts"],
                &EvalConfig::default(),
            ),
        })
        .into_iter()
        .next(),
    }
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
    let extra = db.sum(ModType::Base, &["ExtraEmpoweredAttacks"], cfg);
    (base + extra) * db.more(&["ExtraEmpoweredAttacks"], cfg)
}

/// An enabled warcry that exerts the attack, with its cast time and uptime.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ActiveCry<T> {
    cry: T,
    cast_time: f64,
    uptime: f64,
}

/// The exerted attack outputs of one attack pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::calc::offence) struct ExertedAttacks {
    infernal: Option<ActiveCry<InfernalCry>>,
    ancestral: Option<ActiveCry<AncestralCry>>,
    boosts: AncestralBoosts,
    uptime: f64,
    /// `calcLib.mod` of the exerted attack damage (`ExertedAttackAvgDmg`).
    average_damage: f64,
    increased_damage: f64,
    max_hit: bool,
}

/// Whether warcries can exert the skill.
fn exertable(ctx: &PassContext<'_>) -> bool {
    !NEVER_EXERTED_TYPES
        .iter()
        .any(|kind| ctx.setup.types.contains(*kind))
}

/// Whether the config shows the hit with all warcries instead of the damage per second.
pub(in crate::calc::offence) fn shows_max_hit(ctx: &PassContext<'_>, cfg: &EvalConfig) -> bool {
    exertable(ctx) && ctx.db.flag(&["Condition:WarcryMaxHit"], cfg)
}

/// Calculates the exerted attacks of an attack pass. `speed` is the combined attack rate of all
/// hands (`globalOutput.Speed`). The empowered uptime override applies without an Infernal Cry
/// (`CalcOffence.lua:3730-3767`).
pub(in crate::calc::offence) fn exerted_attacks(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
    speed: f64,
) -> ExertedAttacks {
    let exertable = exertable(ctx);
    let infernal = ctx
        .env
        .warcries
        .infernal
        .filter(|_| exertable && ctx.setup.types.contains("Melee"))
        .map(|cry| {
            let cast_time = cry.timing.cast_time(ctx);
            let uptime = cry
                .timing
                .uptime_ratio(cry.empowered_count, speed, cast_time);
            ActiveCry {
                cry,
                cast_time,
                uptime,
            }
        });
    let ancestral = ctx
        .env
        .warcries
        .ancestral
        .filter(|_| exertable && ctx.setup.types.contains("MeleeSingleTarget"))
        .map(|cry| {
            let cast_time = cry.timing.cast_time(ctx);
            let uptime = cry.timing.uptime_ratio(cry.exerts_count, speed, cast_time);
            ActiveCry {
                cry,
                cast_time,
                uptime,
            }
        });
    let always_empowered = ctx
        .db
        .flag(&["MaxBoostedUptimeRatio", "MaxEmpoweredUptimeRatio"], cfg);
    let boosts = if ctx.env.mode.combat() {
        ancestral_boosts(ctx, cfg, speed)
    } else {
        AncestralBoosts::default()
    };
    let uptime = if always_empowered {
        100.0
    } else {
        infernal
            .map_or(0.0, |active| active.uptime)
            .max(boosts.uptime())
    };
    ExertedAttacks {
        infernal,
        ancestral,
        boosts,
        uptime,
        average_damage: mod_mult_full(ctx.db, cfg, &["EmpoweredIncrease"]),
        increased_damage: ctx.db.sum(ModType::Inc, &["EmpoweredIncrease"], cfg),
        max_hit: ctx.db.flag(&["Condition:WarcryMaxHit"], cfg),
    }
}

impl ExertedAttacks {
    /// Whether the uptime of a warcry or an Ancestral Boost depends on the attack rate.
    pub(in crate::calc::offence) fn depends_on_speed(&self) -> bool {
        self.infernal.is_some() || self.ancestral.is_some() || self.is_boosted()
    }

    /// Whether some attacks are Ancestrally Boosted.
    pub(super) fn is_boosted(&self) -> bool {
        self.boosts.uptime() > 0.0
    }

    /// The modifiers that the exerted attacks add to the attack, scaled by the uptime.
    pub(in crate::calc::offence) fn mods(&self) -> Vec<Mod> {
        let scale = if self.max_hit {
            1.0
        } else {
            self.uptime / 100.0
        };
        let mut mods = self.boosts.mods();
        let extra_fire_percent = self
            .infernal
            .map_or(0.0, |active| active.cry.extra_fire_percent);
        if extra_fire_percent > 0.0 {
            let infernal_scale = if self.max_hit {
                1.0
            } else {
                self.infernal.map_or(0.0, |active| active.uptime) / 100.0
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
        self.boosts.record(out);
        let mut global_uptime = 0.0;
        if let Some(active) = &self.infernal {
            let (cry, timing) = (&active.cry, &active.cry.timing);
            out.set_flag("CreateWarcryOffensiveCalcSection", true);
            out.set("InfernalCryDuration", timing.duration);
            out.set("InfernalCryCooldown", timing.cooldown);
            out.set("InfernalCryCastTime", active.cast_time);
            out.set("InfernalEmpoweredCount", cry.empowered_count);
            out.set("InfernalCryUptimeRatio", active.uptime);
            out.set_flag("InfernalCryCalculated", true);
            global_uptime += active.uptime;
        }
        if let Some(active) = &self.ancestral {
            let (cry, timing) = (&active.cry, &active.cry.timing);
            out.set("AncestralCryDuration", timing.duration);
            out.set("AncestralCryCooldown", timing.cooldown);
            out.set("AncestralCryCastTime", active.cast_time);
            out.set("AncestralExertsCount", cry.exerts_count);
            out.set("AncestralUpTimeRatio", active.uptime);
            out.set_flag("AncestralCryCalculated", true);
            global_uptime += active.uptime;
        }
        if self.infernal.is_some() || self.ancestral.is_some() {
            out.set("GlobalWarcryUptimeRatio", global_uptime);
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

/// Copies the warcry `Damage` modifiers to a skill whose stats say that they apply to it
/// (`CalcOffence.lua:960-967`). It also sets the Corrupted Cry stage multiplier from the
/// `conditionCorruptingCryStages` config (`ConfigOptions.lua:338-341`).
pub(in crate::calc::offence) fn apply_corrupted_cry_mods(
    env: &Env,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
) {
    if !db.flag(&["WarcryDamageAppliesToSkill"], cfg) {
        return;
    }
    let stacks = corrupting_cry_stages(env.config.number("conditionCorruptingCryStages"));
    db.state
        .set_multiplier("CorruptingCryStageAfterFirst", (stacks - 1.0).max(0.0));
    let warcry_cfg = EvalConfig {
        keyword_flags: KeywordFlags::WARCRY,
        ..EvalConfig::default()
    };
    for kind in [ModType::Inc, ModType::More] {
        for entry in db.tabulate(Some(kind), &["Damage"], &warcry_cfg) {
            let mut modifier = entry.source_mod;
            if modifier.keyword_flags.contains(KeywordFlags::WARCRY) {
                modifier.keyword_flags = KeywordFlags::from_bits(
                    modifier.keyword_flags.bits() & !KeywordFlags::WARCRY.bits(),
                );
                db.add_mod(modifier);
            }
        }
    }
}

/// Corrupted Cry stages from the `conditionCorruptingCryStages` config. It is a `count` input,
/// so 0 also uses the placeholder 10 (`ConfigTab.lua:1184-1188`).
fn corrupting_cry_stages(config: Option<f64>) -> f64 {
    config.filter(|&stages| stages != 0.0).unwrap_or(10.0)
}

#[cfg(test)]
mod tests {
    use super::{ActiveCry, ExertedAttacks, InfernalCry, WarcryTiming, corrupting_cry_stages};
    use pob_core::mod_db::{ModFlags, ModValue};

    fn timing() -> WarcryTiming {
        WarcryTiming {
            duration: 8.0,
            cooldown: 10.263,
            cast_speed: 1.25 * 1.33,
            instant: false,
            stored_uses: 1.0,
        }
    }

    fn cry() -> InfernalCry {
        InfernalCry {
            timing: timing(),
            empowered_count: 2.0,
            extra_fire_percent: 40.0,
        }
    }

    #[test]
    fn corrupting_cry_stages_use_the_placeholder_when_unset_or_zero() {
        assert_eq!(corrupting_cry_stages(None), 10.0);
        assert_eq!(corrupting_cry_stages(Some(0.0)), 10.0);
        assert_eq!(corrupting_cry_stages(Some(4.0)), 4.0);
    }

    #[test]
    fn uptime_is_exerted_attacks_per_cooldown_and_cast_time() {
        let cast_time = 1.0 / timing().cast_speed;
        let uptime = timing().uptime_ratio(2.0, 1.432, cast_time);
        assert!((uptime - 12.855).abs() < 0.001, "{uptime}");
        // Slow attackers empower for the whole cooldown, and stored uses cap at 100%.
        assert_eq!(timing().uptime_ratio(2.0, 0.01, cast_time), 100.0);
        let stored = WarcryTiming {
            stored_uses: 20.0,
            ..timing()
        };
        assert_eq!(stored.uptime_ratio(2.0, 1.432, cast_time), 100.0);
    }

    #[test]
    fn extra_fire_damage_scales_with_uptime_unless_the_hit_is_maximum() {
        let exerted = |max_hit| ExertedAttacks {
            boosts: super::AncestralBoosts::default(),
            infernal: Some(ActiveCry {
                cry: cry(),
                cast_time: 0.6,
                uptime: 25.0,
            }),
            ancestral: None,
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
