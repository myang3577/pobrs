//! The ailment texts of `calcAilmentDamage` and `breakdown.effMult` give upstream's lines.

use super::super::calc::Breakdowns;
use super::{
    Application, ApplicationTarget, DotMitigation, application, dot_eff_mult, duration_lines,
};

fn app(chances: (f64, f64), crit_chance: f64, damage: (f64, f64)) -> Application {
    Application {
        chances,
        crit_chance,
        damage,
        source_mult: 1.0,
    }
}

/// The lines of the chance and of the damage that `application` writes.
fn lines(label: Option<&str>, total: &str, app: &Application) -> (Vec<String>, Vec<String>) {
    let mut b = Breakdowns::default();
    let target = ApplicationTarget {
        chance: "Chance",
        damage: "DPS",
        label,
        total,
        crit_chance: app.crit_chance,
    };
    application(&mut b, target, app);
    let get = |name: &str| b.get(name).map_or_default(|b| b.lines.clone());
    (get("Chance"), get("DPS"))
}

#[test]
fn different_chances_on_hits_and_critical_hits_combine_by_the_critical_hit_chance() {
    let (chance, _) = lines(
        Some("Main Hand"),
        "Total:",
        &app((30.5, 60.0), 25.0, (1.0, 1.0)),
    );
    assert_eq!(
        chance,
        [
            "Main Hand:",
            "Chance on Non-crit: 30%",
            "Chance on Crit: 60%",
            "Combined chance:",
            "30 x (1 - 0.2500) ^8(chance from non-crits)",
            "+ 60 x 0.2500 ^8(chance from crits)",
            "= 37.88",
        ]
    );
    let (same, _) = lines(None, "Total:", &app((100.0, 100.0), 25.0, (1.0, 1.0)));
    assert_eq!(same, ["Chance on Non-crit: 100%", "Chance on Crit: 100%"]);
}

#[test]
fn the_source_damage_is_the_share_of_hits_and_critical_hits_that_inflict_the_ailment() {
    let total = "Total base DPS per Ignite:";
    let (_, damage) = lines(None, total, &app((50.0, 50.0), 50.0, (100.0, 300.0)));
    assert_eq!(
        damage,
        [
            "Damage from Non-crits:",
            "100.0 ^8(source damage from non-crits)",
            "x 0.500 ^8(portion of instances created by non-crits)",
            "= 50.0",
            "Damage from Crits:",
            "300.0 ^8(source damage from crits)",
            "x 0.500 ^8(portion of instances created by crits)",
            "= 150.0",
            "Total base DPS per Ignite:",
            "50.0 + 150.0",
            "= 200.0",
        ]
    );
    let scaled = Application {
        source_mult: 1.5,
        ..app((100.0, 100.0), 0.0, (100.0, 100.0))
    };
    assert_eq!(
        lines(None, "Total damage:", &scaled).1,
        [
            "Total damage:",
            "100.0 ^8(source damage)",
            "x 1.50 ^8(inflicting as though dealing more damage)",
            "= 150.0",
        ]
    );
}

#[test]
fn the_mitigation_of_damage_over_time_shows_the_resistance_and_the_damage_taken() {
    // `IgniteEffMult` of an upstream build against an enemy with 29% fire resistance.
    let mitigation = DotMitigation {
        physical: false,
        resist: 29.0,
        taken_inc: 0.0,
        taken_more: 1.0,
        mult: 0.71,
        source: None,
    };
    assert_eq!(
        dot_eff_mult(&mitigation),
        [
            "Enemy resistance: 29%",
            "Effective DPS modifier:",
            "x 0.71 ^8(resistance)",
            "= 0.710",
        ]
    );
    let bleed = DotMitigation {
        physical: true,
        resist: 0.0,
        taken_inc: 20.0,
        mult: 1.2,
        source: Some("Your Physical Resistance"),
        ..mitigation
    };
    assert_eq!(
        dot_eff_mult(&bleed),
        [
            "Enemy physical damage reduction: 0% ^8(Your Physical Resistance)",
            "Effective DPS modifier:",
            "x 1.20 ^8(increased/reduced damage taken)",
            "= 1.200",
        ]
    );
}

#[test]
fn a_duration_shows_the_factors_that_change_it() {
    let factors = [
        ("x 1.15 ^8(duration modifier)".to_owned(), 1.15),
        ("/ 1.00 ^8(burn rate modifier)".to_owned(), 1.0),
    ];
    assert_eq!(
        duration_lines(4.0, &factors, 4.6),
        [
            "4.00s ^8(base duration)",
            "x 1.15 ^8(duration modifier)",
            "= 4.60s"
        ]
    );
}
