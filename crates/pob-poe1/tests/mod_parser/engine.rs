//! Normalization, caching, upstream spec ports, and `ModDB` evaluation.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::support::{parse_cached, parse_mod};
use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};
use pob_poe1::calc::skill_type_id;

use crate::support::{assert_mod, parse_complete};

fn master_distiller_crit_multiplier(value: u32, skill_types: &[u32], has_flask: bool) -> f64 {
    let line =
        format!("If Diamond Flask Charges are consumed, +{value}% to Critical Strike Multiplier");
    let result = parse_complete(&line);
    let mut db = ModDB::new();
    db.add_list(&result.mods);
    db.state.set_condition("HaveDiamondFlask", has_flask);
    let cfg = EvalConfig {
        skill_types: skill_types.iter().copied().collect::<BTreeSet<u32>>(),
        ..EvalConfig::default()
    };
    db.sum(ModType::Base, &["CritMultiplier"], &cfg)
}

#[test]
fn master_distiller_bonus_applies_only_to_eligible_skills() {
    let triggered = skill_type_id("Triggered");
    let channel = skill_type_id("Channel");
    assert_eq!(master_distiller_crit_multiplier(100, &[], true), 100.0);
    assert_eq!(master_distiller_crit_multiplier(60, &[], true), 60.0);
    assert_eq!(master_distiller_crit_multiplier(100, &[], false), 0.0);
    assert_eq!(
        master_distiller_crit_multiplier(100, &[triggered], true),
        0.0
    );
    assert_eq!(master_distiller_crit_multiplier(100, &[channel], true), 0.0);
}

#[test]
fn other_flask_bonuses_parse() {
    assert_mod(
        "If Diamond Flask Charges are consumed, 20% increased Critical Strike Chance",
        "CritChance",
        ModType::Inc,
        20.0,
    );
    assert_mod(
        "If Bismuth Flask Charges are consumed, Penetrate 10% Elemental Resistances",
        "ElementalPenetration",
        ModType::Base,
        10.0,
    );
}

#[test]
fn ranges_average_when_not_interpolated() {
    assert_mod("+(10-20) to maximum Life", "Life", ModType::Base, 15.0);
    assert_mod("(10-20)% increased Armour", "Armour", ModType::Inc, 15.0);
    assert_mod(
        "+(1.5-2.5)% to Critical Strike Multiplier",
        "CritMultiplier",
        ModType::Base,
        2.0,
    );
    let added = parse_complete("Adds (1-3) to (5-9) Fire Damage").mods;
    assert_eq!(added[0].value.as_number(), Some(2.0));
    assert_eq!(added[1].value.as_number(), Some(7.0));
}

#[test]
fn reminder_text_is_removed() {
    let line = "+10 to maximum Life (this is reminder text)";
    assert_mod(line, "Life", ModType::Base, 10.0);
    assert_mod("  +10   TO   MAXIMUM   LIFE  ", "Life", ModType::Base, 10.0);
}

#[test]
fn unsupported_lines_report_a_remainder() {
    let none = parse_mod("zzz frobnicate");
    assert_eq!(none.mods, [] as [pob_core::mod_db::Mod; 0]);
    assert_eq!(none.unparsed_remainder.as_deref(), Some("zzz frobnicate"));
    let no_name = parse_mod("+10 to something unknown");
    assert_eq!(no_name.mods, [] as [pob_core::mod_db::Mod; 0]);
    assert!(no_name.unparsed_remainder.is_some());
    let partial = parse_mod("+10 to maximum Life per frobnicator");
    assert_eq!(partial.mods.len(), 1);
    assert_eq!(
        partial.unparsed_remainder.as_deref(),
        Some("per frobnicator")
    );
}

#[test]
fn cache_returns_equal_results() {
    let first = parse_cached("+10 to maximum Life");
    let second = parse_cached("+10 to maximum Life");
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(*first, parse_mod("+10 to maximum Life"));
    assert_eq!(
        *parse_cached("10% increased Damage"),
        parse_mod("10% increased Damage")
    );
}

