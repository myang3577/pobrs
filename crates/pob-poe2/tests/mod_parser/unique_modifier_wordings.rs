//! Parser tests for wordings of unique items and keystones.

use pob_core::mod_db::{ModTag, ModType, ModValue};

use crate::{assert_names, parse_ok, single};

#[test]
fn attack_damage_equal_to_maximum_life_takes_any_damage_type() {
    for kind in ["Physical", "Chaos"] {
        let mods = parse_ok(&format!(
            "Attacks have added {kind} damage equal to 3% of maximum Life"
        ));
        let names: Vec<_> = mods.iter().map(|m| m.name.clone()).collect();
        assert_eq!(names, [format!("{kind}Min"), format!("{kind}Max")]);
        for modifier in &mods {
            assert!(
                matches!(&modifier.tags[0], ModTag::PercentStat(tag) if tag.stat == "Life"
                && tag.percent == Some(3.0))
            );
            assert!(matches!(
                &modifier.tags[1],
                ModTag::SkillType { neg: false, .. }
            ));
        }
    }
}

#[test]
fn life_recharge_keeps_energy_shield_recharge_unless_it_is_replaced() {
    assert_names("Life Recharges", &["EnergyShieldRechargeAppliesToLife"]);
    assert_names(
        "Life Recharges instead of Energy Shield",
        &[
            "EnergyShieldRechargeAppliesToLife",
            "NoEnergyShieldRecharge",
        ],
    );
}

#[test]
fn flask_effect_wordings_need_a_flask_effect() {
    let rage = single("No Inherent loss of Rage during effect");
    assert_eq!(rage.name, "InherentRageLossIsPrevented");
    assert_eq!(rage.tags, [ModTag::condition("UsingFlask")]);

    let cost = single(
        "Skills from Corrupted Gems have 30% increased Cost Efficiency during any Flask Effect",
    );
    assert_eq!(
        (cost.name.as_str(), cost.mod_type),
        ("CostEfficiency", ModType::Inc)
    );
    assert_eq!(cost.value, ModValue::Number(30.0));
    assert_eq!(
        cost.tags,
        [
            ModTag::condition("GemCorrupted"),
            ModTag::condition("UsingFlask")
        ]
    );
}

#[test]
fn per_item_with_a_resistance_modifier_is_a_multiplier() {
    let modifier =
        single("+4% to Chaos Resistance per Equipped Item with a Fire Resistance Modifier");
    assert_eq!(modifier.name, "ChaosResist");
    assert_eq!(modifier.tags, [ModTag::multiplier("FireResistModItem")]);
}
