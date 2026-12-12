//! Recovery rates, leech caps, regeneration, energy shield recharge, and recoup (`CalcDefence`).

mod recharge;
mod recoup;

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{Mod, ModDB, ModStore, ModType, ModValue};

use self::recharge::{energy_shield_recharge, recharge_delay};
use self::recoup::recoup;
use super::cfg;
use crate::calc::breakdown::calcs::defence::recovery as calcs;
use crate::calc::breakdown::survivability as breakdown;
use crate::calc::modlib::{modifier, round, scale_limit_tag, value};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const RESOURCES: [&str; 4] = ["Mana", "Life", "EnergyShield", "Rage"];

/// Runs `f` against the player store with the enemy linked, so recovery can depend on enemy
/// conditions such as `while a Rare or Unique Enemy is Nearby`.
fn with_enemy<R>(env: &Env<'_>, f: impl FnOnce(&ModDB<'_>) -> R) -> R {
    let mut db = ModDB::with_parent(&env.db);
    db.state.actors.insert("enemy".to_owned(), &env.enemy_db);
    f(&db)
}

fn store_flag(db: &dyn ModStore, name: &str) -> bool {
    db.flag(&[name], &cfg())
}

fn base_sum(db: &dyn ModStore, name: &str) -> f64 {
    db.sum(ModType::Base, &[name], &cfg())
}

fn inc_sum(db: &dyn ModStore, name: &str) -> f64 {
    db.sum(ModType::Inc, &[name], &cfg())
}

fn more(db: &dyn ModStore, name: &str) -> f64 {
    db.more(&[name], &cfg())
}

/// `floor(num, 2)` from upstream `Common.lua`.
fn floor_hundredths(value: f64) -> f64 {
    (value * 100.0).floor() / 100.0
}

fn add_base(env: &mut Env<'_>, name: &str, amount: f64, source: &str) {
    env.db
        .add_mod(Mod::number(name, ModType::Base, amount).with_source(source));
}

/// Sources, targets, and scaling modifiers of `regenerationConversions` in `CalcDefence.lua`.
const REGEN_CONVERSIONS: [(&str, &str, &str); 2] = [
    ("LightRadius", "LifeRegen", "LightRadiusAppliesToLifeRegen"),
    (
        "ManaRegen",
        "EnergyShieldRecharge",
        "ManaRegenAppliesToEnergyShieldRecharge",
    ),
];

/// Adds the increased modifiers of `sources` to `target`, scaled by `multiplier`.
fn add_converted_inc(env: &mut Env<'_>, sources: &[&str], target: &str, multiplier: f64) {
    let converted = with_enemy(env, |db| db.tabulate(Some(ModType::Inc), sources, &cfg()))
        .into_iter()
        .filter_map(|entry| {
            let ModValue::Number(value) = entry.source_mod.value else {
                return None;
            };
            let mut m = entry.source_mod;
            target.clone_into(&mut m.name);
            m.value = ModValue::Number((value * multiplier).floor());
            for tag in &mut m.tags {
                scale_limit_tag(tag, multiplier);
            }
            Some(m)
        })
        .collect::<Vec<_>>();
    for m in converted {
        env.db.add_mod(m);
    }
}

/// Applies the increases of one stat to another stat (light radius to life regeneration, mana
/// regeneration and armour to energy shield recharge).
fn regeneration_conversions(env: &mut Env<'_>) {
    for (source, target, scale) in REGEN_CONVERSIONS {
        let multiplier = with_enemy(env, |db| db.max_val(&[scale], &cfg())).unwrap_or(0.0) / 100.0;
        if multiplier != 0.0 {
            add_converted_inc(env, &[source], target, multiplier);
        }
    }
    let armour_scale = with_enemy(env, |db| {
        store_flag(db, "ArmourAppliesToEnergyShieldRecharge").then(|| {
            db.max_val(&["ImprovedArmourAppliesToEnergyShieldRecharge"], &cfg())
                .unwrap_or(100.0)
        })
    });
    if let Some(armour_scale) = armour_scale {
        let sources = ["Armour", "ArmourAndEvasion", "Defences"];
        add_converted_inc(env, &sources, "EnergyShieldRecharge", armour_scale / 100.0);
    }
}

