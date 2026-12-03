//! Totem limit, placement, and modifier outputs of the main skill (`CalcOffence.lua:1918`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

use super::SkillSetup;

/// `calcLib.mod` of one stat: increased and more modifiers as one factor.
fn stat_factor(db: &dyn ModStore, cfg: &EvalConfig, stat: &str) -> f64 {
    let inc = db.sum(ModType::Inc, &[stat], cfg);
    db.more(&[stat], cfg) * (1.0 + inc / 100.0)
}

/// Active totem limit of the skill.
pub(in crate::calc) fn active_limit(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let names = ["ActiveTotemLimit", "ActiveBallistaLimit"];
    match db.override_val(&names, cfg) {
        Some(ModValue::Number(n)) => n,
        _ => db.sum(ModType::Base, &names, cfg),
    }
}

/// Number of summoned totems. The configuration input overrides the totem limit.
pub(in crate::calc) fn summoned(env: &Env, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    env.config
        .number("TotemsSummoned")
        .unwrap_or_else(|| active_limit(db, cfg))
}

/// Number of summoned totems of a totem skill, or `None` for any other skill.
pub(in crate::calc) fn active_count(
    env: &Env,
    setup: &SkillSetup,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<f64> {
    setup
        .skill_flags
        .contains("totem")
        .then(|| summoned(env, db, cfg))
}

/// Sets the `TotemsSummoned` stat of a totem skill, which `per Summoned Totem` mods read.
/// Returns whether the skill is a totem skill.
pub(in crate::calc) fn publish_summoned(
    env: &Env,
    setup: &SkillSetup,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
) -> bool {
    let is_totem = setup.skill_flags.contains("totem");
    if is_totem {
        let summoned = summoned(env, db, cfg);
        db.state.set_stat("TotemsSummoned", summoned);
    }
    is_totem
}

/// Writes the totem outputs of a totem skill.
pub(in crate::calc) fn record(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut CalcOutput,
) {
    let base_time = db.sum(ModType::Base, &["TotemPlacementTime"], cfg);
    let speed = if base_time > 0.0 {
        stat_factor(db, cfg, "TotemPlacementSpeed") / base_time
            * out.number("ActionSpeedMod").unwrap_or(1.0)
    } else {
        0.0
    };
    out.set("TotemPlacementSpeed", speed);
    if speed > 0.0 {
        out.set("TotemPlacementTime", 1.0 / speed);
    }
    out.set("ActiveTotemLimit", active_limit(db, cfg));
    out.set("TotemsSummoned", summoned(env, db, cfg));
    out.set("TotemLifeMod", stat_factor(db, cfg, "TotemLife"));
    for (key, stat) in [
        ("TotemEnergyShield", "TotemEnergyShield"),
        ("TotemBlockChance", "TotemBlockChance"),
        ("TotemArmour", "TotemArmour"),
    ] {
        out.set(key, db.sum(ModType::Base, &[stat], cfg));
    }
    let action_speed = 1.0
        + env
            .db
            .sum(ModType::Inc, &["TotemActionSpeed"], &EvalConfig::default())
            / 100.0;
    out.set("TotemActionSpeed", action_speed);
}

/// Copy of an aura modifier that a totem aura gives to the totem (`CalcPerform.lua:2366-2381`):
/// the defences and resistances of the aura, renamed with the `Totem` prefix.
pub(in crate::calc) fn totem_aura_copy(scaled: &Mod) -> Option<Mod> {
    let is_defence = matches!(scaled.name.as_str(), "EnergyShield" | "Armour" | "Evasion")
        || scaled.name.ends_with("Resist")
        || scaled.name.ends_with("ResistMax");
    is_defence.then(|| {
        let mut copy = scaled.clone();
        copy.name = format!("Totem{}", scaled.name);
        copy
    })
}
