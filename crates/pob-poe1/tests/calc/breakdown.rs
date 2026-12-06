//! Breakdown sources and their agreement with the main calculation.

use pob_poe1::calc::{Poe1GameData, calculate_build_with_constants, stat_breakdown};

use crate::calc::fixtures::START_NODE;
use crate::{Gear, Node, Spec, TestResult, build_xml, constants, data, item, tree};

const OTHER_NUMERIC_STATS: &[&str] = &[
    "Dex",
    "Int",
    "Mana",
    "EnergyShield",
    "Armour",
    "Evasion",
    "Ward",
    "ColdResist",
    "LightningResist",
    "ChaosResist",
    "BlockChance",
    "SpellBlockChance",
    "SpellSuppressionChance",
    "MovementSpeedMod",
    "Speed",
    "CritChance",
    "CritMultiplier",
    "Accuracy",
    "AverageDamage",
];

#[test]
fn breakdown_reports_active_tree_item_config_and_skill_modifiers() -> TestResult {
    let passive = Node(
        2,
        "Might",
        "normal",
        &[
            "+10 to Strength",
            "+20 to maximum Life",
            "+30% to Fire Resistance",
            "12% increased Melee Damage",
            "95% increased Spell Damage",
        ],
    );
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &["Quality: 0"]),
        },
        Gear {
            slot: "Body Armour",
            text: item(
                "Plate Vest",
                &[
                    "+9 to Strength",
                    "+15 to maximum Life",
                    "+18% to Fire Resistance",
                    "7% increased Global Physical Damage",
                ],
            ),
        },
    ];
    let spec = Spec {
        nodes: &[2],
        gear: &gear,
        skill: true,
        gems: r#"<Gem nameSpec="Brutality" level="1" enabled="true"/>"#,
        config: &[
            r#"<Input name="customMods" string="+7 to Strength&#10;+11 to maximum Life&#10;+40% to Fire Resistance&#10;5% increased Damage"/>"#,
        ],
        ..Spec::default()
    };
    let build = build_xml(&spec)?;
    let tree = tree(&[START_NODE, passive])?;
    let data = data()?;
    let constants = constants()?;
    let input = Poe1GameData {
        tree: &tree,
        data: &data,
        constants: Some(&constants),
    };
    let out = calculate_build_with_constants(&build, &tree, &data, Some(&constants))?;
    for &key in OTHER_NUMERIC_STATS {
        let detail = stat_breakdown(&build, &input, key).ok_or(key)?;
        assert_eq!(out.stats.get(key), Some(&detail.final_value), "{key}");
    }
    for (key, expected) in [
        ("Str", [10.0, 9.0, 7.0]),
        ("Life", [20.0, 15.0, 11.0]),
        ("FireResist", [30.0, 18.0, 40.0]),
        ("TotalDPS", [12.0, 7.0, 5.0]),
    ] {
        let breakdown = stat_breakdown(&build, &input, key).ok_or(key)?;
        assert_eq!(Some(&breakdown.final_value), out.stats.get(key), "{key}");
        for (source, value) in ["Tree:Might", "Item:", "Config:Custom"]
            .into_iter()
            .zip(expected)
        {
            assert!(
                breakdown
                    .entries
                    .iter()
                    .any(|e| e.source.starts_with(source) && Some(e.value) == Some(value)),
                "{key}: {source} {breakdown:?}"
            );
        }
        if key == "TotalDPS" {
            assert_eq!(Some(breakdown.inc_total), Some(35.0));
            assert!(
                breakdown
                    .entries
                    .iter()
                    .any(|e| e.source == "Skill:Brutality"
                        && e.mod_type == "More"
                        && Some(e.value) == Some(30.0))
            );
            assert!(
                breakdown
                    .entries
                    .iter()
                    .all(|e| Some(e.value) != Some(95.0))
            );
        }
    }
    assert!(stat_breakdown(&build, &input, "Invalid").is_none());
    Ok(())
}