/// Sets `MissingUnreservedLifePercent`. Only Petrified Blood makes it non-zero without an
/// override.
fn missing_unreserved_life(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let life = out.stat("Life");
    let unreserved = out.stats.get("LifeUnreserved").copied().unwrap_or(life);
    let petrified = env.db.get_condition("AffectedByPetrifiedBlood", &cfg());
    let default = if petrified && unreserved > 0.0 {
        let current = unreserved.min(life * out.stat("LowLifePercentage") / 100.0);
        100.0 * (unreserved - current) / unreserved
    } else {
        0.0
    };
    let missing = env
        .db
        .override_val(&["MissingUnreservedLifePercent"], &cfg())
        .and_then(|v| v.as_number())
        .unwrap_or(default);
    out.set("MissingUnreservedLifePercent", missing);
    env.db
        .state
        .set_stat("MissingUnreservedLifePercent", missing);
}

fn recovery_rates(db: &dyn ModStore, out: &mut Poe1CalcOutput) {
    let eval = cfg();
    let life = if store_flag(db, "CannotRecoverLifeOutsideLeech") {
        1.0
    } else {
        modifier(db, &eval, &["LifeRecoveryRate"])
    };
    out.set("LifeRecoveryRateMod", life);
    for resource in ["Mana", "EnergyShield"] {
        let name = format!("{resource}RecoveryRate");
        out.set(
            &format!("{resource}RecoveryRateMod"),
            modifier(db, &eval, &[&name]),
        );
    }
}

/// Sets leech instance and rate caps and returns `MaxLifeLeechRatePercent`.
fn leech_caps(
    db: &dyn ModStore,
    out: &mut Poe1CalcOutput,
    shared_life_percent: Option<f64>,
) -> f64 {
    let cfg = cfg();
    let mut life_percent = 0.0;
    for (resource, pool) in [
        ("Life", out.stat("Life")),
        ("EnergyShield", out.stat("EnergyShield")),
        ("Mana", out.stat("Mana")),
    ] {
        let instance = value(db, &cfg, &format!("Max{resource}LeechInstance"));
        let own_percent = value(db, &cfg, &format!("Max{resource}LeechRate"));
        let percent = if resource == "Life" {
            shared_life_percent.unwrap_or(own_percent)
        } else {
            own_percent
        };
        out.set(
            &format!("Max{resource}LeechInstance"),
            pool * instance / 100.0,
        );
        out.set(&format!("Max{resource}LeechRate"), pool * percent / 100.0);
        if let Some(b) = out.breakdown() {
            calcs::leech_cap(b, resource, pool, percent);
        }
        if resource == "Life" {
            out.set("MaxLifeLeechRatePercent", percent);
            life_percent = percent;
        }
    }
    life_percent
}

/// Moves regeneration to another resource (Zealot's Oath, Life regeneration to energy shield,
/// legacy chain breakers).
fn redirect_regen(env: &mut Env<'_>, index: usize, inc: f64) -> f64 {
    let resource = RESOURCES[index];
    let (targets, life_to_es) = with_enemy(env, |db| {
        let targets: Vec<_> = if inc == 0.0 {
            Vec::new()
        } else {
            RESOURCES[index + 1..]
                .iter()
                .copied()
                .filter(|other| store_flag(db, &format!("{resource}RegenTo{other}Regen")))
                .collect()
        };
        let to_es = base_sum(db, "LifeRegenAppliesToEnergyShield");
        let conv = (resource == "Life" && to_es > 0.0).then(|| {
            let rate = to_es.min(100.0) / 100.0;
            (
                floor_hundredths(base_sum(db, "LifeRegen") * rate),
                floor_hundredths(base_sum(db, "LifeRegenPercent") * rate),
            )
        });
        (targets, conv)
    });
    let mut remaining_inc = inc;
    for other in targets {
        env.db.add_mod(
            Mod::number(&format!("{other}Regen"), ModType::Inc, remaining_inc)
                .with_source(&format!("{resource} instead applies to {other}")),
        );
        remaining_inc = 0.0;
    }
    if let Some((base, percent)) = life_to_es {
        add_base(env, "EnergyShieldRegen", base, "Life Regen to ES Regen");
        add_base(
            env,
            "EnergyShieldRegenPercent",
            percent,
            "Life Regen to ES Regen",
        );
    }
    remaining_inc
}