#[test]
fn with_source_sets_every_mod() {
    let result = parse_mod("+10 to all Attributes").with_source("Item:Test");
    assert!(
        result
            .mods
            .iter()
            .all(|m| m.source.as_deref() == Some("Item:Test"))
    );
}

#[test]
fn parsed_mods_evaluate_through_the_database() {
    let lines = [
        "+50 to maximum Life",
        "10% increased maximum Life",
        "20% increased maximum Life",
        "20% more maximum Life",
        "+30 to Strength",
        "+40% to Fire Resistance",
        "+35% to Fire Resistance",
        "5% increased Damage per Power Charge",
    ];
    let mut db = ModDB::new();
    for line in lines {
        db.add_list(&parse_complete(line).mods);
    }
    let cfg = EvalConfig::default();
    assert_eq!(db.sum(ModType::Base, &["Life"], &cfg), 50.0);
    assert!((db.sum(ModType::Inc, &["Life"], &cfg) - 30.0).abs() < 1e-9);
    assert!((db.more(&["Life"], &cfg) - 1.2).abs() < 1e-9);
    assert_eq!(db.sum(ModType::Base, &["FireResist"], &cfg), 75.0);
    assert_eq!(db.sum(ModType::Inc, &["Damage"], &cfg), 0.0);
    db.state.set_multiplier("PowerCharge", 3.0);
    assert_eq!(db.sum(ModType::Inc, &["Damage"], &cfg), 15.0);
}

#[test]
fn per_stat_and_condition_scaling_evaluate() {
    let mut db = ModDB::new();
    db.add_list(&parse_complete("1% increased Damage per 10 Strength").mods);
    db.add_list(&parse_complete("20% increased Damage while on Low Life").mods);
    db.state.set_stat("Str", 95.0);
    let cfg = EvalConfig::default();
    assert_eq!(db.sum(ModType::Inc, &["Damage"], &cfg), 9.0);
    db.state.set_condition("LowLife", true);
    assert_eq!(db.sum(ModType::Inc, &["Damage"], &cfg), 29.0);
}

#[test]
fn flagged_mods_respect_query_flags() {
    let mut db = ModDB::new();
    db.add_list(&parse_complete("10% increased Attack Speed").mods);
    db.add_list(&parse_complete("10% increased Cast Speed").mods);
    let attack = EvalConfig {
        flags: pob_core::mod_db::ModFlags::ATTACK,
        ..EvalConfig::default()
    };
    assert_eq!(db.sum(ModType::Inc, &["Speed"], &attack), 10.0);
    assert_eq!(
        db.sum(ModType::Inc, &["Speed"], &EvalConfig::default()),
        0.0
    );
}

#[test]
fn real_build_lines_parse_completely() {
    // Lines from `pobbin_Pkt5DtgQGQlH.xml` in `pobrs-parity` with item markup removed.
    let lines = [
        (
            "297% increased Armour and Energy Shield",
            "ArmourAndEnergyShield",
        ),
        ("+45% to Cold Resistance", "ColdResist"),
        ("+70 to maximum Life", "Life"),
        ("12% increased Attack Speed", "Speed"),
    ];
    for (line, name) in lines {
        let result = parse_complete(line);
        assert_eq!(result.mods.len(), 1, "line: {line}");
        assert_eq!(result.mods[0].name, name);
    }
}

#[test]
fn reserved_life_and_mana_mastery_evaluates_both_thresholds() {
    let mut db = ModDB::new();
    db.add_list(
        &parse_complete(
            "+1% to all maximum Elemental Resistances if you have Reserved Life and Mana",
        )
        .mods,
    );
    let cfg = EvalConfig::default();
    assert_eq!(db.sum(ModType::Base, &["ElementalResistMax"], &cfg), 0.0);
    db.state.set_stat("LifeReserved", 10.0);
    assert_eq!(db.sum(ModType::Base, &["ElementalResistMax"], &cfg), 0.0);
    db.state.set_stat("ManaReserved", 10.0);
    assert_eq!(db.sum(ModType::Base, &["ElementalResistMax"], &cfg), 1.0);
}
