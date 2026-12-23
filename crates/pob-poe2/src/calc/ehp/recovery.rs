//! Recovery, regeneration, degeneration, recharge, and recoup (`CalcDefence.lua`).

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};

use super::{TYPE_NAMES, cfg, modifier, number};
use crate::calc::breakdown::calcs::defense::recovery as breakdown;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// Resources with a regeneration block, in upstream order.
const RESOURCES: [&str; 5] = ["Mana", "Life", "EnergyShield", "Rage", "Ward"];
/// Resources that can have recoup, in upstream order.
const RECOUP_TYPES: [&str; 3] = ["Life", "Mana", "EnergyShield"];

/// Rounds half away from zero to `places` decimals (`round(value, places)`).
fn round_to(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

/// What the regeneration of a resource gives to the resources after it.
#[derive(Default)]
struct RegenCarry {
    /// Energy shield recovery per second from the life regeneration of Zealot's Oath.
    zealot_es_overflow: f64,
    /// Recovery per second of each resource that regeneration of other resources recovers.
    recovery: BTreeMap<&'static str, f64>,
}

impl RegenCarry {
    /// Adds the regeneration of `resource` to the later resources that it also recovers.
    fn recover_others(&mut self, env: &Env, resource: &str, regen: f64) {
        let later = RESOURCES
            .iter()
            .skip_while(|name| **name != resource)
            .skip(1);
        for other in later {
            if env
                .db
                .flag(&[&format!("{resource}RegenerationRecovers{other}")], &cfg())
            {
                *self.recovery.entry(other).or_default() += regen;
            }
        }
    }
}

/// Sets the recovery stats of the player.
pub(in crate::calc) fn calculate(env: &mut Env, out: &mut CalcOutput) {
    recovery_cap(env, out);
    recovery_rates(env, out);
    let mut carry = RegenCarry::default();
    for resource in RESOURCES {
        regeneration(env, out, resource, &mut carry);
        // The regeneration of a later resource can depend on it.
        let name = format!("{resource}Regen");
        env.db.state.set_stat(&name, number(out, &name));
    }
    recharge(env, out);
    recoup(env, out);
}

/// `EnergyShieldRecoveryCap`: the part of energy shield that recovery can fill.
fn recovery_cap(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
    let energy_shield = number(out, "EnergyShield");
    let armor_cap = env.db.flag(&["ArmourESRecoveryCap"], &c);
    let evasion_cap = env.db.flag(&["EvasionESRecoveryCap"], &c);
    let armor = number(out, "Armour");
    let evasion = number(out, "Evasion");
    let low = env.config.flag("conditionLowEnergyShield") == Some(true);
    let capping = (armor_cap && armor < energy_shield) || (evasion_cap && evasion < energy_shield);
    let cap = if capping || low {
        out.set_flag("CappingES", true);
        let mut cap = match (armor_cap, evasion_cap) {
            (true, true) => armor.min(evasion),
            (true, false) => armor,
            (false, true) => evasion,
            (false, false) => energy_shield,
        };
        if low {
            cap = cap.min(energy_shield * env.game_constants.low_pool_threshold());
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

/// Regeneration, degeneration, and total recovery per second of one resource.
fn regeneration(env: &Env, out: &mut CalcOutput, resource: &str, carry: &mut RegenCarry) {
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
    let mut regen_base = 0.0;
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
        regen_base = env.db.sum(ModType::Base, &[&regen_name], &c)
            + pool
                * env
                    .db
                    .sum(ModType::Base, &[&format!("{resource}RegenPercent")], &c)
                / 100.0;
        let regen = regen_base * (1.0 + inc / 100.0) * more;
        carry.recover_others(env, resource, regen);
        let rate = round_to(regen, 1);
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
    let recovered = carry.recovery.get(resource).copied().unwrap_or(0.0);
    let recovery = (env
        .db
        .sum(ModType::Base, &[&format!("{resource}Recovery")], &c)
        + recovered)
        * rate_mod;
    out.set(&format!("{resource}Recovery"), recovery);
    let mut overflow = env
        .db
        .sum(ModType::Base, &[&format!("Overflow{resource}Recovery")], &c);
    if resource == "EnergyShield" {
        overflow += carry.zealot_es_overflow;
    }
    let unaffected = env.db.flag(&[&format!("UnaffectedBy{resource}Regen")], &c);
    let mut total = if unaffected { 0.0 } else { regen_rate } - degen + recovery + overflow;
    if resource == "Life" && env.db.flag(&["ZealotsOath"], &c) && total > 0.0 {
        carry.zealot_es_overflow = total - recovery;
        total = 0.0;
    }
    out.set(&format!("{resource}RegenRecovery"), total);
    if let Some(b) = out.breakdown() {
        let regen = breakdown::Regen {
            base: regen_base,
            inc,
            more,
            rate: regen_rate,
            unaffected,
            degen,
            recovery,
            overflow,
            total,
            zealots_oath: env.db.flag(&["ZealotsOath"], &c),
        };
        breakdown::regen(b, resource, &regen);
    }
    let percent = if pool > 0.0 {
        round_to(total / pool * 100.0, 1)
    } else {
        0.0
    };
    out.set(&format!("{resource}RegenPercent"), percent);
}

/// Energy shield recharge and life recharge.
fn recharge(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
    let to_life = env.db.flag(&["EnergyShieldRechargeAppliesToLife"], &c)
        && !env.db.flag(&["CannotRecoverLifeOutsideLeech"], &c);
    let to_energy_shield = !env
        .db
        .flag(&["NoEnergyShieldRecharge", "CannotGainEnergyShield"], &c);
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
    let per_second =
        env.misc.energy_shield_recharge_base * modifier(env, &["EnergyShieldRecharge"]);
    for (pool, applies) in [("Life", to_life), ("EnergyShield", to_energy_shield)] {
        if applies {
            let rate = number(out, &format!("{pool}RecoveryRateMod"));
            let value = round_to(number(out, pool) * per_second * rate, 1);
            out.set(&format!("{pool}Recharge"), value);
            recharge_breakdown(env, out, pool, value);
        }
    }
    let faster_base = env
        .db
        .sum(ModType::Base, &["EnergyShieldRechargeFaster"], &c);
    let base = match env.db.override_val(&["EnergyShieldRechargeBase"], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env.game_constants.energy_shield_recharge_delay() + faster_base,
    };
    let faster_inc = env
        .db
        .sum(ModType::Inc, &["EnergyShieldRechargeFaster"], &c);
    let denom = 1.0 + faster_inc / 100.0;
    if denom > 0.0 {
        out.set("EnergyShieldRechargeDelay", base / denom);
        if let Some(b) = out.breakdown() {
            breakdown::recharge_delay(b, base, denom, base / denom);
        }
    }
}

/// Records the breakdown of the recharge of `pool`.
fn recharge_breakdown(env: &Env, out: &mut CalcOutput, pool: &str, total: f64) {
    let c = cfg();
    let recharge = breakdown::Recharge {
        pool: number(out, pool),
        base_rate: env.misc.energy_shield_recharge_base,
        inc: env.db.sum(ModType::Inc, &["EnergyShieldRecharge"], &c),
        more: env.db.more(&["EnergyShieldRecharge"], &c),
        recovery_rate: number(out, &format!("{pool}RecoveryRateMod")),
        total,
    };
    if let Some(b) = out.breakdown() {
        breakdown::recharge(b, &format!("{pool}Recharge"), &recharge);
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
        let rate_mod = number(out, &format!("{kind}RecoveryRateMod"));
        let value = base * rate_mod;
        out.set(&format!("{damage}{kind}Recoup"), value);
        if let Some(b) = out.breakdown() {
            let four = [format!("4Second{kind}Recoup"), "4SecondRecoup".to_owned()];
            let seconds = if env.db.flag(&four.each_ref().map(String::as_str), &c) {
                4.0
            } else {
                8.0
            };
            let name = format!("{damage}{kind}Recoup");
            breakdown::recoup(b, name, (base, rate_mod, value), seconds);
        }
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

/// Recoup of physical damage that armor prevented (`PhysicalDamageMitigated<res>PseudoRecoup`).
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
    let rate_mod = number(out, &format!("{resource}RecoveryRateMod"));
    let value = base * modifier(env, &names) * rate_mod;
    out.set(&name, value);
    if let Some(b) = out.breakdown() {
        let regen_mod = (
            env.db.sum(ModType::Inc, &names, &c),
            env.db.more(&names, &c),
        );
        breakdown::pseudo_recoup(b, resource, (base, regen_mod, rate_mod), (value, duration));
    }
    out.set("anyRecoup", number(out, "anyRecoup") + value);
}
