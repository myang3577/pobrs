//! Leech, on-hit, and on-kill recovery of the main skill (`CalcOffence.lua`, "Calculate leech").

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::weapon::{DAMAGE_TYPES, is_elemental};

/// `data.misc.LeechRateBase`.
const LEECH_RATE_BASE: f64 = 0.02;

/// A leeched resource: output prefix, mod names for the leech, and the `Cannot*` resource name.
struct Resource {
    name: &'static str,
    leech_mod: &'static str,
    cannot: &'static str,
}

const RESOURCES: [Resource; 3] = [
    Resource {
        name: "Life",
        leech_mod: "DamageLifeLeech",
        cannot: "Life",
    },
    Resource {
        name: "EnergyShield",
        leech_mod: "DamageEnergyShieldLeech",
        cannot: "EnergyShield",
    },
    Resource {
        name: "Mana",
        leech_mod: "DamageManaLeech",
        cannot: "Mana",
    },
];

fn flag(db: &dyn ModStore, cfg: &EvalConfig, name: &str) -> bool {
    db.flag(&[name], cfg)
}

/// Leech of one resource for one hit pass, capped per instance.
fn pass_total(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    r: &Resource,
    average: impl Fn(&str) -> f64,
    instance_cap: f64,
) -> f64 {
    if flag(db, cfg, &format!("CannotLeech{}", r.cannot))
        || flag(db, cfg, &format!("CannotGain{}", r.cannot))
    {
        return 0.0;
    }
    let mut total = 0.0;
    for kind in DAMAGE_TYPES {
        let typed = format!("{kind}{}", r.leech_mod);
        let elemental = format!("Elemental{}", r.leech_mod);
        let mut names = vec![r.leech_mod, typed.as_str()];
        if is_elemental(kind) {
            names.push(elemental.as_str());
        }
        if r.name != "EnergyShield" {
            names.push("DamageLeech");
        }
        let percent = db.sum(ModType::Base, &names, cfg);
        if percent > 0.0 {
            total += average(kind) * percent / 100.0;
        }
    }
    total.min(instance_cap)
}

/// Sets the leech, on-hit, and on-kill stats. Needs the hit stats of the main skill in `out`.
pub(super) fn calculate(db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    let crit = out.stat("CritChance") / 100.0;
    let hit_rate = out.stat("HitChance") / 100.0 * out.stat("Speed");
    let mut rates = [0.0; 3];
    for (i, r) in RESOURCES.iter().enumerate() {
        let cap = out.stat(&format!("Max{}LeechInstance", r.name));
        let crit_total = pass_total(db, cfg, r, |k| out.stat(&format!("{k}CritAverage")), cap);
        let hit_total = pass_total(db, cfg, r, |k| out.stat(&format!("{k}HitAverage")), cap);
        let mut leech = crit_total * crit + hit_total * (1.0 - crit);
        let proportion = db
            .sum(ModType::Base, &[&format!("Instant{}Leech", r.name)], cfg)
            .clamp(0.0, 100.0)
            / 100.0;
        let mut instant = 0.0;
        if proportion > 0.0 {
            instant = leech * proportion;
            leech *= 1.0 - proportion;
        }
        let pool = out.stat(r.name);
        let duration = if pool == 0.0 {
            0.0
        } else {
            leech / pool / LEECH_RATE_BASE
        };
        let instances = duration * hit_rate;
        let instance_rate =
            pool * LEECH_RATE_BASE * modifier(db, cfg, &[&format!("{}LeechRate", r.name)]);
        let max_rate = out.stat(&format!("Max{}LeechRate", r.name));
        let recovery = out.stat(&format!("{}RecoveryRateMod", r.name));
        let instant_rate = instant * hit_rate;
        let rate = instant_rate + (instances * instance_rate).min(max_rate) * recovery;
        let per_hit = instant + instance_rate.min(max_rate) * duration * recovery;
        let n = r.name;
        out.set(&format!("{n}Leech"), leech);
        out.set(&format!("{n}LeechInstantProportion"), proportion);
        out.set(&format!("{n}LeechInstant"), instant);
        out.set(&format!("{n}LeechDuration"), duration);
        out.set(&format!("{n}LeechInstances"), instances);
        out.set(&format!("{n}LeechInstantRate"), instant_rate);
        out.set(&format!("{n}LeechInstanceRate"), instance_rate);
        out.set(&format!("{n}LeechRate"), rate);
        out.set(&format!("{n}LeechPerHit"), per_hit);
        rates[i] = rate;
    }
    for (r, rate) in RESOURCES.iter().zip(rates) {
        let n = r.name;
        let cannot = flag(db, cfg, &format!("CannotGain{}", r.cannot))
            || (n == "Life" && flag(db, cfg, "CannotRecoverLifeOutsideLeech"));
        let on_hit = if cannot {
            0.0
        } else {
            db.sum(ModType::Base, &[&format!("{n}OnHit")], cfg)
        };
        let on_kill = if cannot {
            0.0
        } else {
            db.sum(ModType::Base, &[&format!("{n}OnKill")], cfg).floor()
        };
        out.set(&format!("{n}OnHit"), on_hit);
        out.set(&format!("{n}OnHitRate"), on_hit * hit_rate);
        out.set(&format!("{n}OnKill"), on_kill);
        out.set(&format!("{n}LeechGainRate"), rate + on_hit * hit_rate);
    }
}
