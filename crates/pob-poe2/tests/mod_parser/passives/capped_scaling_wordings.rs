//! Parser tests for modifiers that scale up to a maximum.

use pob_core::mod_db::{EvalConfig, ModDB, ModFlags, ModStore, ModType};

use crate::{parse_ok, single};

/// Sum of the `INC` modifiers `name` of `line` with the multiplier or stat `var` at `value`.
fn sum_at(line: &str, name: &str, flags: ModFlags, (var, value): (&str, f64)) -> f64 {
    let mut db = ModDB::new();
    db.add_list(&parse_ok(line));
    db.state.set_multiplier(var, value);
    db.state.set_stat(var, value);
    let cfg = EvalConfig {
        flags,
        ..EvalConfig::default()
    };
    db.sum(ModType::Inc, &[name], &cfg)
}

#[test]
fn attack_speed_per_dexterity_stops_at_its_maximum() {
    let line = "1% increased Attack Speed per 20 Dexterity, up to a maximum of 12%";
    let speed = |dex| sum_at(line, "Speed", ModFlags::ATTACK, ("Dex", dex));
    assert_eq!(
        [speed(100.0), speed(239.0), speed(400.0)],
        [5.0, 11.0, 12.0]
    );
}

#[test]
fn enemies_killed_recently_stop_at_their_maximum() {
    let line =
        "2% increased Attack Speed with Swords per Enemy killed Recently, up to a maximum of 20%";
    let sword = ModFlags::ATTACK | ModFlags::SWORD | ModFlags::HIT;
    let speed = |kills| sum_at(line, "Speed", sword, ("EnemyKilledRecently", kills));
    assert_eq!([speed(4.0), speed(15.0)], [8.0, 20.0]);
    let area = "Sword Skills have 3% increased Area of Effect per Enemy killed Recently, up to a maximum of 30%";
    assert_eq!(single(area).flags, ModFlags::SWORD);
    let aoe = |kills| {
        sum_at(
            area,
            "AreaOfEffect",
            ModFlags::SWORD,
            ("EnemyKilledRecently", kills),
        )
    };
    assert_eq!([aoe(5.0), aoe(20.0)], [15.0, 30.0]);
    assert_eq!(
        sum_at(
            area,
            "AreaOfEffect",
            ModFlags::NONE,
            ("EnemyKilledRecently", 5.0)
        ),
        0.0
    );
}

#[test]
fn hazards_triggered_in_the_past_8_seconds_stop_at_their_maximum() {
    let hazards = |line: &str, name: &str, count: f64| {
        sum_at(
            line,
            name,
            ModFlags::NONE,
            ("HazardsTriggeredPast8s", count),
        )
    };
    let damage = "10% increased Damage for each Hazard triggered in the last 8 seconds, up to 50%";
    assert_eq!(
        [
            hazards(damage, "Damage", 3.0),
            hazards(damage, "Damage", 9.0)
        ],
        [30.0, 50.0]
    );
    for (line, name) in [
        (
            "10% increased Life Regeneration rate per Hazard Triggered in the past 8 seconds, up to 30%",
            "LifeRegen",
        ),
        (
            "10% increased Mana Regeneration rate per Hazard Triggered in the past 8 seconds, up to 30%",
            "ManaRegen",
        ),
    ] {
        assert_eq!(
            [hazards(line, name, 2.0), hazards(line, name, 5.0)],
            [20.0, 30.0]
        );
    }
}
