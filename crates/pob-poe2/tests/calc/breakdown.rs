//! Breakdown sources and calculated values for a build with an equipped weapon.

use pob_poe2::calc::{Poe2GameData, calculate_build_with_constants, stat_breakdown};
use serde_json::json;

use crate::common::builders::{mapped_skill, weapon_base};
use crate::common::standard_constants;
use crate::{NO_QUESTS, build, data, tree};

const OTHER_NUMERIC_STATS: &[&str] = &[
    "Str",
    "Dex",
    "Int",
    "Mana",
    "EnergyShield",
    "Armour",
    "Evasion",
    "ColdResist",
    "LightningResist",
    "ChaosResist",
    "BlockChance",
    "MovementSpeedMod",
    "Speed",
    "CritChance",
    "CritMultiplier",
    "Accuracy",
    "TotalDPS",
];

#[test]
fn breakdown_uses_player_and_main_skill_modifiers() -> Result<(), String> {
    let mut tree = tree()?;
    let node = tree
        .nodes
        .iter_mut()
        .find(|node| node.id == 8)
        .ok_or("missing Spirit node")?;
    node.stats.extend([
        "12% increased Melee Damage".to_owned(),
        "95% increased Spell Damage".to_owned(),
    ]);
    let mut data = data()?;
    data.bases.push(
        serde_json::from_value(weapon_base(
            "Practice Mace",
            "One Hand Mace",
            10.0,
            5.0,
            1.2,
            None,
        ))
        .map_err(|e| e.to_string())?,
    );
    data.skills.push(
        serde_json::from_value(mapped_skill(
            "Melee1HMacePlayer",
            Some(1.0),
            &["Attack", "Melee"],
            &["attack", "melee"],
            &json!([]),
            &json!({}),
        ))
        .map_err(|e| e.to_string())?,
    );
    let data = serde_json::from_value(serde_json::to_value(data).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let items = r#"<Item id="1">Rarity: RARE
Test Mace
Practice Mace
Implicits: 0
7% increased Attack Damage</Item><Item id="2">Rarity: RARE
Test Robe
Test Robe
Implicits: 0
+9 to maximum Life
+17% to Fire Resistance
+10 to Spirit</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/><Slot name="Body Armour" itemId="2"/></ItemSet>"#;
    let config = format!(
        r#"{NO_QUESTS}<Input name="customMods" string="+7 to maximum Life&#10;+40% to Fire Resistance&#10;+5 to Spirit&#10;15% increased Damage&#10;Gain Deflection Rating equal to 50% of Evasion Rating"/>"#
    );
    let doc = build(1, "1,2,5,8", "", items, &config)?;
    let constants = standard_constants()?;
    let input = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: Some(&constants),
    };
    let result = calculate_build_with_constants(&doc, &tree, &data, &constants);
    for &key in OTHER_NUMERIC_STATS {
        let detail = stat_breakdown(&doc, &input, key).ok_or(key)?;
        assert_eq!(result.output.number(key), Some(detail.final_value), "{key}");
    }
    for (key, expected) in [
        ("Spirit", [30.0, 10.0, 5.0]),
        ("Life", [10.0, 9.0, 7.0]),
        ("FireResist", [30.0, 17.0, 40.0]),
        ("AverageDamage", [12.0, 7.0, 15.0]),
    ] {
        let detail = stat_breakdown(&doc, &input, key).ok_or(key)?;
        assert_eq!(result.output.number(key), Some(detail.final_value), "{key}");
        for (prefix, value) in ["Tree:", "Item:", "Config"].into_iter().zip(expected) {
            assert!(
                detail
                    .entries
                    .iter()
                    .any(|entry| entry.source.starts_with(prefix)
                        && Some(entry.value) == Some(value)),
                "{key}: {prefix} {detail:?}"
            );
        }
        assert!(
            detail
                .entries
                .iter()
                .all(|entry| Some(entry.value) != Some(95.0))
        );
    }
    let deflect = stat_breakdown(&doc, &input, "DeflectChance").ok_or("missing deflection")?;
    assert_eq!(
        result.output.number("DeflectChance"),
        Some(deflect.final_value)
    );
    assert!(deflect.entries.iter().any(|entry| entry.source == "Config"
        && entry.mod_name == "EvasionGainAsDeflection"
        && Some(entry.value) == Some(50.0)));
    Ok(())
}
