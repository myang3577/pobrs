//! Parser tests for wordings of unique items, keystones, and granted skills.

use pob_core::mod_db::{ModFlags, ModTag, ModType, ModValue};
use pob_core::mod_parser::tags::percent_stat;
use pob_poe2::mod_parser::keystone_mods;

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

#[test]
fn trarthan_ingenuity_is_a_keystone_that_lets_grenades_use_martial_weapons() {
    let mods = parse_ok("Trarthan Ingenuity");
    assert_eq!(mods, keystone_mods("Trarthan Ingenuity"));
    assert_eq!(
        (mods[0].name.as_str(), &mods[0].value),
        ("Keystone", &ModValue::Text("Trarthan Ingenuity".to_owned()))
    );
    let grenades = single("You can use Grenade Skills with any Main Hand Martial Weapon");
    assert_eq!(
        (grenades.name.as_str(), grenades.mod_type),
        ("GrenadesUseMainHandMartialWeapon", ModType::Flag)
    );
}

#[test]
fn less_wand_bonuses_are_a_more_modifier() {
    let less = single("50% less bonuses gained from Equipped Wand");
    assert_eq!(
        (less.name.as_str(), less.mod_type, less.value),
        (
            "EffectOfBonusesFromWand",
            ModType::More,
            ModValue::Number(-50.0)
        )
    );
}

#[test]
fn thorns_of_life_has_a_minimum_and_a_maximum_percent() {
    let thorns = |line: &str, (min, max): (f64, f64), extra: &[ModTag]| {
        let mods = parse_ok(line);
        let found: Vec<_> = mods
            .iter()
            .map(|m| (m.name.as_str(), m.flags, m.value.clone()))
            .collect();
        assert_eq!(
            found,
            [
                ("PhysicalMin", ModFlags::THORNS, ModValue::Number(1.0)),
                ("PhysicalMax", ModFlags::THORNS, ModValue::Number(1.0)),
            ],
            "{line}"
        );
        for (m, percent) in mods.iter().zip([min, max]) {
            let mut tags = extra.to_vec();
            tags.push(percent_stat("Life", percent));
            assert_eq!(m.tags, tags, "{line}");
        }
    };
    let range = "Gain Physical Thorns damage equal to 8% - 12% of maximum Life";
    thorns(range, (8.0, 12.0), &[]);
    let shapeshifted = format!("{range} while Shapeshifted");
    thorns(
        &shapeshifted,
        (8.0, 12.0),
        &[ModTag::condition("Shapeshifted")],
    );
}

#[test]
fn a_granted_skill_names_its_skill_and_level() {
    let skill = |line: &str| {
        let m = single(line);
        assert_eq!((m.name.as_str(), m.mod_type), ("ExtraSkill", ModType::List));
        let ModValue::ListEntry(fields) = m.value else {
            return (String::new(), 0.0);
        };
        let name = match fields.get("skillName") {
            Some(ModValue::Text(name)) => name.clone(),
            _ => String::new(),
        };
        let level = fields.get("level").and_then(ModValue::as_number);
        (name, level.unwrap_or_default())
    };
    assert_eq!(
        skill("Grants Skill: Align Fate"),
        ("align fate".to_owned(), 1.0)
    );
    assert_eq!(
        skill("Grants Skill: Level 12 Raise Zombie Skill"),
        ("raise zombie".to_owned(), 12.0)
    );
}
