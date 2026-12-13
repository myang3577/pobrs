//! Parser tests for wordings that limit a modifier to some skills, targets, or distances.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag, ModType, ModValue, MultiplierThresholdTag};
use pob_core::mod_parser::tags::enemy_condition;

use crate::{single, skill_type_id};

fn skill_type(name: &str) -> ModTag {
    ModTag::SkillType {
        skill_type: skill_type_id(name),
        neg: false,
    }
}

/// The tag of an enemy at most `metres` away.
fn within(metres: f64) -> ModTag {
    ModTag::MultiplierThreshold(MultiplierThresholdTag {
        var: "enemyDistance".to_owned(),
        threshold: Some(metres * 10.0),
        upper: true,
        ..MultiplierThresholdTag::default()
    })
}

#[test]
fn totem_limits_name_ballistae_and_melee_attack_totems() {
    let ballista = single("+1 to Ballista Totem Limit");
    assert_eq!(ballista.name, "ActiveBallistaLimit");
    assert_eq!(ballista.tags, [skill_type("TotemsAreBallistae")]);
    let melee = single("+1 to maximum number of Summoned Totems which use Melee Attacks");
    assert_eq!(
        (melee.name.as_str(), melee.flags),
        ("ActiveTotemLimit", ModFlags::NONE)
    );
    assert_eq!(melee.tags, [skill_type("Melee"), skill_type("Attack")]);
}

#[test]
fn skill_kinds_limit_area_and_reservation() {
    let area = single("8% increased Attack Area of Effect while wielding a Quarterstaff");
    assert_eq!(
        (area.name.as_str(), area.flags),
        ("AreaOfEffect", ModFlags::ATTACK)
    );
    let reservation = single("10% increased Reservation Efficiency of non-Minion Skills");
    assert_eq!(
        reservation.tags,
        [ModTag::SkillType {
            skill_type: skill_type_id("Minion"),
            neg: true
        }]
    );
}

#[test]
fn movement_speed_penalty_applies_to_blocking_or_a_skill_type() {
    for (line, kind) in [
        (
            "10% reduced Movement Speed Penalty while Blocking",
            "ActiveBlock",
        ),
        (
            "5% reduced Movement Speed Penalty from using Cold Skills while moving",
            "Cold",
        ),
        (
            "5% reduced Movement Speed Penalty from using Fire Skills while moving",
            "Fire",
        ),
    ] {
        let m = single(line);
        assert_eq!(
            (m.name.as_str(), m.mod_type),
            ("MovementSpeedPenalty", ModType::Inc)
        );
        assert_eq!(m.tags, [skill_type(kind)], "{line}");
    }
}

#[test]
fn targets_can_be_frozen_or_near() {
    let frozen = single("25% of Cold Damage gained as extra Fire Damage against Frozen targets");
    assert!(frozen.tags.contains(&enemy_condition("Frozen")));
    let near = single("20% increased Damage on targets within 2 metres");
    assert_eq!(near.tags, [within(2.0)]);
    let per_enemy = single("2% increased Damage per Enemy within 3 metres");
    assert_eq!(
        per_enemy.tags,
        [within(3.0), ModTag::multiplier("NearbyEnemies")]
    );
}

#[test]
fn arrows_gain_critical_damage_bonus_with_distance() {
    let m = single(
        "Arrows gain Critical Damage Bonus as they travel farther, up to 50% increased Critical Damage Bonus after 7 metres",
    );
    assert_eq!(
        (m.name.as_str(), m.value, m.keyword_flags),
        (
            "CritMultiplier",
            ModValue::Number(50.0),
            KeywordFlags::ARROW
        )
    );
    assert_eq!(
        m.tags,
        [ModTag::DistanceRamp {
            ramp: vec![(35.0, 0.0), (70.0, 1.0)]
        }]
    );
}
