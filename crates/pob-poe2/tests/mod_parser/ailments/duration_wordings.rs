//! Parser tests for ailment duration and passive point wordings.

use crate::{assert_base, assert_inc, assert_names};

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

#[test]
fn combined_enemy_ailment_duration_line_names_shock_chill_and_ignite() {
    assert_names(
        "10% increased Duration of Ignite, Shock and Chill on Enemies",
        &[
            "EnemyShockDuration",
            "EnemyChillDuration",
            "EnemyIgniteDuration",
        ],
    );
}

#[test]
fn ailment_chance_wordings_name_shock_freeze_and_generic_chance() {
    assert_inc("12% increased chance to Shock", "EnemyShockChance", 12.0);
    assert_inc("20% increased Freeze Chance", "EnemyFreezeChance", 20.0);
    assert_inc(
        "20% increased chance to inflict Ailments",
        "AilmentChance",
        20.0,
    );
}

#[test]
fn shock_stacking_and_all_damage_wordings_set_flags() {
    assert_names(
        "Targets can be affected by two of your Shocks at the same time",
        &["ShockCanStack", "ShockStacksMax"],
    );
    assert_names(
        "All Damage from Hits Contributes to Shock Chance",
        &[
            "PhysicalCanShock",
            "FireCanShock",
            "ColdCanShock",
            "ChaosCanShock",
        ],
    );
}

#[test]
fn more_stun_buildup_with_critical_hits_requires_a_critical_hit() {
    let m = crate::single("20% more Stun Buildup with Critical Hits");
    assert_eq!(m.name, "EnemyHeavyStunBuildup");
    assert_eq!(m.mod_type, pob_core::mod_db::ModType::More);
    assert_eq!(
        m.tags,
        vec![pob_core::mod_db::ModTag::condition("CriticalStrike")]
    );
}

#[test]
fn presence_damage_contributing_to_ignite_lets_every_other_type_ignite() {
    let result = pob_poe2::mod_parser::parse_mod(
        "All Damage from you and Allies in your Presence contributes to Flammability and Ignite Magnitudes",
    );
    assert!(result.is_complete());
    for (modifier, name) in result.mods.iter().zip([
        "ColdCanIgnite",
        "LightningCanIgnite",
        "ChaosCanIgnite",
        "PhysicalCanIgnite",
    ]) {
        assert_eq!(modifier.name, "ExtraAura");
        let pob_core::mod_db::ModValue::ListEntry(entry) = &modifier.value else {
            panic!("{modifier:?}");
        };
        assert!(matches!(
            entry.get("mod"),
            Some(pob_core::mod_db::ModValue::Text(json)) if json.contains(name)
        ));
    }
}
