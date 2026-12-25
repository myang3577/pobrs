//! Parser tests for thresholds from energy shield and for the support colors of Gemling skills.

use pob_core::mod_db::{ModTag, ModType, ModValue};
use pob_core::mod_parser::tags::percent_stat;

use crate::{parse_ok, single};

#[test]
fn a_share_of_energy_shield_adds_to_a_threshold() {
    for (line, name, value, tags) in [
        (
            "Add 8% of maximum Energy Shield to your Stun Threshold",
            "StunThresholdFromEnergyShield",
            8.0,
            vec![],
        ),
        (
            "Add 12% of maximum Energy Shield to your Ailment Threshold",
            "AilmentThresholdFromEnergyShield",
            12.0,
            vec![],
        ),
        (
            "Add 50% of maximum Energy Shield to your Freeze Threshold",
            "FreezeThreshold",
            1.0,
            vec![percent_stat("EnergyShield", 50.0)],
        ),
    ] {
        let m = single(line);
        assert_eq!(
            (m.name.as_str(), m.mod_type, &m.value),
            (name, ModType::Base, &ModValue::Number(value)),
            "{line}"
        );
        assert_eq!(m.tags, tags, "{line}");
    }
}

#[test]
fn the_majority_support_color_grants_an_ailment_immunity() {
    let header = "Gain immunity to an Elemental Ailment if you have more Socketed Support Gems of one colour than any other:";
    assert_eq!(parse_ok(header), []);
    for (line, name, color) in [
        ("Red: Ignite", "IgniteImmune", "Red"),
        ("Green: Shock", "ShockImmune", "Green"),
        ("Blue: Chill", "ChillImmune", "Blue"),
    ] {
        let m = single(line);
        assert_eq!(
            (m.name.as_str(), m.mod_type),
            (name, ModType::Flag),
            "{line}"
        );
        let condition = format!("Majority{color}SocketedSupports");
        assert_eq!(m.tags, [ModTag::condition(&condition)], "{line}");
    }
}

#[test]
fn most_numerous_blue_supports_lower_every_cost() {
    let m = single("Blue: Skills have 30% less cost");
    assert_eq!(
        (m.name.as_str(), m.mod_type, m.value),
        ("Cost", ModType::More, ModValue::Number(-30.0))
    );
    assert_eq!(
        m.tags,
        [ModTag::condition("MostNumerousBlueSocketedSupports")]
    );
}
