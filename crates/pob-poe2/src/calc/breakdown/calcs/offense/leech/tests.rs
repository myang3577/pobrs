//! The leech breakdowns give upstream's text (`CalcBreakdown.lua:206-628`).

use pob_core::breakdown::Breakdowns;

use super::{
    LeechBase, LeechOutputs, LeechRecovery, LeechRolls, LeechSkill, LeechTypeRow, base, recovery,
};

fn lines(b: &Breakdowns, name: &str) -> Vec<String> {
    b.get(name).map_or_else(Vec::new, |b| b.lines.clone())
}

#[test]
fn the_life_leech_of_a_hit_shows_its_amount_rate_and_duration() {
    // `LifeLeech*` of an upstream build against a level 82 enemy with 93.16% leech resistance.
    let skill = LeechSkill {
        hit_rate: 2.81,
        enemy_resistance: 93.16,
        enemy_level: 82,
        base_duration: 1.0,
        cap: 40000.0,
        show_average: false,
    };
    let out = LeechOutputs {
        duration: 1.0,
        amount_total: 288.0,
        amount_per_hit: 288.0,
        rate_over_time: 288.0,
        rate_total: 288.0,
        recovery_rate_mod: 1.0,
        ..LeechOutputs::default()
    };
    let leech = LeechRecovery {
        amount_mod: 1.0,
        raw_amount: 4210.2,
        over_time_scaled: 288.0,
        over_time_amount: 288.0,
        instances: 2.81,
        ..LeechRecovery::default()
    };
    let mut b = Breakdowns::default();
    recovery(&mut b, &skill, "Life", (&out, &leech), 1.0);
    assert_eq!(
        lines(&b, "LifeLeechAmount"),
        [
            "4,210 ^8(effective base leech)",
            "x 0.0684 ^8(level 82 enemy leech resistance: 93.16%)",
            "= 288.0",
        ]
    );
    assert_eq!(
        lines(&b, "LifeLeechDuration"),
        ["1.00s ^8(base leech duration)", "= 1.00s"]
    );
    let rate = [
        "Over-Time Leech Rate:",
        "288.0 ^8(active instance over-time amount)",
        "/ 1.00s ^8(leech duration)",
        "= 288.0 ^8per second",
    ];
    assert_eq!(lines(&b, "LifeLeech"), rate);
    // Without gain on hit, the gain shows the leech rate.
    assert_eq!(lines(&b, "LifeLeechGain"), rate);
    assert!(b.get("LifeOnHitRate").is_none());
}

#[test]
fn critical_hits_that_leech_more_show_both_rolls_and_tables() {
    let row = LeechTypeRow {
        damage: (100.0, 200.0),
        share: (1.0, 1.0),
        leechable: (100.0, 200.0),
        percent: 10.0,
    };
    let crit_row = LeechTypeRow {
        damage: (300.0, 600.0),
        leechable: (300.0, 600.0),
        ..row
    };
    let leech = LeechBase {
        crit_chance: 0.25,
        hit: (10.0, 20.0, 15.0),
        crit: (30.0, 60.0, 45.0),
        duration: 1.0,
        hit_rate: 3.0,
        instances: 3.0,
        active_instances: 3.0,
        crit_active_chance: 0.578,
        effective: 40.0,
        base: (10.0, 60.0),
        max_hit: 600.0,
        cap: 40000.0,
        rolls: Some(LeechRolls {
            instances: (0.75, 3.0),
            amounts: (45.0, 17.5),
            factors: (0.5, 0.75),
        }),
        rows: [
            [Some(row), None, None, None, None],
            [Some(crit_row), None, None, None, None],
        ],
        ..LeechBase::default()
    };
    let (main, crit) = base(&leech);
    assert_eq!(
        main.lines,
        [
            "Overlapping Instances:",
            "1.00s ^8(leech duration)",
            "x 3.00 ^8(hits per second)",
            "= 3.00",
            "",
            "Non-Crit Base Leech:",
            "3.00 ^8(active instances when no hit crits)",
            "3.00 / (3.00 + 1) = 75.0% ^8(expected roll)",
            "10 + (20 - 10) x 75.0% ^8(min + (max - min) x expected roll)",
            "= 18",
            "",
            "Crit Base Leech:",
            "3.00 x 25.0% = 0.75 ^8(crit instances)",
            "50.0% ^8(expected roll; <= 1 crit instance)",
            "30 + (60 - 30) x 50.0% ^8(min + (max - min) x expected roll)",
            "= 45",
            "",
            "Effective Base Leech:",
            "18 x 42.2% ^8(non-crit portion)",
            "+ 45 x 57.8% ^8(chance of >= 1 crit in 3.00 instances)",
            "= 40",
        ]
    );
    assert_eq!(main.tables[0].label.as_deref(), Some("Non-Crit Hits"));
    assert_eq!(
        main.tables[0].rows,
        [[
            "^xC8C8C8Physical^7",
            "100 - 200",
            "100.0%",
            "100 - 200",
            "10.00%",
            "10 - 20"
        ]]
    );
    let crit = crit.map(|crit| crit.tables[0].clone());
    assert_eq!(
        crit.as_ref().and_then(|t| t.label.as_deref()),
        Some("Critical Hits")
    );
    assert_eq!(
        crit.map(|t| t.columns[1].clone()).as_deref(),
        Some("Crit Dmg")
    );
}

