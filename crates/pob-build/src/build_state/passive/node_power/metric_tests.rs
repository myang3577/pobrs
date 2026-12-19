use pob_core::breakdown::FullDpsPart;

use super::metric::{StatFormat, offense_defense, stat_value};
use crate::UnifiedCalcOutput;
use crate::tests::game_data;

#[test]
fn full_dps_falls_back_to_the_combined_damage_of_the_player_and_the_minion() {
    // The engines always write `FullDPS`, and write 0 when no skill adds to it.
    let output = UnifiedCalcOutput::poe1_stats([
        ("FullDPS", 0.0),
        ("CombinedDPS", 20.0),
        ("Minion.CombinedDPS", 5.0),
    ]);
    assert!((stat_value(&output, "FullDPS") - 25.0).abs() < f64::EPSILON);
    let mut full = UnifiedCalcOutput::poe1_stats([("FullDPS", 30.0), ("CombinedDPS", 20.0)]);
    full.full_dps_parts = vec![FullDpsPart::skill("Fireball", 1.0, 30.0)];
    assert!((stat_value(&full, "FullDPS") - 30.0).abs() < f64::EPSILON);
}

#[test]
fn damage_stats_add_the_minion_and_minion_stats_read_only_the_minion() {
    let output = UnifiedCalcOutput::poe1_stats([
        ("TotalDot", 3.0),
        ("Minion.TotalDot", 4.0),
        ("IgniteDPS", 1.0),
        ("Minion.IgniteDPS", 2.0),
        ("Life", 100.0),
        ("Minion.Life", 500.0),
    ]);
    assert!((stat_value(&output, "TotalDot") - 7.0).abs() < f64::EPSILON);
    assert!((stat_value(&output, "IgniteDPS") - 3.0).abs() < f64::EPSILON);
    assert!((stat_value(&output, "Life") - 100.0).abs() < f64::EPSILON);
    assert!((stat_value(&output, "MinionLife") - 500.0).abs() < f64::EPSILON);
    assert!(stat_value(&output, "MinionArmour").abs() < f64::EPSILON);
}

#[test]
fn damage_taken_is_negative_so_that_higher_is_better() {
    let output =
        UnifiedCalcOutput::poe1_stats([("FireTakenHit", 40.0), ("Minion.ColdTakenHit", 10.0)]);
    assert!((stat_value(&output, "FireTakenHit") + 40.0).abs() < f64::EPSILON);
    assert!((stat_value(&output, "MinionColdTakenHit") + 10.0).abs() < f64::EPSILON);
}

#[test]
fn offense_is_the_relative_damage_gain_and_defense_a_weighted_sum() {
    let base = UnifiedCalcOutput::poe1_stats([
        ("CombinedDPS", 100.0),
        ("Minion.CombinedDPS", 100.0),
        ("Life", 5000.0),
        ("LifeUnreserved", 5000.0),
        ("Armour", 1000.0),
        ("EnergyShield", 100.0),
        ("Evasion", 20000.0),
    ]);
    let with = UnifiedCalcOutput::poe1_stats([
        ("CombinedDPS", 150.0),
        ("Minion.CombinedDPS", 100.0),
        ("Life", 5500.0),
        ("LifeUnreserved", 5500.0),
        ("Armour", 2000.0),
        ("EnergyShield", 400.0),
        ("Evasion", 22000.0),
        ("LifeRegenRecovery", 50.0),
    ]);
    let (offense, defense) = offense_defense(&with, &base);
    assert!((offense - 0.25).abs() < 1e-12);
    // 500 / 5000 + 1000 / 10000 + 300 / 3000 + 2000 / 20000 + 50 / 500.
    assert!((defense - 0.5).abs() < 1e-12);
}

#[test]
fn the_report_uses_the_format_of_the_sidebar_line() -> Result<(), Box<dyn std::error::Error>> {
    let game_data = game_data(pob_core::Game::Poe1)?;
    let life = StatFormat::of(&game_data.display, "Life");
    assert!((life.factor - 1.0).abs() < f64::EPSILON);
    assert_eq!(life.text(1234.0), "1,234");
    // A stat without a sidebar line shows one decimal place.
    let minion = StatFormat::of(&game_data.display, "MinionLife");
    assert!(!minion.lower_is_better);
    assert_eq!(minion.text(1234.56), "1,234.6");
    Ok(())
}
