//! Duration, totem duration, armour break, and default warcry outputs of the main skill
//! (`CalcOffence.lua:557` and `1996-2141`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};

use crate::calc::breakdown::calcs;
use crate::calc::breakdown::calcs::offence::durations::SkillDurations;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;

/// `calcLib.mod`: `(1 + inc / 100) * more` of the named stats.
fn calc_mod(db: &dyn ModStore, cfg: &EvalConfig, names: &[&str]) -> f64 {
    (1.0 + db.sum(ModType::Inc, names, cfg) / 100.0) * db.more(names, cfg)
}

#[derive(Clone, Copy)]
struct DurationSpec {
    out_key: &'static str,
    base_key: &'static str,
    stat_name: &'static str,
    debuff_key: &'static str,
}

const PRIMARY_DURATION: DurationSpec = DurationSpec {
    out_key: "Duration",
    base_key: "duration",
    stat_name: "PrimaryDuration",
    debuff_key: "debuff",
};

/// The duration of a skill before it rounds up to the server tick. 0 for a skill without one.
fn unrounded_duration(
    env: &Env,
    db: &dyn ModStore,
    setup: &SkillSetup,
    cfg: &EvalConfig,
    spec: DurationSpec,
) -> f64 {
    let base = setup.data.get(spec.base_key).copied().unwrap_or(0.0)
        + db.sum(ModType::Base, &["Duration", spec.stat_name], cfg);
    let is_set = |key: &str| setup.data.get(key).is_some_and(|value| *value != 0.0);
    let mut names = vec!["Duration", spec.stat_name, "DamagingAilmentDuration"];
    if is_set("mineDurationAppliesToSkill") {
        names.push("MineDuration");
    }
    let duration = base * calc_mod(db, cfg, &names).max(0.0);
    if is_set(spec.debuff_key) && env.mode.effective() {
        let expiration = calc_mod(&env.enemy_db, cfg, &["BuffExpireFaster"]);
        duration / expiration.max(env.misc.buff_expiration_slow_cap)
    } else {
        duration
    }
}

/// `calcSkillDuration`: the primary duration of a skill.
pub(in crate::calc) fn primary_duration(
    env: &Env,
    db: &dyn ModStore,
    setup: &SkillSetup,
    cfg: &EvalConfig,
) -> f64 {
    unrounded_duration(env, db, setup, cfg, PRIMARY_DURATION)
}

/// Writes the uptime of a duration in percent of the cooldown (`CalcOffence.lua:2294`).
fn record_uptime(
    db: &dyn ModStore,
    setup: &SkillSetup,
    cfg: &EvalConfig,
    (name, duration): (&str, f64),
    out: &mut CalcOutput,
) {
    let cooldown = out.number("Cooldown").unwrap_or(0.0);
    if cooldown == 0.0 || setup.types.contains("Vaal") {
        return;
    }
    let cycle = if db.flag(&["NoCooldownRecoveryInDuration"], cfg) {
        cooldown + duration
    } else {
        cooldown
    };
    out.set(
        &format!("{name}Uptime"),
        (duration / cycle).min(1.0) * 100.0,
    );
}

/// Minion types that have a `<type>PermanentDuration` flag (`CalcOffence.lua:2009`).
const PERMANENT_MINION_TYPES: [&str; 1] = ["RaisedSkeleton"];

/// Returns `true` when the skill summons a minion that does not expire, so `Duration` is absent.
fn has_permanent_minion(db: &dyn ModStore, setup: &SkillSetup, cfg: &EvalConfig) -> bool {
    setup.types.contains("SummonsMinion")
        && PERMANENT_MINION_TYPES
            .iter()
            .any(|kind| db.flag(&[&format!("{kind}PermanentDuration")], cfg))
}