#[test]
fn show_average_base_omits_overlapping_instances() {
    let leech = LeechBase {
        crit_chance: 0.25,
        hit: (10.0, 20.0, 15.0),
        crit: (30.0, 60.0, 45.0),
        duration: 1.0,
        hit_rate: 3.0,
        instances: 1.0,
        active_instances: 1.0,
        crit_active_chance: 0.25,
        effective: 22.5,
        base: (10.0, 60.0),
        max_hit: 600.0,
        cap: 40000.0,
        show_average: true,
        rolls: Some(LeechRolls {
            instances: (0.25, 1.0),
            amounts: (45.0, 15.0),
            factors: (0.5, 0.5),
        }),
        ..LeechBase::default()
    };
    let (main, _) = base(&leech);
    assert_eq!(
        main.lines,
        [
            "Non-Crit Base Leech:",
            "50.0% ^8(expected roll; single use)",
            "10 + (20 - 10) x 50.0% ^8(min + (max - min) x expected roll)",
            "= 15",
            "",
            "Crit Base Leech:",
            "50.0% ^8(expected roll; single use)",
            "30 + (60 - 30) x 50.0% ^8(min + (max - min) x expected roll)",
            "= 45",
            "",
            "Effective Base Leech:",
            "15 x 75.0% ^8(non-crit portion)",
            "+ 45 x 25.0% ^8(crit chance)",
            "= 23",
        ]
    );
}

#[test]
fn show_average_splits_rate_from_per_hit_gain() {
    let skill = LeechSkill {
        hit_rate: 2.0,
        enemy_resistance: 0.0,
        enemy_level: 1,
        base_duration: 1.0,
        cap: 40000.0,
        show_average: true,
    };
    let out = LeechOutputs {
        instant_proportion: 0.2,
        duration: 1.0,
        amount_instant: 20.0,
        amount_total: 100.0,
        amount_per_hit: 100.0,
        rate_instant: 0.0,
        rate_over_time: 80.0,
        rate_total: 80.0,
        recovery_rate_mod: 1.0,
        on_hit: 10.0,
        on_hit_rate: 20.0,
    };
    let data = LeechRecovery {
        amount_mod: 1.0,
        raw_amount: 100.0,
        average_base: 100.0,
        over_time_scaled: 100.0,
        over_time_amount: 80.0,
        instant_per_hit: 20.0,
        instances: 1.0,
        dual_wield: Some(super::DualWield::DoubleHits),
        hands: ((100.0, 1.0), (100.0, 1.0)),
        hand_averages: (50.0, 50.0),
    };
    let mut b = Breakdowns::default();
    recovery(&mut b, &skill, "Life", (&out, &data), 1.0);
    assert!(
        lines(&b, "LifeLeechAmount")
            .iter()
            .any(|l| l == "Instant Leech Amount (both weapons hit):")
    );
    assert_eq!(
        lines(&b, "LifeLeech"),
        [
            "Over-Time Leech Rate:",
            "80.0 ^8(over-time leech amount)",
            "/ 1.00s ^8(leech duration)",
            "= 80.0 ^8per second",
            "",
            "^8(20.0 instant leech per use is not included in per-second rate)",
        ]
    );
    assert_eq!(
        lines(&b, "LifeLeechGain"),
        [
            "Instant Leech:",
            "= 20.0",
            "",
            "Over-Time Leech:",
            "80.0 ^8(over-time leech amount)",
            "= 80.0",
            "",
            "Gain on Hit:",
            "= 10.0",
            "",
            "Total Recovery per Hit:",
            "20.0 ^8(instant leech)",
            "+ 80.0 ^8(over-time leech)",
            "+ 10.0 ^8(gain on hit)",
            "= 110.0 ^8per hit",
        ]
    );
}
