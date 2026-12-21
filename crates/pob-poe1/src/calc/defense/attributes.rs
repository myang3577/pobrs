//! Attributes and their inherent bonuses (`doActorAttribsConditions` in `CalcPerform.lua`).

use pob_core::breakdown::simple;
use pob_core::mod_db::{Mod, ModFlags, ModStore, ModType};

use super::super::breakdown::DefenseStage;
use super::super::modlib::{self, round};
use super::super::output::Poe1CalcOutput;
use super::super::setup::Env;
use super::{cfg, flag};

const ATTRIBUTES: [&str; 3] = ["Str", "Dex", "Int"];
const MELEE_DAMAGE_PER_STRENGTH: f64 = 1.0 / 5.0;

fn add_bonus(env: &mut Env<'_>, m: Mod, source: &str) {
    env.db.add_mod(m.with_source(source));
}

fn set(env: &mut Env<'_>, out: &mut Poe1CalcOutput, name: &str, value: f64) {
    out.set(name, value);
    env.db.state.set_stat(name, value);
}

/// `breakdown[stat] = breakdown.simple(nil, nil, output[stat], stat)` (`CalcPerform.lua:430`).
fn record_breakdown(env: &Env<'_>, out: &mut Poe1CalcOutput, name: &str, value: f64) {
    if let Some(b) = out.breakdown() {
        match simple(&env.db, 0.0, &cfg(), value, &[name]) {
            Some(lines) => b.set(name, lines),
            None => b.remove(name),
        }
    }
}

/// Sets the conditions that compare attributes (`CalcPerform.lua:439-448`).
fn set_conditions(env: &mut Env<'_>, out: &Poe1CalcOutput) {
    let (str, dex, int) = (out.stat("Str"), out.stat("Dex"), out.stat("Int"));
    env.db
        .state
        .set_stat("LowestAttribute", str.min(dex).min(int));
    let state = &mut env.db.state;
    for (name, higher) in [
        ("DexHigherThanInt", dex > int),
        ("StrHigherThanInt", str > int),
        ("IntHigherThanDex", int > dex),
        ("StrHigherThanDex", str > dex),
        ("IntHigherThanStr", int > str),
        ("DexHigherThanStr", dex > str),
        ("StrHighestAttribute", str >= dex && str >= int),
        ("IntHighestAttribute", int >= str && int >= dex),
        ("DexHighestAttribute", dex >= str && dex >= int),
        ("IntSingleHighestAttribute", int > str && int > dex),
        ("DexSingleHighestAttribute", dex > str && dex > int),
    ] {
        state.set_condition(name, higher);
    }
    let mut sorted = [str, dex, int];
    sorted.sort_by(f64::total_cmp);
    state.set_condition(
        "TwoHighestAttributesEqual",
        (sorted[1] - sorted[2]).abs() < f64::EPSILON,
    );
}

/// Changes modifiers to attributes into modifiers to Omniscience (`calculateOmniscience`). The
/// attributes keep the values of the class.
fn omniscience(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let sum = |env: &Env<'_>, mod_type, name: &str| env.db.sum(mod_type, &[name], &cfg());
    let source = "Omniscience";
    // A modifier to several attributes only counts once.
    for mod_type in [ModType::Base, ModType::Inc, ModType::More] {
        let duplicate = ["StrDex", "StrInt", "DexInt", "All", "All"]
            .iter()
            .map(|name| sum(env, mod_type, name))
            .sum::<f64>();
        add_bonus(env, Mod::number("Omni", mod_type, -duplicate), source);
    }
    for (name, base) in ATTRIBUTES.into_iter().zip(env.class_attributes) {
        if out.breakdowns.is_some() {
            let value = round(modlib::value(&env.db, &cfg(), name)).min(base);
            record_breakdown(env, out, name, value);
        }
        let own = sum(env, ModType::Base, name) - base;
        let inc = sum(env, ModType::Inc, name);
        let more = sum(env, ModType::More, name);
        add_bonus(env, Mod::number("Omni", ModType::Base, own), source);
        add_bonus(env, Mod::number("Omni", ModType::Inc, inc), source);
        add_bonus(env, Mod::number("Omni", ModType::More, more), source);
        set(env, out, name, base);
    }
    let value = round(modlib::value(&env.db, &cfg(), "Omni")).max(0.0);
    set(env, out, "Omni", value);
    record_breakdown(env, out, "Omni", value);
    set_conditions(env, out);
}

