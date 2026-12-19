//! Recoup of damage taken as life, mana, and energy shield (`CalcDefence.lua:1427-1548`).

use pob_core::mod_db::{Mod, ModStore, ModTag, ModType};

use super::{add_base, base_sum, inc_sum, more, store_flag, with_enemy};
use crate::calc::breakdown::calcs::defense::recovery as calcs;
use crate::calc::defense::pools::DAMAGE_TYPES;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const RECOUP_TYPES: [&str; 3] = ["Life", "Mana", "EnergyShield"];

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
    let (base, cannot_recoup, to_es, seconds) = with_enemy(env, |db| {
        let short =
            store_flag(db, &format!("3Second{kind}Recoup")) || store_flag(db, "3SecondRecoup");
        (
            base_sum(db, &name),
            kind == "Life" && store_flag(db, "CannotRecoupLife"),
            kind == "Life" && store_flag(db, "EnergyShieldRecoupInsteadOfLife"),
            if short { 3.0 } else { 4.0 },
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
    let rate_mod = out.stat(&format!("{kind}RecoveryRateMod"));
    let value = base * rate_mod * scale.inc * scale.more;
    out.set(&name, value);
    if let Some(b) = out.breakdown() {
        let lines = calcs::Recoup {
            base,
            inc: scale.inc,
            more: scale.more,
            rate_mod,
            value,
            seconds,
        };
        calcs::recoup(b, &name, &lines, !prefix.is_empty());
    }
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
        let (inc, more) = (inc_sum(db, &regen), more(db, &regen));
        let rate_mod = out.stat(&format!("{resource}RecoveryRateMod"));
        let amount = base * (1.0 + inc / 100.0) * more * rate_mod;
        out.set(&key, amount);
        if let Some(b) = out.breakdown() {
            calcs::pseudo_recoup(b, &key, (base, inc, more, rate_mod), (amount, duration));
        }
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

pub(super) fn recoup(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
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