/// Regeneration per second, or `0` when the resource does not regenerate, with its base,
/// increased, and more modifiers.
struct RegenParts {
    regen: f64,
    base: f64,
    inc: f64,
    more: f64,
}

fn regen_rate(
    env: &mut Env<'_>,
    out: &Poe1CalcOutput,
    index: usize,
    breakdown: Option<&mut StatBreakdown>,
) -> RegenParts {
    let resource = RESOURCES[index];
    let key = format!("{resource}Regen");
    let (inc, blocked, zealot) = with_enemy(env, |db| {
        let inc = inc_sum(db, &key);
        let blocked = store_flag(db, &format!("No{resource}Regen"))
            || store_flag(db, &format!("CannotGain{resource}"));
        let zealot = (!blocked && resource == "Life" && store_flag(db, "ZealotsOath"))
            .then(|| (base_sum(db, "LifeRegen"), base_sum(db, "LifeRegenPercent")));
        (inc, blocked, zealot)
    });
    let none = |env: &Env<'_>| RegenParts {
        regen: 0.0,
        base: 0.0,
        inc,
        more: with_enemy(env, |db| more(db, &key)),
    };
    if blocked {
        breakdown::capture_no_regen(breakdown, "Regeneration disabled");
        return none(env);
    }
    if let Some((base, percent)) = zealot {
        if base > 0.0 {
            add_base(env, "EnergyShieldRegen", base, "Zealot's Oath");
        }
        if percent > 0.0 {
            add_base(env, "EnergyShieldRegenPercent", percent, "Zealot's Oath");
        }
        breakdown::capture_no_regen(breakdown, "Regeneration redirected to energy shield");
        return none(env);
    }
    let inc = redirect_regen(env, index, inc);
    let pool = out.stat(resource);
    let rate_mod = out
        .stats
        .get(&format!("{resource}RecoveryRateMod"))
        .copied()
        .unwrap_or(1.0);
    let (regen, recover_others, (base, more)) = with_enemy(env, |db| {
        let flat = base_sum(db, &key);
        let percent = base_sum(db, &format!("{key}Percent"));
        let more = more(db, &key);
        if let Some(b) = breakdown {
            breakdown::capture_regen(b, db, (pool, flat, percent, inc, more, rate_mod));
        }
        let base = flat + pool * percent / 100.0;
        let regen = base * (1.0 + inc / 100.0) * more;
        let parts = (base, more);
        let others: Vec<_> = if regen == 0.0 {
            Vec::new()
        } else {
            RESOURCES[index + 1..]
                .iter()
                .copied()
                .filter(|other| store_flag(db, &format!("{resource}RegenerationRecovers{other}")))
                .collect()
        };
        (regen, others, parts)
    });
    for other in recover_others {
        add_base(
            env,
            &format!("{other}Recovery"),
            regen,
            "Regeneration Recovers",
        );
    }
    RegenParts {
        regen: round(regen * rate_mod * 10.0) / 10.0,
        base,
        inc,
        more,
    }
}

