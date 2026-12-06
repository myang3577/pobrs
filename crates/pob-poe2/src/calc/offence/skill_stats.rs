//! Duration, totem duration, armour break, and default warcry outputs of the main skill
//! (`CalcOffence.lua:557` and `1996-2141`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::SERVER_TICK_RATE;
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

fn duration_output(
    db: &dyn ModStore,
    setup: &SkillSetup,
    cfg: &EvalConfig,
    spec: DurationSpec,
    debuff_mult: f64,
    tick: f64,
) -> Option<f64> {
    let base = setup.data.get(spec.base_key).copied().unwrap_or(0.0)
        + db.sum(ModType::Base, &["Duration", spec.stat_name], cfg);
    if base <= 0.0 {
        return None;
    }
    let mine = setup
        .data
        .get("mineDurationAppliesToSkill")
        .copied()
        .unwrap_or(0.0)
        != 0.0;
    let dur_mod = if mine {
        calc_mod(
            db,
            cfg,
            &[
                "Duration",
                spec.stat_name,
                "DamagingAilmentDuration",
                "MineDuration",
            ],
        )
    } else {
        calc_mod(
            db,
            cfg,
            &["Duration", spec.stat_name, "DamagingAilmentDuration"],
        )
    }
    .max(0.0);
    let mut dur = base * dur_mod;
    if setup.data.get(spec.debuff_key).copied().unwrap_or(0.0) != 0.0 {
        dur *= debuff_mult;
    }
    Some((dur * tick).ceil() / tick)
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
    }
    if setup.types.contains("GeneratesRemnants") {
        out.set("RemnantEffectMod", calc_mod(db, cfg, &["RemnantEffect"]));
    }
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
        let crystal_life = db.sum(ModType::Base, &["IceCrystalLifeBase"], cfg)
            * calc_mod(db, cfg, &["IceCrystalLife"]);
        out.set("IceCrystalLife", crystal_life);
    }
    record_effect_mods(db, cfg, setup, out);
    let tick = env.misc("ServerTickRate", SERVER_TICK_RATE);
    let debuff_mult = 1.0
        / calc_mod(&env.enemy_db, cfg, &["BuffExpireFaster"])
            .max(env.misc("BuffExpirationSlowCap", 0.25));
    for spec in [
        DurationSpec {
            out_key: "Duration",
            base_key: "duration",
            stat_name: "PrimaryDuration",
            debuff_key: "debuff",
        },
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
        if let Some(dur) = duration_output(db, setup, cfg, spec, debuff_mult, tick) {
            out.set(spec.out_key, dur);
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
}
