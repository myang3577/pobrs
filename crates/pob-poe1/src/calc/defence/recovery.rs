//! Recovery rates, leech caps, regeneration, energy shield recharge, and recoup (`CalcDefence`).

use pob_core::mod_db::{Mod, ModDB, ModStore, ModTag, ModType, ModValue};

use super::pools::DAMAGE_TYPES;
use super::{cfg, flag};
use crate::calc::modlib::{modifier, round, value};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const RESOURCES: [&str; 4] = ["Mana", "Life", "EnergyShield", "Rage"];
const RECOUP_TYPES: [&str; 3] = ["Life", "Mana", "EnergyShield"];
const ES_RECHARGE_BASE: f64 = 2000.0 / 60.0 / 100.0;
const RECHARGE_DELAY: f64 = 2.0;

/// The player store with the enemy linked, so recovery can depend on the enemy, such as
/// `while a Rare or Unique Enemy is Nearby`.
fn player_with_enemy<'e>(env: &'e Env<'_>) -> ModDB<'e> {
    let mut db = ModDB::with_parent(&env.db);
    db.state.actors.insert("enemy".to_owned(), &env.enemy_db);
    db
}

fn base_sum(env: &Env<'_>, name: &str) -> f64 {
    player_with_enemy(env).sum(ModType::Base, &[name], &cfg())
}

fn inc_sum(env: &Env<'_>, name: &str) -> f64 {
    player_with_enemy(env).sum(ModType::Inc, &[name], &cfg())
}

