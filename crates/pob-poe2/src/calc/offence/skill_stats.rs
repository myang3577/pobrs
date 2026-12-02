//! Duration, totem duration, armour break, and default warcry outputs of the main skill
//! (`CalcOffence.lua:557` and `1996-2141`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::SERVER_TICK_RATE;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// `calcLib.mod`: `(1 + inc / 100) * more` of the named stats.
fn calc_mod(db: &dyn ModStore, cfg: &EvalConfig, names: &[&str]) -> f64 {
    (1.0 + db.sum(ModType::Inc, names, cfg) / 100.0) * db.more(names, cfg)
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

/// Emits the skill stats that depend only on the skill modifiers.
pub(super) fn record(env: &Env, db: &dyn ModStore, cfg: &EvalConfig, out: &mut CalcOutput) {
    out.set("ArmourBreakPerHit", db.combine(&["ArmourBreakPerHit"], cfg));
    let duration = calc_mod(
        db,
        cfg,
        &["Duration", "PrimaryDuration", "DamagingAilmentDuration"],
    );
    out.set("DurationMod", duration.max(0.0));
    let totem_mod = calc_mod(db, cfg, &["TotemDuration"]).max(0.0);
    let totem_base = db.sum(ModType::Base, &["TotemDuration"], cfg);
    let tick = env.misc("ServerTickRate", SERVER_TICK_RATE);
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