/// Outputs that have the same value for every skill without warcry effects.
const NEUTRAL_OUTPUTS: [(&str, f64); 12] = [
    ("ImpaleChance", 0.0),
    ("OffensiveWarcryEffect", 1.0),
    ("MaxOffensiveWarcryEffect", 1.0),
    ("TheoreticalOffensiveWarcryEffect", 1.0),
    ("TheoreticalMaxOffensiveWarcryEffect", 1.0),
    ("AilmentWarcryEffect", 1.0),
    ("RallyingHitEffect", 1.0),
    ("GlobalWarcryUptimeRatio", 0.0),
    ("ExertedAttackUptimeRatio", 0.0),
    ("BoostedAttackUptimeRatio", 0.0),
    ("FistOfWarCooldown", 0.0),
    ("AncestralCallCooldown", 0.0),
];

/// Emits the aura and remnant effect modifiers of the skills that have them.
fn record_effect_mods(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    setup: &SkillSetup,
    out: &mut CalcOutput,
) {
    if setup.types.contains("Aura") {
        let affects_self = setup
            .data
            .get("auraCannotAffectSelf")
            .is_none_or(|flag| *flag == 0.0);
        let names: &[&str] = if affects_self {
            &["AuraEffect", "SkillAuraEffectOnSelf"]
        } else {
            &["AuraEffect"]
        };
        out.set(
            "AuraEffectMod",
            calc_mod(db, cfg, names) * calc_mod(db, cfg, &["Magnitude"]),
        );
        if let Some(b) = out.breakdown() {
            // Upstream's breakdown sums the modifiers of all of the names (`CalcOffence.lua:1693`).
            let all: Vec<&str> = names.iter().copied().chain(["Magnitude"]).collect();
            calcs::offence::skill_kinds::modifiers(b, (db, cfg), "AuraEffectMod", &all);
        }
    }
    if setup.types.contains("GeneratesRemnants") {
        out.set("RemnantEffectMod", calc_mod(db, cfg, &["RemnantEffect"]));
        if db.flag(&["RemnantsAffectAllies"], cfg) {
            out.set_flag("RemnantsAffectAllies", true);
        }
    }
}

/// Base revival time of the minions of a skill: `data.misc.CompanionRevivalTimeBase` for a skill
/// that creates a companion, else `data.misc.MinionRevivalTimeBase`.
fn revival_time_base(env: &Env, setup: &SkillSetup) -> f64 {
    if setup.types.contains("CreatesCompanion") {
        env.misc.companion_revival_time_base
    } else {
        env.misc.minion_revival_time_base
    }
}

/// Emits the revival time of the minions of a skill whose minions revive
/// (`CalcOffence.lua:1760-1764`). `default_base` is the [`revival_time_base`] of the skill.
fn record_minion_revival(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    default_base: f64,
    out: &mut CalcOutput,
) {
    if !db.flag(&["RevivingMinion"], cfg) {
        return;
    }
    let base = match db.override_val(&["BaseReviveTime"], cfg) {
        Some(ModValue::Number(seconds)) => seconds,
        _ => default_base,
    };
    let speed = calc_mod(db, cfg, &["MinionRevivalSpeed"]);
    out.set("MinionRevivalSpeed", base / speed);
    if let Some(b) = out.breakdown() {
        calcs::offence::skill_kinds::minion_revival(b, base, speed);
    }
}

/// Emits how many minions one use of a minion skill summons (`CalcOffence.lua:1568-1571`).
fn record_summoned_minions(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    setup: &SkillSetup,
    out: &mut CalcOutput,
) {
    if !env.is_minion && !setup.skill_flags.contains("minion") {
        return;
    }
    let count = db.combine(&["MinionPerCastCount"], cfg).floor();
    out.set(
        "SummonedMinionsPerCast",
        if count == 0.0 { 1.0 } else { count },
    );
}