fn more(env: &Env<'_>, name: &str) -> f64 {
    player_with_enemy(env).more(&[name], &cfg())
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

fn scale_limit_tag(tag: &mut ModTag, multiplier: f64) {
    let (limit, limit_total) = match tag {
        ModTag::Multiplier(t) => (&mut t.limit, t.limit_total),
        ModTag::PerStat(t) => (&mut t.limit, t.limit_total),
        ModTag::PercentStat(t) => (&mut t.limit, t.limit_total),
        _ => return,
    };
    if limit_total && let Some(cap) = limit {
        *cap *= multiplier;
    }
}

/// Adds the increased modifiers of `sources` to `target`, scaled by `multiplier`.
fn add_converted_inc(env: &mut Env<'_>, sources: &[&str], target: &str, multiplier: f64) {
    let converted: Vec<Mod> = env
        .db
        .tabulate(Some(ModType::Inc), sources, &cfg())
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
        .collect();
    for m in converted {
        env.db.add_mod(m);
    }
}

/// Applies the increases of one stat to another stat (light radius to life regeneration, mana
/// regeneration and armour to energy shield recharge).
fn regeneration_conversions(env: &mut Env<'_>) {
    for (source, target, scale) in REGEN_CONVERSIONS {
        let multiplier = env.db.max_val(&[scale], &cfg()).unwrap_or(0.0) / 100.0;
        if multiplier != 0.0 {
            add_converted_inc(env, &[source], target, multiplier);
        }
    }
    if flag(env, "ArmourAppliesToEnergyShieldRecharge") {
        let multiplier = env
            .db
            .max_val(&["ImprovedArmourAppliesToEnergyShieldRecharge"], &cfg())
            .unwrap_or(100.0)
            / 100.0;
        let sources = ["Armour", "ArmourAndEvasion", "Defences"];
        add_converted_inc(env, &sources, "EnergyShieldRecharge", multiplier);
    }
}

/// Sets `MissingUnreservedLifePercent`. Only Petrified Blood makes it non-zero without an
/// override.
fn missing_unreserved_life(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let life = out.stat("Life");
    let unreserved = out.stats.get("LifeUnreserved").copied().unwrap_or(life);
    let petrified = env
        .db
        .state
        .conditions
        .get("AffectedByPetrifiedBlood")
        .copied()
        .unwrap_or(false);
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

fn recovery_rates(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let life = if flag(env, "CannotRecoverLifeOutsideLeech") {
        1.0
    } else {
        modifier(&env.db, &cfg(), &["LifeRecoveryRate"])
    };
    out.set("LifeRecoveryRateMod", life);
    for resource in ["Mana", "EnergyShield"] {
        let name = format!("{resource}RecoveryRate");
        out.set(
            &format!("{resource}RecoveryRateMod"),
            modifier(&env.db, &cfg(), &[&name]),
        );
    }
}

fn leech_caps(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    for (resource, pool) in [
        ("Life", out.stat("Life")),
        ("EnergyShield", out.stat("EnergyShield")),
        ("Mana", out.stat("Mana")),
    ] {
        let instance = value(&env.db, &cfg, &format!("Max{resource}LeechInstance"));
        let percent = value(&env.db, &cfg, &format!("Max{resource}LeechRate"));
        out.set(
            &format!("Max{resource}LeechInstance"),
            pool * instance / 100.0,
        );
        out.set(&format!("Max{resource}LeechRate"), pool * percent / 100.0);
        if resource == "Life" {
            out.set("MaxLifeLeechRatePercent", percent);
            env.db.state.set_stat("MaxLifeLeechRatePercent", percent);
        }
    }
}

/// Moves regeneration to another resource (Zealot's Oath, Life regeneration to energy shield,
/// legacy chain breakers).
fn redirect_regen(env: &mut Env<'_>, index: usize, inc: f64) -> f64 {
    let resource = RESOURCES[index];
    let mut inc = inc;
    if inc != 0.0 {
        for other in &RESOURCES[index + 1..] {
            if flag(env, &format!("{resource}RegenTo{other}Regen")) {
                env.db.add_mod(
                    Mod::number(&format!("{other}Regen"), ModType::Inc, inc)
                        .with_source(&format!("{resource} instead applies to {other}")),
                );
                inc = 0.0;
            }
        }
    }
    let to_es = base_sum(env, "LifeRegenAppliesToEnergyShield");
    if resource == "Life" && to_es > 0.0 {
        let conversion = to_es.min(100.0) / 100.0;
        let base = floor_hundredths(base_sum(env, "LifeRegen") * conversion);
        let percent = floor_hundredths(base_sum(env, "LifeRegenPercent") * conversion);
        add_base(env, "EnergyShieldRegen", base, "Life Regen to ES Regen");
        add_base(
            env,
            "EnergyShieldRegenPercent",
            percent,
            "Life Regen to ES Regen",
        );
    }
    inc
}

/// Returns the regeneration per second, or `0` when the resource does not regenerate.
fn regen_rate(env: &mut Env<'_>, out: &Poe1CalcOutput, index: usize) -> (f64, f64) {
    let resource = RESOURCES[index];
    let inc = inc_sum(env, &format!("{resource}Regen"));
    if flag(env, &format!("No{resource}Regen")) || flag(env, &format!("CannotGain{resource}")) {
        return (0.0, inc);
    }
    if resource == "Life" && flag(env, "ZealotsOath") {
        let base = base_sum(env, "LifeRegen");
        if base > 0.0 {
            add_base(env, "EnergyShieldRegen", base, "Zealot's Oath");
        }
        let percent = base_sum(env, "LifeRegenPercent");
        if percent > 0.0 {
            add_base(env, "EnergyShieldRegenPercent", percent, "Zealot's Oath");
        }
        return (0.0, inc);
    }
    let inc = redirect_regen(env, index, inc);
    let key = format!("{resource}Regen");
    let pool = out.stat(resource);
    let base = base_sum(env, &key) + pool * base_sum(env, &format!("{key}Percent")) / 100.0;
    let regen = base * (1.0 + inc / 100.0) * more(env, &key);
    if regen != 0.0 {
        for other in &RESOURCES[index + 1..] {
            if flag(env, &format!("{resource}RegenerationRecovers{other}")) {
                add_base(
                    env,
                    &format!("{other}Recovery"),
                    regen,
                    "Regeneration Recovers",
                );
            }
        }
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

    let mut base_degen = base_sum(env, &format!("{resource}Degen"))
        + pool * base_sum(env, &format!("{resource}DegenPercent")) / 100.0;
    let tincture = base_sum(env, &format!("{resource}DegenPercentTincture"));
    base_degen += (pool * tincture / 100.0).max(tincture);
    let degen = if base_degen > 0.0 {
        base_degen * modifier(&env.db, &cfg(), &[&format!("{resource}Degen")])
    } else {
        0.0
    };
    out.set(&format!("{resource}Degen"), degen);
    let recovery = base_sum(env, &format!("{resource}Recovery")) * rate_mod;
    out.set(&format!("{resource}Recovery"), recovery);
    let unaffected = flag(env, &format!("UnaffectedBy{resource}Regen"));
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
fn recharge_delay(env: &Env<'_>, constant: &str, faster: &str) -> f64 {
    let speed = 1.0 + inc_sum(env, faster) / 100.0;
    if speed <= 0.0 {
        return f64::INFINITY;
    }
    misc_const(env, constant, RECHARGE_DELAY) / speed
}

fn energy_shield_recharge(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let to_life = flag(env, "EnergyShieldRechargeAppliesToLife")
        && !flag(env, "CannotRecoverLifeOutsideLeech");
    let to_es =
        !(flag(env, "NoEnergyShieldRecharge") || flag(env, "CannotGainEnergyShield") || to_life);
    out.set_flag("EnergyShieldRechargeAppliesToLife", to_life);
    out.set_flag("EnergyShieldRechargeAppliesToEnergyShield", to_es);
    if !(to_life || to_es) {
        out.set("EnergyShieldRecharge", 0.0);
        return;
    }
    let inc = inc_sum(env, "EnergyShieldRecharge");
    let more = more(env, "EnergyShieldRecharge");
    let base = env
        .db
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
        "EnergyShieldRechargeDelay",
        "EnergyShieldRechargeFaster",
    );
    out.set("EnergyShieldRechargeDelay", delay);
}

/// Copies recoup between recoup types (`Add<A>RecoupTo<B>Recoup`).
fn add_recoup_transfers(env: &mut Env<'_>, prefix: &str) {
    for from in RECOUP_TYPES {
        for to in RECOUP_TYPES {
            if from != to && flag(env, &format!("Add{from}RecoupTo{to}Recoup")) {
                let amount = base_sum(env, &format!("{prefix}{from}Recoup"));
                add_base(
                    env,
                    &format!("{prefix}{to}Recoup"),
                    amount,
                    "Recoup transfer",
                );
            }
        }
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
    let base = base_sum(env, &name);
    if kind == "Life" && flag(env, "CannotRecoupLife") {
        out.set(&name, 0.0);
        return 0.0;
    }
    if kind == "Life" && flag(env, "EnergyShieldRecoupInsteadOfLife") {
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

fn pseudo_recoup(env: &Env<'_>, out: &mut Poe1CalcOutput) -> f64 {
    let mut any = 0.0;
    for resource in RECOUP_TYPES {
        if flag(env, &format!("No{resource}Regen")) || flag(env, &format!("CannotGain{resource}")) {
            continue;
        }
        let key = format!("PhysicalDamageMitigated{resource}PseudoRecoup");
        let base = base_sum(env, &key);
        if base <= 0.0 {
            continue;
        }
        let mut duration = base_sum(env, &format!("{key}Duration"));
        if duration == 0.0 {
            duration = 4.0;
        }
        out.set(&format!("{key}Duration"), duration);
        let regen = format!("{resource}Regen");
        let amount = base
            * (1.0 + inc_sum(env, &regen) / 100.0)
            * more(env, &regen)
            * out.stat(&format!("{resource}RecoveryRateMod"));
        out.set(&key, amount);
        any += amount;
    }
    any
}

/// Elemental energy shield recoup per absorption charge.
fn add_absorption_recoup(env: &mut Env<'_>) {
    if flag(env, "UsePowerCharges") && flag(env, "PowerChargesConvertToAbsorptionCharges") {
        let amount = base_sum(env, "PerAbsorptionElementalEnergyShieldRecoup");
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
    let scale = RecoupScale {
        inc: 1.0 + inc_sum(env, "RecoupRecoveryAmount") / 100.0,
        more: more(env, "RecoupRecoveryAmount"),
    };
    add_recoup_transfers(env, "");
    let mut any = 0.0;
    for kind in RECOUP_TYPES {
        any += recoup_value(env, out, &scale, "", kind);
    }
    add_absorption_recoup(env);
    for kind in RECOUP_TYPES {
        for damage in DAMAGE_TYPES {
            any += recoup_value(env, out, &scale, damage, kind);
            for to in RECOUP_TYPES {
                if kind != to && flag(env, &format!("Add{kind}RecoupTo{to}Recoup")) {
                    let amount = base_sum(env, &format!("{damage}{kind}Recoup"));
                    add_base(
                        env,
                        &format!("{damage}{to}Recoup"),
                        amount,
                        "Recoup transfer",
                    );
                }
            }
        }
    }
    any += pseudo_recoup(env, out);
    out.set("anyRecoup", any);
}

/// Sets recovery rates, leech caps, regeneration, recharge, recoup, and ward recharge delay.
pub(super) fn calculate(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    regeneration_conversions(env);
    missing_unreserved_life(env, out);
    recovery_rates(env, out);
    leech_caps(env, out);
    for index in 0..RESOURCES.len() {
        regeneration_of(env, out, index);
    }
    energy_shield_recharge(env, out);
    recoup(env, out);
    out.set(
        "WardRechargeDelay",
        recharge_delay(env, "WardRechargeDelay", "WardRechargeFaster"),
    );
}
