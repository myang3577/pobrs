//! The ailment breakdowns give upstream's text (`CalcOffence.lua:5541-6163`).

use super::damaging::roll_average;
use super::non_damaging::{Effect, Rules};

#[test]
fn the_shock_table_shows_the_threshold_of_each_effect_and_marks_the_enemy() {
    let rules = Rules {
        name: "Shock",
        effects: &[10.0, 20.0, 40.0],
        min: 20.0,
        duration: 4.0,
        scale: 50.0,
        ramping: true,
    };
    // A hit as strong as the ailment threshold shocks for 50%.
    let effect = Effect {
        rules: &rules,
        damage: 1000.0,
        modifier: 1.0,
        threshold: 1000.0,
        values: (0.0, 0.0, 100.0),
        boss: "Pinnacle",
    };
    let table = effect.table();
    assert_eq!(table.columns, ["Ailment Threshold", "Shock Effect"]);
    assert_eq!(table.label.as_deref(), Some("Resulting ailment effect"));
    assert_eq!(
        table.rows,
        [
            ["55,901", "10%"],
            ["9,882", "20% ^8(minimum)"],
            ["9,882", "20% ^8(minimum)"],
            ["1,746", "40%"],
            ["1,000 ^8(Pinnacle)", "50%"],
            ["176", "100% ^8(maximum)"],
        ]
    );
    let shocked = Effect {
        values: (30.0, 0.0, 100.0),
        ..effect
    };
    assert_eq!(
        shocked.table().label.as_deref(),
        Some("Resulting ailment effect ^8(with a ^730% ^8Shock on the enemy)^7")
    );
}

#[test]
fn the_chill_table_labels_the_current_and_the_least_effect() {
    let rules = Rules {
        name: "Chill",
        effects: &[10.0, 20.0],
        min: 30.0,
        duration: 8.0,
        scale: 50.0,
        ramping: false,
    };
    let effect = Effect {
        rules: &rules,
        damage: 2000.0,
        modifier: 1.0,
        threshold: 1000.0,
        values: (30.0, 0.0, 50.0),
        boss: "Pinnacle",
    };
    let table = effect.table();
    assert_eq!(table.label.as_deref(), Some("Resulting ailment effect"));
    assert_eq!(
        table.rows,
        [
            ["10,000", "10%"],
            ["5,000", "20%"],
            ["3,333", "30% ^8(current, minimum)"],
            ["2,000", "50% ^8(maximum)"],
            ["1,000 ^8(Pinnacle)", "100%"],
        ]
    );
}

#[test]
fn the_roll_average_moves_up_when_ailments_overlap() {
    // `IgniteRollAverage` of an upstream build with 8.23 Ignites on the enemy.
    let stacks = 8.233;
    let roll = stacks / (stacks + 1.0) * 100.0;
    let lines = roll_average(stacks, 1.0, roll);
    assert_eq!(
        lines[2],
        "^x5CF0BBIf hitting constantly, your average strongest ailment currently achieves \
         ^789.17%^x5CF0BB of its max damage"
    );
    assert_eq!(
        lines[4..],
        [
            "Average Roll:",
            "8.23 - (1.00 - 1)/2",
            "/ (8.23 + 1)",
            "= 89.17%"
        ]
    );
    let single = roll_average(0.02, 1.0, 50.0);
    assert_eq!(single[5], "50% (averaging <= 1 applications)");
}