/// Emits the skill stats that depend only on the skill modifiers.
pub(super) fn record(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    setup: &SkillSetup,
    out: &mut CalcOutput,
) {
    out.set("ArmourBreakPerHit", db.combine(&["ArmourBreakPerHit"], cfg));
    let mine = setup
        .data
        .get("mineDurationAppliesToSkill")
        .copied()
        .unwrap_or(0.0)
        != 0.0;
    let duration_mod = if mine {
        calc_mod(
            db,
            cfg,
            &[
                "Duration",
                "PrimaryDuration",
                "DamagingAilmentDuration",
                "MineDuration",
            ],
        )
    } else {
        calc_mod(
            db,
            cfg,
            &["Duration", "PrimaryDuration", "DamagingAilmentDuration"],
        )
    }
    .max(0.0);
    out.set("DurationMod", duration_mod);
    if setup.types.contains("IceCrystal") {
        let base = db.sum(ModType::Base, &["IceCrystalLifeBase"], cfg);
        let factor = calc_mod(db, cfg, &["IceCrystalLife"]);
        out.set("IceCrystalLife", base * factor);
        if let Some(b) = out.breakdown() {
            calcs::offence::skill_kinds::ice_crystal_life(b, base, factor);
        }
    }
    record_effect_mods(db, cfg, setup, out);
    record_minion_revival(db, cfg, revival_time_base(env, setup), out);
    record_summoned_minions(env, db, cfg, setup, out);
    let tick = env.misc.server_tick_rate;
    for spec in [
        PRIMARY_DURATION,
        DurationSpec {
            out_key: "DurationSecondary",
            base_key: "durationSecondary",
            stat_name: "SecondaryDuration",
            debuff_key: "debuffSecondary",
        },
        DurationSpec {
            out_key: "DurationTertiary",
            base_key: "durationTertiary",
            stat_name: "TertiaryDuration",
            debuff_key: "debuffTertiary",
        },
    ] {
        if spec.out_key == "Duration" && has_permanent_minion(db, setup, cfg) {
            continue;
        }
        let dur = unrounded_duration(env, db, setup, cfg, spec);
        if dur > 0.0 {
            let dur = (dur * tick).ceil() / tick;
            out.set(spec.out_key, dur);
            record_uptime(db, setup, cfg, (spec.out_key, dur), out);
        }
    }
    let totem_mod = calc_mod(db, cfg, &["TotemDuration"]).max(0.0);
    let totem_base = db.sum(ModType::Base, &["TotemDuration"], cfg);
    out.set("TotemDurationMod", totem_mod);
    out.set(
        "TotemDuration",
        (totem_base * totem_mod * tick).ceil() / tick,
    );
    for (name, value) in NEUTRAL_OUTPUTS {
        if out.number(name).is_none() {
            out.set(name, value);
        }
    }
    if let Some(mut b) = out.breakdowns.take() {
        let skill = SkillDurations {
            env,
            db,
            cfg,
            setup,
        };
        calcs::offence::durations::write(&mut b, &skill, out);
        out.breakdowns = Some(b);
    }
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

    use super::record_minion_revival;
    use crate::calc::output::CalcOutput;

    fn revival(mods: &[Mod]) -> Option<f64> {
        let mut db = ModDB::new();
        db.add_list(mods);
        let mut out = CalcOutput::default();
        record_minion_revival(&db, &EvalConfig::default(), 7.5, &mut out);
        out.number("MinionRevivalSpeed")
    }

    #[test]
    fn minion_revival_time_divides_the_base_by_the_revival_speed() {
        let faster = Mod::number("MinionRevivalSpeed", ModType::Inc, 25.0);
        assert_eq!(
            revival(&[Mod::flag("RevivingMinion"), faster.clone()]),
            Some(6.0)
        );
        let own_base = Mod::new("BaseReviveTime", ModType::Override, ModValue::Number(5.0));
        assert_eq!(
            revival(&[Mod::flag("RevivingMinion"), own_base, faster.clone()]),
            Some(4.0)
        );
        assert_eq!(revival(&[faster]), None);

        let slower_more = Mod::number("MinionRevivalSpeed", ModType::More, -50.0);
        assert_eq!(
            revival(&[Mod::flag("RevivingMinion"), slower_more]),
            Some(15.0)
        );
        let zero_speed = Mod::number("MinionRevivalSpeed", ModType::Inc, -100.0);
        assert_eq!(revival(&[Mod::flag("RevivingMinion"), zero_speed]), None);
    }
}
