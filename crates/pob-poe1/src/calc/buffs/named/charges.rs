//! Effects of the charges that replace endurance and frenzy charges (`CalcPerform.lua:3222`).

use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModStore, ModTag, ModType};

use crate::calc::setup::Env;

/// Value of `name` per charge, if the actor has `charge` charges instead of `main` charges.
fn per_charge(env: &Env<'_>, main: &str, charge: &str, name: &str) -> Option<f64> {
    let cfg = EvalConfig::default();
    let uses = format!("Use{main}Charges");
    let converts = format!("{main}ChargesConvertTo{charge}Charges");
    if !env.db.flag(&[&uses], &cfg) || !env.db.flag(&[&converts], &cfg) {
        return None;
    }
    Some(env.db.sum(ModType::Base, &[name], &cfg))
}

pub(super) fn apply(env: &mut Env<'_>) {
    if let Some(chance) = per_charge(env, "Endurance", "Brutal", "PerBrutalTripleDamageChance") {
        env.db.add_mod(
            Mod::number("TripleDamageChance", ModType::Base, chance)
                .with_tag(ModTag::multiplier("BrutalCharge"))
                .with_source("Brutal Charges"),
        );
    }
    let per_affliction = |name: &str| per_charge(env, "Frenzy", "Affliction", name);
    let (Some(damage), Some(effect)) = (
        per_affliction("PerAfflictionAilmentDamage"),
        per_affliction("PerAfflictionNonDamageEffect"),
    ) else {
        return;
    };
    let mut mods = vec![
        Mod::number("Damage", ModType::More, damage).with_keyword_flags(KeywordFlags::AILMENT),
    ];
    for ailment in ["Chill", "Shock", "Freeze", "Scorch", "Brittle", "Sap"] {
        mods.push(Mod::number(
            &format!("Enemy{ailment}Effect"),
            ModType::More,
            effect,
        ));
    }
    for m in mods {
        env.db.add_mod(
            m.with_tag(ModTag::multiplier("AfflictionCharge"))
                .with_source("Affliction Charges"),
        );
    }
}
