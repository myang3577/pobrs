//! Recovery, regeneration, degeneration, leech caps, recharge, and recoup (`CalcDefence.lua`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};

use super::{TYPE_NAMES, cfg, modifier, number};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// Energy shield recharge per second, as a fraction of the maximum
/// (`data.misc.EnergyShieldRechargeBase`).
pub(in crate::calc) const ES_RECHARGE_BASE: f64 = 0.125;
/// Resources with a regeneration block, in upstream order.
const RESOURCES: [&str; 5] = ["Mana", "Life", "EnergyShield", "Rage", "Ward"];
/// Resources that can have recoup, in upstream order.
const RECOUP_TYPES: [&str; 3] = ["Life", "Mana", "EnergyShield"];

/// Rounds half away from zero to `places` decimals (`round(value, places)`).
fn round_to(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

/// Sets the recovery stats of the player.
pub(in crate::calc) fn calculate(env: &Env, out: &mut CalcOutput) {
    recovery_cap(env, out);
    recovery_rates(env, out);
    leech_caps(env, out);
    let mut zealot_es_overflow = 0.0;
    for resource in RESOURCES {
        regeneration(env, out, resource, &mut zealot_es_overflow);
    }
    recharge(env, out);
    recoup(env, out);
}

/// `EnergyShieldRecoveryCap`: the part of energy shield that recovery can fill.
fn recovery_cap(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
    let energy_shield = number(out, "EnergyShield");
    let armour_cap = env.db.flag(&["ArmourESRecoveryCap"], &c);
    let evasion_cap = env.db.flag(&["EvasionESRecoveryCap"], &c);
    let armour = number(out, "Armour");
    let evasion = number(out, "Evasion");
    let low = env.config.flag("conditionLowEnergyShield") == Some(true);
    let capping =
        (armour_cap && armour < energy_shield) || (evasion_cap && evasion < energy_shield);
    let cap = if capping || low {
        let mut cap = match (armour_cap, evasion_cap) {
            (true, true) => armour.min(evasion),
            (true, false) => armour,
            (false, true) => evasion,
            (false, false) => energy_shield,
        };
        if low {
            cap = cap.min(energy_shield * env.misc("LowPoolThreshold", 0.35));
        }
        cap
    } else {
        energy_shield
    };
    out.set("EnergyShieldRecoveryCap", cap);
}

fn recovery_rates(env: &Env, out: &mut CalcOutput) {
    let life_outside_leech = env.db.flag(&["CannotRecoverLifeOutsideLeech"], &cfg());
    out.set(
        "LifeRecoveryRateMod",
        if life_outside_leech {
            1.0
        } else {
            modifier(env, &["LifeRecoveryRate"])
        },
    );
    out.set("ManaRecoveryRateMod", modifier(env, &["ManaRecoveryRate"]));
    out.set(
        "EnergyShieldRecoveryRateMod",
        modifier(env, &["EnergyShieldRecoveryRate"]),
    );
}

/// `calcLib.val`: the base, increased and more value of a stat, or its override.
fn val(env: &Env, name: &str) -> f64 {
    env.db.combine(&[name], &cfg())
}

/// Maximum leech per instance and per second.
fn leech_caps(env: &Env, out: &mut CalcOutput) {
    let life = number(out, "Life");
    let mana = number(out, "Mana");
    let energy_shield = number(out, "EnergyShield");
    out.set(
        "MaxLifeLeechInstance",
        life * val(env, "MaxLifeLeechInstance") / 100.0,
    );
    let life_rate = val(env, "MaxLifeLeechRate");
    out.set("MaxLifeLeechRatePercent", life_rate);
    out.set("MaxLifeLeechRate", life * life_rate / 100.0);
    out.set(
        "MaxManaLeechInstance",
        mana * val(env, "MaxManaLeechInstance") / 100.0,
    );
    out.set(
        "MaxManaLeechRate",
        mana * val(env, "MaxManaLeechRate") / 100.0,
    );
    out.set(
        "MaxEnergyShieldLeechInstance",
        energy_shield * val(env, "MaxEnergyShieldLeechInstance") / 100.0,
    );
    out.set(
        "MaxEnergyShieldLeechRate",
        energy_shield * val(env, "MaxEnergyShieldLeechRate") / 100.0,
    );
}

/// Regeneration, degeneration, and total recovery per second of one resource.
fn regeneration(env: &Env, out: &mut CalcOutput, resource: &str, zealot_es_overflow: &mut f64) {
    let c = cfg();
    let pool = if resource == "Ward" && out.number("Ward").is_none() {
        0.0
    } else {
        number(out, resource)
    };
    let regen_name = format!("{resource}Regen");
    let rate_names = [regen_name.as_str(), &format!("{resource}RecoveryRate")];
    let inc = env.db.sum(ModType::Inc, &rate_names, &c);
    let more = env.db.more(&rate_names, &c);
    let regen_rate = if env.db.flag(
        &[
            &format!("No{resource}Regen"),
            &format!("CannotGain{resource}"),
        ],
        &c,
    ) {
        out.set(&regen_name, 0.0);
        0.0
    } else {
        let base = env.db.sum(ModType::Base, &[&regen_name], &c)
            + pool
                * env
                    .db
                    .sum(ModType::Base, &[&format!("{resource}RegenPercent")], &c)
                / 100.0;
        let rate = round_to(base * (1.0 + inc / 100.0) * more, 1);
        out.set(&regen_name, rate);
        rate
    };
    out.set(&format!("{resource}RegenInc"), inc);
    let degen_name = format!("{resource}Degen");
    let base_degen = env.db.sum(ModType::Base, &[&degen_name], &c)
        + pool
            * env
                .db
                .sum(ModType::Base, &[&format!("{resource}DegenPercent")], &c)
            / 100.0;
    let degen = if base_degen > 0.0 {
        base_degen * modifier(env, &[&degen_name])
    } else {
        0.0
    };
    out.set(&degen_name, degen);
    let rate_mod = out
        .number(&format!("{resource}RecoveryRateMod"))
        .unwrap_or(1.0);
    let recovery = env
        .db
        .sum(ModType::Base, &[&format!("{resource}Recovery")], &c)
        * rate_mod;
    out.set(&format!("{resource}Recovery"), recovery);
    let mut overflow = env
        .db
        .sum(ModType::Base, &[&format!("Overflow{resource}Recovery")], &c);
    if resource == "EnergyShield" {
        overflow += *zealot_es_overflow;
    }
    let unaffected = env.db.flag(&[&format!("UnaffectedBy{resource}Regen")], &c);
    let mut total = if unaffected { 0.0 } else { regen_rate } - degen + recovery + overflow;
    if resource == "Life" && env.db.flag(&["ZealotsOath"], &c) && total > 0.0 {
        *zealot_es_overflow = total - recovery;
        total = 0.0;
    }
    out.set(&format!("{resource}RegenRecovery"), total);
    let percent = if pool > 0.0 {
        round_to(total / pool * 100.0, 1)
    } else {
        0.0
    };
    out.set(&format!("{resource}RegenPercent"), percent);
}

/// Energy shield recharge, or life recharge when life takes its place.
fn recharge(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
    let to_life = env.db.flag(&["EnergyShieldRechargeAppliesToLife"], &c)
        && !env.db.flag(&["CannotRecoverLifeOutsideLeech"], &c);
    let to_energy_shield = !(to_life
        || env
            .db
            .flag(&["NoEnergyShieldRecharge", "CannotGainEnergyShield"], &c));
    // Upstream leaves the life flag unset (`nil`) when it is false.
    if to_life {
        out.set_flag("EnergyShieldRechargeAppliesToLife", true);
    }
    out.set_flag(
        "EnergyShieldRechargeAppliesToEnergyShield",
        to_energy_shield,
    );
    if !(to_life || to_energy_shield) {
        out.set("EnergyShieldRecharge", 0.0);
        return;
    }
    let per_second = env.misc("EnergyShieldRechargeBase", ES_RECHARGE_BASE)
        * modifier(env, &["EnergyShieldRecharge"]);
    if to_life {
        let rate = number(out, "LifeRecoveryRateMod");
        out.set(
            "LifeRecharge",
            round_to(number(out, "Life") * per_second * rate, 1),
        );
    } else {
        let rate = number(out, "EnergyShieldRecoveryRateMod");
        out.set(
            "EnergyShieldRecharge",
            round_to(number(out, "EnergyShield") * per_second * rate, 1),
        );
    }
    let faster_base = env
        .db
        .sum(ModType::Base, &["EnergyShieldRechargeFaster"], &c);
    let base = match env.db.override_val(&["EnergyShieldRechargeBase"], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env.misc("EnergyShieldRechargeDelay", 4.0) + faster_base,
    };
    let faster_inc = env
        .db
        .sum(ModType::Inc, &["EnergyShieldRechargeFaster"], &c);
    let denom = 1.0 + faster_inc / 100.0;
    if denom > 0.0 {
        out.set("EnergyShieldRechargeDelay", base / denom);
    }
}

/// Recoup of every resource, in total and per damage type.
fn recoup(env: &Env, out: &mut CalcOutput) {
    let c: EvalConfig = cfg();
    let mut any = 0.0;
    let mut apply_recoup = |kind: &str, damage: &str, add_to_es: &mut f64| {
        let mut base = env
            .db
            .sum(ModType::Base, &[&format!("{damage}{kind}Recoup")], &c);
        if kind == "EnergyShield" {
            base += *add_to_es;
        } else if env
            .db
            .flag(&[&format!("Add{kind}RecoupToEnergyShieldRecoup")], &c)
        {
            *add_to_es += base;
        }
        let value = base * number(out, &format!("{kind}RecoveryRateMod"));
        out.set(&format!("{damage}{kind}Recoup"), value);
        any += value;
    };
    let mut base_es_extra = 0.0;
    for kind in RECOUP_TYPES {
        apply_recoup(kind, "", &mut base_es_extra);
    }
    for damage in TYPE_NAMES {
        let mut dmg_es_extra = 0.0;
        for kind in RECOUP_TYPES {
            apply_recoup(kind, damage, &mut dmg_es_extra);
        }
    }
    out.set("anyRecoup", any);
    for resource in RECOUP_TYPES {
        pseudo_recoup(env, out, resource);
    }
}

/// Recoup of physical damage that armour prevented (`PhysicalDamageMitigated<res>PseudoRecoup`).
fn pseudo_recoup(env: &Env, out: &mut CalcOutput, resource: &str) {
    let c = cfg();
    if env.db.flag(
        &[
            &format!("No{resource}Regen"),
            &format!("CannotGain{resource}"),
        ],
        &c,
    ) {
        return;
    }
    let name = format!("PhysicalDamageMitigated{resource}PseudoRecoup");
    let base = env.db.sum(ModType::Base, &[&name], &c);
    if base <= 0.0 {
        return;
    }
    let mut duration = env.db.sum(ModType::Base, &[&format!("{name}Duration")], &c);
    if duration == 0.0 {
        duration = 4.0;
    }
    out.set(&format!("{name}Duration"), duration);
    let regen = [format!("{resource}Regen")];
    let names: Vec<&str> = regen.iter().map(String::as_str).collect();
    let value = base * modifier(env, &names) * number(out, &format!("{resource}RecoveryRateMod"));
    out.set(&name, value);
    out.set("anyRecoup", number(out, "anyRecoup") + value);
}
