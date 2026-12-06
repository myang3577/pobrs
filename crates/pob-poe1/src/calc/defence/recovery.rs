//! Recovery rates, leech caps, regeneration, energy shield recharge, and recoup (`CalcDefence`).

use pob_core::mod_db::{Mod, ModDB, ModStore, ModTag, ModType, ModValue};

use super::cfg;
use super::pools::DAMAGE_TYPES;
use crate::calc::modlib::{modifier, round, scale_limit_tag, value};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const RESOURCES: [&str; 4] = ["Mana", "Life", "EnergyShield", "Rage"];
const RECOUP_TYPES: [&str; 3] = ["Life", "Mana", "EnergyShield"];
const ES_RECHARGE_BASE: f64 = 2000.0 / 60.0 / 100.0;
const RECHARGE_DELAY: f64 = 2.0;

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

fn misc_const(env: &Env<'_>, name: &str, default: f64) -> f64 {
    env.constants
        .and_then(|c| c.misc_const(name))
        .unwrap_or(default)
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
fn leech_caps(db: &dyn ModStore, out: &mut Poe1CalcOutput) -> f64 {
    let cfg = cfg();
    let mut life_percent = 0.0;
    for (resource, pool) in [
        ("Life", out.stat("Life")),
        ("EnergyShield", out.stat("EnergyShield")),
        ("Mana", out.stat("Mana")),
    ] {
        let instance = value(db, &cfg, &format!("Max{resource}LeechInstance"));
        let percent = value(db, &cfg, &format!("Max{resource}LeechRate"));
        out.set(
            &format!("Max{resource}LeechInstance"),
            pool * instance / 100.0,
        );
        out.set(&format!("Max{resource}LeechRate"), pool * percent / 100.0);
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

/// Returns the regeneration per second, or `0` when the resource does not regenerate.
fn regen_rate(env: &mut Env<'_>, out: &Poe1CalcOutput, index: usize) -> (f64, f64) {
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
    if blocked {
        return (0.0, inc);
    }
    if let Some((base, percent)) = zealot {
        if base > 0.0 {
            add_base(env, "EnergyShieldRegen", base, "Zealot's Oath");
        }
        if percent > 0.0 {
            add_base(env, "EnergyShieldRegenPercent", percent, "Zealot's Oath");
        }
        return (0.0, inc);
    }
    let inc = redirect_regen(env, index, inc);
    let pool = out.stat(resource);
    let (regen, recover_others) = with_enemy(env, |db| {
        let base = base_sum(db, &key) + pool * base_sum(db, &format!("{key}Percent")) / 100.0;
        let regen = base * (1.0 + inc / 100.0) * more(db, &key);
        let others: Vec<_> = if regen == 0.0 {
            Vec::new()
        } else {
            RESOURCES[index + 1..]
                .iter()
                .copied()
                .filter(|other| store_flag(db, &format!("{resource}RegenerationRecovers{other}")))
                .collect()
        };
        (regen, others)
    });
    for other in recover_others {
        add_base(
            env,
            &format!("{other}Recovery"),
            regen,
            "Regeneration Recovers",
        );
    }
    let rate_mod = out
        .stats
        .get(&format!("{resource}RecoveryRateMod"))
        .copied();
    (round(regen * rate_mod.unwrap_or(1.0) * 10.0) / 10.0, inc)
}

fn regeneration_of(env: &mut Env<'_>, out: &mut Poe1CalcOutput, index: usize) {
    let resource = RESOURCES[index];
    let pool = out.stat(resource);
    let rate_mod = out
        .stats
        .get(&format!("{resource}RecoveryRateMod"))
        .copied()
        .unwrap_or(1.0);
    let (regen, inc) = regen_rate(env, out, index);
    out.set(&format!("{resource}Regen"), regen);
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

/// Recharge delay shortened by the `faster` modifier. A modifier of -100% or less never ends the
/// delay, which is infinite and so not set.
fn recharge_delay(env: &Env<'_>, db: &dyn ModStore, constant: &str, faster: &str) -> f64 {
    let speed = 1.0 + inc_sum(db, faster) / 100.0;
    if speed <= 0.0 {
        return f64::INFINITY;
    }
    misc_const(env, constant, RECHARGE_DELAY) / speed
}

fn energy_shield_recharge(env: &Env<'_>, db: &dyn ModStore, out: &mut Poe1CalcOutput) {
    let to_life = store_flag(db, "EnergyShieldRechargeAppliesToLife")
        && !store_flag(db, "CannotRecoverLifeOutsideLeech");
    let to_es = !(store_flag(db, "NoEnergyShieldRecharge")
        || store_flag(db, "CannotGainEnergyShield")
        || to_life);
    out.set_flag("EnergyShieldRechargeAppliesToLife", to_life);
    out.set_flag("EnergyShieldRechargeAppliesToEnergyShield", to_es);
    if !(to_life || to_es) {
        out.set("EnergyShieldRecharge", 0.0);
        return;
    }
    let inc = inc_sum(db, "EnergyShieldRecharge");
    let more = more(db, "EnergyShieldRecharge");
    let base = db
        .override_val(&["EnergyShieldRecharge"], &cfg())
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| misc_const(env, "EnergyShieldRechargeBase", ES_RECHARGE_BASE));
    let (pool, key) = if to_life {
        (out.stat("Life"), "Life")
    } else {
        (out.stat("EnergyShield"), "EnergyShield")
    };
    let recharge = pool * base * (1.0 + inc / 100.0) * more;
    out.set(
        &format!("{key}Recharge"),
        round(recharge * out.stat(&format!("{key}RecoveryRateMod"))),
    );
    let delay = recharge_delay(
        env,
        db,
        "EnergyShieldRechargeDelay",
        "EnergyShieldRechargeFaster",
    );
    out.set("EnergyShieldRechargeDelay", delay);
}

/// Copies recoup from `from` to any target recoup types (`Add<A>RecoupTo<B>Recoup`).
fn transfer_recoup(env: &mut Env<'_>, prefix: &str, from: &str) {
    let transfers: Vec<_> = with_enemy(env, |db| {
        RECOUP_TYPES
            .iter()
            .filter(|&&to| to != from && store_flag(db, &format!("Add{from}RecoupTo{to}Recoup")))
            .map(|&to| {
                (
                    format!("{prefix}{to}Recoup"),
                    base_sum(db, &format!("{prefix}{from}Recoup")),
                )
            })
            .collect()
    });
    for (target, amount) in transfers {
        add_base(env, &target, amount, "Recoup transfer");
    }
}

struct RecoupScale {
    inc: f64,
    more: f64,
}

/// Sets one recoup output and returns the value that counts toward `anyRecoup`.
fn recoup_value(
    env: &mut Env<'_>,
    out: &mut Poe1CalcOutput,
    scale: &RecoupScale,
    prefix: &str,
    kind: &str,
) -> f64 {
    let name = format!("{prefix}{kind}Recoup");
    let (base, cannot_recoup, to_es) = with_enemy(env, |db| {
        (
            base_sum(db, &name),
            kind == "Life" && store_flag(db, "CannotRecoupLife"),
            kind == "Life" && store_flag(db, "EnergyShieldRecoupInsteadOfLife"),
        )
    });
    if cannot_recoup {
        out.set(&name, 0.0);
        return 0.0;
    }
    if to_es {
        out.set(&name, 0.0);
        add_base(
            env,
            &format!("{prefix}EnergyShieldRecoup"),
            base,
            "Life Recoup Conversion",
        );
        return 0.0;
    }
    let value = base * out.stat(&format!("{kind}RecoveryRateMod")) * scale.inc * scale.more;
    out.set(&name, value);
    value
}

fn pseudo_recoup(db: &dyn ModStore, out: &mut Poe1CalcOutput) -> f64 {
    let mut any = 0.0;
    for resource in RECOUP_TYPES {
        if store_flag(db, &format!("No{resource}Regen"))
            || store_flag(db, &format!("CannotGain{resource}"))
        {
            continue;
        }
        let key = format!("PhysicalDamageMitigated{resource}PseudoRecoup");
        let base = base_sum(db, &key);
        if base <= 0.0 {
            continue;
        }
        let mut duration = base_sum(db, &format!("{key}Duration"));
        if duration == 0.0 {
            duration = 4.0;
        }
        out.set(&format!("{key}Duration"), duration);
        let regen = format!("{resource}Regen");
        let amount = base
            * (1.0 + inc_sum(db, &regen) / 100.0)
            * more(db, &regen)
            * out.stat(&format!("{resource}RecoveryRateMod"));
        out.set(&key, amount);
        any += amount;
    }
    any
}

/// Elemental energy shield recoup per absorption charge.
fn add_absorption_recoup(env: &mut Env<'_>) {
    let amount = with_enemy(env, |db| {
        (store_flag(db, "UsePowerCharges")
            && store_flag(db, "PowerChargesConvertToAbsorptionCharges"))
        .then(|| base_sum(db, "PerAbsorptionElementalEnergyShieldRecoup"))
    });
    if let Some(amount) = amount {
        for element in ["Cold", "Fire", "Lightning"] {
            env.db.add_mod(
                Mod::number(
                    &format!("{element}EnergyShieldRecoup"),
                    ModType::Base,
                    amount,
                )
                .with_source("Absorption Charges")
                .with_tag(ModTag::multiplier("AbsorptionCharge")),
            );
        }
    }
}

fn recoup(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let scale = with_enemy(env, |db| RecoupScale {
        inc: 1.0 + inc_sum(db, "RecoupRecoveryAmount") / 100.0,
        more: more(db, "RecoupRecoveryAmount"),
    });
    for kind in RECOUP_TYPES {
        transfer_recoup(env, "", kind);
    }
    let mut any = 0.0;
    for kind in RECOUP_TYPES {
        any += recoup_value(env, out, &scale, "", kind);
    }
    add_absorption_recoup(env);
    for kind in RECOUP_TYPES {
        for damage in DAMAGE_TYPES {
            any += recoup_value(env, out, &scale, damage, kind);
            transfer_recoup(env, damage, kind);
        }
    }
    any += with_enemy(env, |db| pseudo_recoup(db, out));
    out.set("anyRecoup", any);
}

/// Sets recovery rates, leech caps, regeneration, recharge, recoup, and ward recharge delay.
pub(super) fn calculate(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    regeneration_conversions(env);
    missing_unreserved_life(env, out);
    let life_leech_percent = with_enemy(env, |db| {
        recovery_rates(db, out);
        leech_caps(db, out)
    });
    env.db
        .state
        .set_stat("MaxLifeLeechRatePercent", life_leech_percent);
    for index in 0..RESOURCES.len() {
        regeneration_of(env, out, index);
    }
    with_enemy(env, |db| {
        energy_shield_recharge(env, db, out);
        out.set(
            "WardRechargeDelay",
            recharge_delay(env, db, "WardRechargeDelay", "WardRechargeFaster"),
        );
    });
    recoup(env, out);
}
