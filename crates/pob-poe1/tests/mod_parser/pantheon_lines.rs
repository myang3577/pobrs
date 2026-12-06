//! Pantheon soul lines, anoint lines, and utility specials of real builds.

use pob_core::mod_db::{ModFlags, ModTag, ModType, MultiplierTag};

use crate::support::{assert_mod, parse_complete, single, tags};

#[test]
fn damage_over_time_taken_names() {
    assert_mod(
        "10% reduced Damage taken from Damage Over Time",
        "DamageTakenOverTime",
        ModType::Inc,
        -10.0,
    );
    assert_mod(
        "25% reduced Physical Damage over Time taken while moving",
        "PhysicalDamageTakenOverTime",
        ModType::Inc,
        -25.0,
    );
    assert_mod(
        "25% reduced Chaos Damage over Time taken while on Caustic Ground",
        "ChaosDamageTakenOverTime",
        ModType::Inc,
        -25.0,
    );
}

#[test]
fn resistance_against_damage_over_time_uses_the_dot_flag() {
    let m = assert_mod(
        "+40% Chaos Resistance against Damage Over Time",
        "ChaosResist",
        ModType::Base,
        40.0,
    );
    assert_eq!(m.flags, ModFlags::DOT);
}

#[test]
fn pantheon_condition_phrases_become_tags() {
    let burning = tags("10% increased Movement Speed while on Burning Ground");
    assert_eq!(burning, [ModTag::condition("OnBurningGround")]);
    let not_hit = tags("8% reduced Elemental Damage taken if you haven't been Hit Recently");
    assert_eq!(not_hit, [ModTag::not_condition("BeenHitRecently")]);
}

#[test]
fn allocates_lines_stand_alone() {
    let m = single("Allocates Clever Thief");
    assert_eq!(m.name, "GrantedPassive");
    assert_eq!(m.mod_type, ModType::List);
}

#[test]
fn utility_specials_parse() {
    assert_mod(
        "Prevent +3% of Suppressed Spell Damage",
        "SpellSuppressionEffect",
        ModType::Base,
        3.0,
    );
    assert_mod(
        "Recover 50 Energy Shield when you Block Spell Damage",
        "EnergyShieldOnSpellBlock",
        ModType::Base,
        50.0,
    );
    assert_mod(
        "Non-Channelling Skills have -7 to Total Mana Cost",
        "ManaCost",
        ModType::Base,
        -7.0,
    );
    let life = single("Recover 2% of Life on Kill");
    assert_eq!(life.name, "LifeOnKill");
    assert!(matches!(life.tags.as_slice(), [ModTag::PercentStat(_)]));
    parse_complete("Dexterity provides no inherent bonus to Evasion Rating");
    parse_complete("Ignore all Movement Penalties from Armour");
}

#[test]
fn stationary_seconds_line_scales_with_the_seconds_stationary() {
    let line = "3% additional Physical Damage Reduction per second you've been stationary, up to a maximum of 9%";
    assert_mod(line, "PhysicalDamageReduction", ModType::Base, 3.0);
    let expected = ModTag::Multiplier(MultiplierTag {
        var: "StationarySeconds".to_owned(),
        limit: Some(9.0),
        limit_total: true,
        ..MultiplierTag::default()
    });
    assert_eq!(tags(line), [expected]);
}

#[test]
fn ryslatha_life_flask_charge_generation_gates_on_unused_life_flask() {
    let line =
        "Life Flasks gain 3 Charges every 3 seconds if you haven't used a Life Flask Recently";
    assert_mod(line, "LifeFlaskChargesGenerated", ModType::Base, 1.0);
    assert_eq!(tags(line), [ModTag::not_condition("UsingLifeFlask")]);
}