fn regeneration_of(
    env: &mut Env<'_>,
    out: &mut Poe1CalcOutput,
    index: usize,
    breakdown: Option<&mut StatBreakdown>,
) {
    let resource = RESOURCES[index];
    let pool = out.stat(resource);
    let rate_mod = out
        .stats
        .get(&format!("{resource}RecoveryRateMod"))
        .copied()
        .unwrap_or(1.0);
    let parts = regen_rate(env, out, index, breakdown);
    let (regen, inc) = (parts.regen, parts.inc);
    out.set(&format!("{resource}Regen"), regen);
    env.db.state.set_stat(&format!("{resource}Regen"), regen);
    out.set(&format!("{resource}RegenInc"), inc);

    let (degen, recovery, unaffected) = with_enemy(env, |db| {
        let degen_key = format!("{resource}Degen");
        let mut base_degen = base_sum(db, &degen_key)
            + pool * base_sum(db, &format!("{resource}DegenPercent")) / 100.0;
        let tincture = base_sum(db, &format!("{resource}DegenPercentTincture"));
        base_degen += (pool * tincture / 100.0).max(tincture);
        let degen = if base_degen > 0.0 {
            base_degen * modifier(db, &cfg(), &[&degen_key])
        } else {
            0.0
        };
        let recovery = base_sum(db, &format!("{resource}Recovery")) * rate_mod;
        (
            degen,
            recovery,
            store_flag(db, &format!("UnaffectedBy{resource}Regen")),
        )
    });
    out.set(&format!("{resource}Degen"), degen);
    out.set(&format!("{resource}Recovery"), recovery);
    let total = if unaffected { 0.0 } else { regen } - degen + recovery;
    out.set(&format!("{resource}RegenRecovery"), total);
    if let Some(b) = out.breakdown() {
        let lines = calcs::Regen {
            name: if resource == "EnergyShield" {
                "Energy Shield"
            } else {
                resource
            },
            base: parts.base,
            inc,
            more: parts.more,
            rate_mod,
            per_second: regen,
            unaffected,
            degen,
            recovery,
            total,
        };
        calcs::regen(b, resource, &lines);
    }
    if total > 0.0 {
        env.db.add_mod(
            Mod::flag(&format!("Condition:CanGain{resource}"))
                .with_source(&format!("{resource}Regen")),
        );
    }
    let percent = if pool > 0.0 {
        round(total / pool * 100.0 * 10.0) / 10.0
    } else {
        0.0
    };
    out.set(&format!("{resource}RegenPercent"), percent);
}

/// Sets recovery rates, leech caps, regeneration, recharge, recoup, and ward recharge delay.
pub(super) fn calculate(
    env: &mut Env<'_>,
    out: &mut Poe1CalcOutput,
    mut breakdown: Option<&mut StatBreakdown>,
) {
    regeneration_conversions(env);
    missing_unreserved_life(env, out);
    let life_leech_percent = with_enemy(env, |db| {
        recovery_rates(db, out);
        let shared_life_percent = env
            .party_member
            .stat("MaxLifeLeechRatePercent")
            .filter(|_| db.flag(&["MaximumLifeLeechIsEqualToPartyMember"], &cfg()));
        leech_caps(db, out, shared_life_percent)
    });
    env.db
        .state
        .set_stat("MaxLifeLeechRatePercent", life_leech_percent);
    for (index, resource) in RESOURCES.into_iter().enumerate() {
        let b = breakdown
            .as_deref_mut()
            .filter(|b| b.stat_key.strip_suffix("Regen") == Some(resource));
        regeneration_of(env, out, index, b);
    }
    with_enemy(env, |db| {
        energy_shield_recharge(
            env,
            db,
            out,
            breakdown.filter(|b| b.stat_key.ends_with("Recharge")),
        );
        let base = env.constants.misc.ward_recharge_delay;
        let delay = recharge_delay(db, base, "WardRechargeFaster");
        out.set("WardRechargeDelay", delay);
        if let Some(b) = out.breakdown() {
            let faster = inc_sum(db, "WardRechargeFaster");
            calcs::recharge_delay(b, "WardRechargeDelay", (base, faster, delay));
        }
    });
    recoup(env, out);
}
