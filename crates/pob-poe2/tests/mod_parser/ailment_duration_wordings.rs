//! Parser tests for ailment duration and passive point wordings.

use crate::{assert_base, assert_inc};

#[test]
fn ailment_duration_lines_name_the_enemy_or_self_duration() {
    assert_inc(
        "15% increased Chill Duration on Enemies",
        "EnemyChillDuration",
        15.0,
    );
    assert_inc("20% increased Freeze Duration", "EnemyFreezeDuration", 20.0);
    assert_inc(
        "40% reduced Freeze Duration on you",
        "SelfFreezeDuration",
        -40.0,
    );
    assert_inc(
        "10% increased Shock Duration on you",
        "SelfShockDuration",
        10.0,
    );
    assert_inc(
        "30% reduced Ignite Duration on you",
        "SelfIgniteDuration",
        -30.0,
    );
    assert_inc(
        "25% increased Duration of Ignite on you",
        "SelfIgniteDuration",
        25.0,
    );
}

#[test]
fn passive_point_grants_add_extra_points() {
    assert_base("Grants 1 Passive Skill Point", "ExtraPoints", 1.0);
    assert_base("Grants 2 Passive Skill Points", "ExtraPoints", 2.0);
}
