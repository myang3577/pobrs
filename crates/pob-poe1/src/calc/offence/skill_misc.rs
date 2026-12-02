//! Skill outputs without a hit calculation: burst, warcry, impale and totem durations, and the
//! trap and mine limits.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::SERVER_TICK_RATE;
use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;

/// Sets burst, warcry, duration, and limit stats that do not depend on the hit damage.
pub(super) fn calculate(db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    let average = out.stat("AverageDamage");
    out.set("AverageBurstHits", 1.0);
    out.set("AverageBurstDamage", average);
    out.set_flag("ShowBurst", false);
    for name in [
        "AilmentWarcryEffect",
        "OffensiveWarcryEffect",
        "MaxOffensiveWarcryEffect",
        "TheoreticalOffensiveWarcryEffect",
        "TheoreticalMaxOffensiveWarcryEffect",
        "RallyingHitEffect",
        "ReservationDpsMultiplier",
    ] {
        out.set(name, 1.0);
    }
    for name in [
        "GlobalWarcryUptimeRatio",
        "ExertedAttackUptimeRatio",
        "FistOfWarCooldown",
        "ReservationDPS",
    ] {
        out.set(name, 0.0);
    }
    let impale_mod = modifier(db, cfg, &["ImpaleDuration"]).max(0.0);
    out.set("ImpaleDurationMod", impale_mod);
    out.set(
        "ImpaleDuration",
        (8.0 * impale_mod * SERVER_TICK_RATE).ceil() / SERVER_TICK_RATE,
    );
    let totem_mod = modifier(db, cfg, &["TotemDuration"]).max(0.0);
    out.set("TotemDurationMod", totem_mod);
    out.set(
        "TotemDuration",
        (db.sum(ModType::Base, &["TotemDuration"], cfg) * totem_mod * SERVER_TICK_RATE).ceil()
            / SERVER_TICK_RATE,
    );
    for (name, base) in [("ActiveTrapLimit", 15.0), ("ActiveMineLimit", 15.0)] {
        out.set(name, base + db.sum(ModType::Base, &[name], cfg));
    }
}