/// Calculates attributes and adds their inherent bonuses.
pub(super) fn calculate(
    env: &mut Env<'_>,
    out: &mut Poe1CalcOutput,
    capture: &mut impl FnMut(DefenseStage<'_>, &Env<'_>),
) {
    for name in ATTRIBUTES {
        capture(DefenseStage::Attribute(name), env);
    }
    if flag(env, "Omniscience") {
        omniscience(env, out);
    } else {
        // An attribute can depend on the comparison of two others.
        for _ in 0..2 {
            for name in ATTRIBUTES {
                let value = round(modlib::value(&env.db, &cfg(), name)).max(0.0);
                set(env, out, name, value);
                record_breakdown(env, out, name, value);
            }
            set_conditions(env, out);
        }
    }
    out.set(
        "TotalAttr",
        ATTRIBUTES.iter().map(|name| out.stat(name)).sum(),
    );
    // Per-devotion modifiers, such as the Militant Faith aura effect, read the stat early.
    let devotion = env.db.sum(ModType::Base, &["Devotion"], &cfg());
    set(env, out, "Devotion", devotion);
    if flag(env, "NoAttributeBonuses") {
        return;
    }
    let (str, dex, int) = (out.stat("Str"), out.stat("Dex"), out.stat("Int"));
    if !flag(env, "NoStrengthAttributeBonuses") {
        strength_bonuses(env, str);
    }
    if !flag(env, "NoDexterityAttributeBonuses") {
        dexterity_bonuses(env, dex);
    }
    if !flag(env, "NoIntelligenceAttributeBonuses") {
        intelligence_bonuses(env, int);
    }
}

fn strength_bonuses(env: &mut Env<'_>, str: f64) {
    if !flag(env, "NoStrBonusToLife") {
        add_bonus(
            env,
            Mod::number("Life", ModType::Base, (str / 2.0).floor()),
            "Strength",
        );
    }
    let sum = |name: &str| env.db.sum(ModType::Base, &[name], &cfg());
    let total = str + sum("DexIntToMeleeBonus");
    let ratio = sum("StrDmgBonusRatioOverride");
    let melee = if ratio > 0.0 {
        total * ratio
    } else {
        total * MELEE_DAMAGE_PER_STRENGTH
    }
    .floor();
    env.db.state.set_stat("StrDmgBonus", melee);
    add_bonus(
        env,
        Mod::number("PhysicalDamage", ModType::Inc, melee).with_flags(ModFlags::MELEE),
        "Strength",
    );
}

fn dexterity_bonuses(env: &mut Env<'_>, dex: f64) {
    let accuracy = env
        .db
        .override_val(&["DexAccBonusOverride"], &cfg())
        .and_then(|value| value.as_number())
        .unwrap_or(env.constants.misc.accuracy_per_dex_base);
    add_bonus(
        env,
        Mod::number("Accuracy", ModType::Base, dex * accuracy),
        "Dexterity",
    );
    if !flag(env, "NoDexBonusToEvasion") {
        add_bonus(
            env,
            Mod::number("Evasion", ModType::Inc, (dex / 5.0).floor()),
            "Dexterity",
        );
    }
}

fn intelligence_bonuses(env: &mut Env<'_>, int: f64) {
    if !flag(env, "NoIntBonusToMana") {
        add_bonus(
            env,
            Mod::number("Mana", ModType::Base, (int / 2.0).floor()),
            "Intelligence",
        );
    }
    if !flag(env, "NoIntBonusToES") {
        add_bonus(
            env,
            Mod::number("EnergyShield", ModType::Inc, (int / 10.0).floor()),
            "Intelligence",
        );
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::calc::defense::calculate;
    use crate::calc::output::Poe1CalcOutput;
    use crate::calc::setup::test_env::empty_inputs;

    #[test]
    fn exported_life_per_level_sets_the_player_pool() -> Result<(), Box<dyn std::error::Error>> {
        let mut inputs = empty_inputs()?;
        inputs.doc.meta.level = 1;
        let mut original = Poe1CalcOutput::default();
        calculate(&mut inputs.env()?, &mut original);

        let increase = 11.0;
        inputs.constants = pob_fixtures::poe1_constants_with(json!({
            "character_constants": {"life_per_level": inputs.constants.character.life_per_level + increase}
        }))?;
        let mut env = inputs.env()?;
        let mut updated = Poe1CalcOutput::default();
        calculate(&mut env, &mut updated);
        assert!((updated.stat("Life") - original.stat("Life") - increase).abs() < 1e-9);
        Ok(())
    }
}
