//! Skill timing and area: `Repeats`, `Cooldown`, `DurationMod`, and `AreaOfEffectMod`.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::SERVER_TICK_RATE;
use super::skill::MainSkill;
use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;

/// Timing values that the cost per second needs.
pub(super) struct Timing {
    pub(super) repeats: f64,
    pub(super) cooldown: Option<f64>,
}

/// `calcAreaMod`: the area modifier in whole percent steps.
fn area_mod(inc: f64, more: f64) -> f64 {
    let base = (inc * 100.0).round();
    let finished = (more.max(0.0) * 100.0).round();
    let percent = base * finished / 100.0;
    let percent = if percent >= 0.0 {
        percent.floor()
    } else {
        percent.ceil()
    };
    percent.max(0.0) / 100.0
}

pub(super) fn calculate(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Timing {
    let repeats = 1.0 + db.sum(ModType::Base, &["RepeatCount"], cfg);
    out.set("Repeats", repeats);
    out.set(
        "DurationMod",
        modifier(db, cfg, &["Duration", "PrimaryDuration"]).max(0.0),
    );
    if skill.has_type("Area") {
        let inc = 1.0 + db.sum(ModType::Inc, &["AreaOfEffect", "AreaOfEffectPrimary"], cfg) / 100.0;
        let more = db.more(&["AreaOfEffect", "AreaOfEffectPrimary"], cfg);
        out.set("AreaOfEffectMod", area_mod(inc, more));
    }
    let added = db.sum(ModType::Base, &["CooldownRecovery"], cfg);
    let base = skill.level.and_then(|l| l.cooldown);
    let cooldown = if base.is_some() || added != 0.0 {
        let overridden = db
            .override_val(&["CooldownRecovery"], cfg)
            .and_then(|v| v.as_number());
        let value = overridden.unwrap_or_else(|| {
            let recovery = modifier(db, cfg, &["CooldownRecovery"]);
            if recovery <= 0.0 {
                // The cooldown never ends. The output drops the infinite stat.
                return f64::INFINITY;
            }
            let raw = (base.unwrap_or(0.0) + added) / recovery;
            (raw * SERVER_TICK_RATE).ceil() / SERVER_TICK_RATE
        });
        out.set("Cooldown", value);
        Some(value)
    } else {
        None
    };
    Timing { repeats, cooldown }
}
