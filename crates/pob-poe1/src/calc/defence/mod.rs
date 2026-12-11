//! Attributes, life, mana, and the primary defences (`CalcPerform` and `CalcDefence`).

mod avoidance;
mod charges;
mod derived_keys;
mod ehp_keys;
mod hit;
mod max_hit;
mod player_misc;
mod pool_drain;

pub use player_misc::gem_stat_requirement;
mod pools;
mod primary;
mod recoup_degen;
mod recovery;
mod resistances;
mod secondary;

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};

use pob_core::breakdown::StatBreakdown;

use super::breakdown::{DefenceStage, defence as breakdown};
use super::buffs::{auras, gems, reservation};
use super::modlib::{self, round};
use super::output::Poe1CalcOutput;
use super::setup::Env;

pub(super) use primary::primary_breakdown;

const ATTRIBUTES: [&str; 3] = ["Str", "Dex", "Int"];

fn cfg() -> EvalConfig {
    EvalConfig::default()
}

fn flag(env: &Env<'_>, name: &str) -> bool {
    env.db.flag(&[name], &cfg())
}

fn add_bonus(env: &mut Env<'_>, m: Mod, source: &str) {
    env.db.add_mod(m.with_source(source));
}

/// Sets the conditions that compare attributes (`CalcPerform.lua:439-448`).
fn attribute_conditions(env: &mut Env<'_>, out: &Poe1CalcOutput) {
    let (str, dex, int) = (out.stat("Str"), out.stat("Dex"), out.stat("Int"));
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

/// Calculates attributes and adds their inherent bonuses (`doActorAttribsConditions`).
fn attributes(
    env: &mut Env<'_>,
    out: &mut Poe1CalcOutput,
    capture: &mut impl FnMut(DefenceStage<'_>, &Env<'_>),
) {
    for name in ATTRIBUTES {
        capture(DefenceStage::Attribute(name), env);
        let value = round(modlib::value(&env.db, &cfg(), name)).max(0.0);
        out.set(name, value);
        env.db.state.set_stat(name, value);
    }
    out.set(
        "TotalAttr",
        ATTRIBUTES.iter().map(|name| out.stat(name)).sum(),
    );
    // Per-devotion modifiers, such as the Militant Faith aura effect, read the stat early.
    let devotion = env.db.sum(ModType::Base, &["Devotion"], &cfg());
    out.set("Devotion", devotion);
    env.db.state.set_stat("Devotion", devotion);
    attribute_conditions(env, out);
    if flag(env, "NoAttributeBonuses") {
        return;
    }
    let (str, dex, int) = (out.stat("Str"), out.stat("Dex"), out.stat("Int"));
    if !flag(env, "NoStrengthAttributeBonuses") {
        if !flag(env, "NoStrBonusToLife") {
            add_bonus(
                env,
                Mod::number("Life", ModType::Base, (str / 2.0).floor()),
                "Strength",
            );
        }
        let melee = (str / 5.0).floor();
        env.db.state.set_stat("StrDmgBonus", melee);
        add_bonus(
            env,
            Mod::number("PhysicalDamage", ModType::Inc, melee).with_flags(ModFlags::MELEE),
            "Strength",
        );
    }
    if !flag(env, "NoDexterityAttributeBonuses") {
        add_bonus(
            env,
            Mod::number("Accuracy", ModType::Base, dex * 2.0),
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
    if !flag(env, "NoIntelligenceAttributeBonuses") {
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
}

/// Sets `LowLifePercentage` and `FullLifePercentage` from their `Base` modifiers
/// (`doActorLifeMana`).
fn life_percentages(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let low = env.db.sum(ModType::Base, &["LowLifePercentage"], &cfg);
    let low_default = env.constants.misc.low_pool_threshold;
    out.set(
        "LowLifePercentage",
        100.0 * if low > 0.0 { low } else { low_default },
    );
    let full = env.db.sum(ModType::Base, &["FullLifePercentage"], &cfg);
    out.set(
        "FullLifePercentage",
        100.0 * if full > 0.0 { full } else { 1.0 },
    );
}

/// Calculates maximum life and mana (`doActorLifeMana`).
fn life_and_mana(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    life_percentages(env, out);
    let ci = flag(env, "ChaosInoculation");
    out.set_flag("ChaosInoculation", ci);
    let life = if ci {
        env.db.state.set_condition("FullLife", true);
        1.0
    } else if let Some(over) = env
        .db
        .override_val(&["Life"], &cfg)
        .and_then(|v| v.as_number())
    {
        over
    } else {
        let base = env.db.sum(ModType::Base, &["Life"], &cfg);
        let conv = env
            .db
            .sum(ModType::Base, &["LifeConvertToEnergyShield"], &cfg);
        let scaled = base * (1.0 + env.db.sum(ModType::Inc, &["Life"], &cfg) / 100.0);
        round(scaled * env.db.more(&["Life"], &cfg) * (1.0 - conv / 100.0)).max(1.0)
    };
    let to_armour = env.db.sum(ModType::Base, &["ManaConvertToArmour"], &cfg);
    let mana = round(modlib::value(&env.db, &cfg, "Mana") * (1.0 - to_armour / 100.0));
    out.set("Life", life);
    out.set("Mana", mana);
    env.db.state.set_stat("Life", life);
    env.db.state.set_stat("Mana", mana);
}

/// Runs the attribute, pool, defence, and regeneration stages.
pub(super) fn calculate(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    calculate_with(env, out, None);
}

pub(super) fn calculate_with(
    env: &mut Env<'_>,
    out: &mut Poe1CalcOutput,
    mut breakdown: Option<&mut StatBreakdown>,
) {
    let mut capture = |stage: DefenceStage<'_>, env: &Env<'_>| {
        if let Some(b) = breakdown.as_deref_mut() {
            breakdown::capture_defence(b, stage, env);
        }
    };
    if env.mode.combat() {
        for condition in super::offence::main_skill_conditions(env) {
            env.db.state.set_condition(condition, true);
        }
    }
    if env.mode.buffs() {
        for m in super::offence::exert_mods(env) {
            env.db.add_mod(m);
        }
    }
    if let Some(brands) = super::offence::active_brands(env) {
        env.db.state.set_multiplier("ActiveBrand", brands);
    }
    if env.mode.combat() {
        super::shrines::apply(env);
    }
    charges::calculate(env, out, false);
    if let Some((limit, summoned)) = super::offence::totems_summoned(env) {
        out.set("ActiveTotemLimit", limit);
        out.set("TotemsSummoned", summoned);
        env.db.state.set_stat("ActiveTotemLimit", limit);
        env.db.state.set_stat("TotemsSummoned", summoned);
        env.enemy_db
            .state
            .set_multiplier("TotemsSummoned", summoned);
    }
    primary::armour_es_to_life(env);
    attributes(env, out, &mut capture);
    life_and_mana(env, out);
    let groups = gems::enabled_groups(env.doc, env.data, &env.db);
    gems::minion_counts::count_summoned_minions(env, &groups, out);
    let reserved = auras::apply(env, &groups, env.constants, out);
    super::buffs::flasks::apply_recovery(&mut env.db, &env.flask_recoveries);
    resistances::resistances(env, out, &mut capture);
    capture(DefenceStage::Pools, env);
    life_and_mana(env, out);
    // Auras and the final life and mana can change charge limits and conditions.
    charges::calculate(env, out, true);
    if env.mode.combat() {
        recoup_degen::fortify_and_rage(env, out);
    }
    super::buffs::apply_enemy_effects(env, out);
    reservation::output_reservation(env, reserved, out);
    super::buffs::flasks::apply_tinctures(
        &mut env.db,
        &env.flask_recoveries,
        out.stat("ManaUnreserved"),
    );
    primary::calculate(env, out, &mut capture);
    secondary::blocking(env, out, &mut capture);
    // The `CanGain` conditions and recovery stats must exist before the later stages read them.
    recovery::calculate(env, out, breakdown.as_deref_mut());
    if let Some(b) = breakdown.as_deref_mut() {
        breakdown::capture_defence(b, DefenceStage::Movement, env);
    }
    secondary::misc(env, out);
    avoidance::calculate(env, out);
    super::offence::skill::minions::add_ally_life(env, out);
    hit::calculate(env, out, breakdown.as_deref_mut());
    if let Some(b) = breakdown {
        breakdown::capture_output(b, out);
    }
    player_misc::calculate(env, out);
    for stat in [
        "LowestAttribute",
        "LowestOfArmourAndEvasion",
        "LowestOfMaximumLifeAndMaximumMana",
        "MaximumLifeManaDifference",
    ] {
        env.db.state.set_stat(stat, out.stat(stat));
    }
    derived_keys::calculate(env, out);
    derived_keys::survival_time(env, out);
    recoup_degen::calculate(env, out);
}

/// Calculates the attributes of a minion (`CalcPerform.lua:2036`).
pub(super) fn minion_attributes(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    if env.mode.combat() {
        super::shrines::apply(env);
    }
    attributes(env, out, &mut |_, _| {});
}

/// Maximum life of a minion, whose attributes are known.
pub(super) fn minion_life(env: &mut Env<'_>, out: &mut Poe1CalcOutput) -> f64 {
    life_and_mana(env, out);
    out.stat("Life")
}

/// Runs the stages of a minion, whose attributes and buffs are known.
pub(super) fn calculate_minion(env: &mut Env<'_>, with_hit_pool: bool, out: &mut Poe1CalcOutput) {
    let mut capture = |_: DefenceStage<'_>, _: &Env<'_>| {};
    resistances::resistances(env, out, &mut capture);
    life_and_mana(env, out);
    charges::calculate(env, out, true);
    if env.mode.combat() {
        recoup_degen::fortify_and_rage(env, out);
    }
    super::buffs::apply_minion_effects(env, out);
    // The skills of a minion do not reserve.
    reservation::output_reservation(env, [reservation::Reserved::default(); 2], out);
    primary::calculate(env, out, &mut capture);
    secondary::blocking(env, out, &mut capture);
    recovery::calculate(env, out, None);
    secondary::misc(env, out);
    avoidance::calculate(env, out);
    player_misc::calculate_actor(env, out);
    if !with_hit_pool {
        return;
    }
    hit::calculate(env, out, None);
    derived_keys::calculate(env, out);
    derived_keys::survival_time(env, out);
    recoup_degen::calculate(env, out);
}

#[cfg(test)]
mod tests {
    use super::{Mod, ModStore, ModType, Poe1CalcOutput, StatBreakdown, calculate_with};
    use crate::calc::setup::test_env::empty_inputs;

    #[test]
    fn composite_defences_keep_overrides_as_intermediate_inputs()
    -> Result<(), Box<dyn std::error::Error>> {
        let inputs = empty_inputs()?;
        for (stat, name, value) in [
            ("EffectiveMovementSpeedMod", "MovementSpeed", 1.5),
            ("MovementSpeedMod", "MovementSpeed", 1.5),
            ("PhysicalDamageReduction", "PhysicalDamageReduction", 20.0),
            ("EnergyShieldRecharge", "EnergyShieldRecharge", 0.25),
            ("LifeRecharge", "EnergyShieldRecharge", 0.25),
        ] {
            let mut env = inputs.env()?;
            for (key, kind, amount) in [
                (name, ModType::Override, value),
                ("Armour", ModType::Base, 1000.0),
                ("EnergyShield", ModType::Base, 100.0),
                ("ActionSpeed", ModType::Inc, 20.0),
            ] {
                env.db.add_mod(Mod::number(key, kind, amount));
            }
            if stat == "LifeRecharge" {
                env.db
                    .add_mod(Mod::flag("EnergyShieldRechargeAppliesToLife"));
            }
            let mut out = Poe1CalcOutput::default();
            let mut b = StatBreakdown::new(stat);
            calculate_with(&mut env, &mut out, Some(&mut b));
            let direct = stat == "MovementSpeedMod";
            assert_eq!(b.override_value, direct.then_some(value), "{stat}");
            assert!(
                b.entries.iter().any(|row| row.mod_type == ModType::Override
                    && row.mod_name == name
                    && row.primary == direct),
                "{stat}"
            );
            if direct {
                assert_eq!(out.stats.get(stat), Some(&value));
            } else {
                assert!(out.stat(stat) > value, "{stat}");
            }
        }
        Ok(())
    }

    #[test]
    fn redirected_regeneration_increase_is_a_supporting_entry()
    -> Result<(), Box<dyn std::error::Error>> {
        let inputs = empty_inputs()?;
        let mut env = inputs.env()?;
        env.db.add_mod(Mod::flag("LifeRegenToEnergyShieldRegen"));
        env.db
            .add_mod(Mod::number("LifeRegen", ModType::Base, 10.0));
        env.db.add_mod(Mod::number("LifeRegen", ModType::Inc, 50.0));
        let mut out = Poe1CalcOutput::default();
        let mut b = StatBreakdown::new("LifeRegen");
        calculate_with(&mut env, &mut out, Some(&mut b));
        assert_eq!(out.stats.get("LifeRegen"), Some(&10.0));
        assert_eq!(b.inc_total.to_bits(), 0.0f64.to_bits());
        assert!(b.entries.iter().any(|row| row.mod_name == "LifeRegen"
            && row.mod_type == ModType::Inc
            && !row.primary));
        Ok(())
    }
}
