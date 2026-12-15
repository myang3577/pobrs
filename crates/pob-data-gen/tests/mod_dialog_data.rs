//! Tests for enchantment catalogs, vestigial modifiers, and affix stat order in game data.

use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

#[test]
fn loads_poe1_enchantments_vestigial_mods_and_stat_order() -> Result<(), String> {
    let tables = json!({
      "game": "poe1",
      "upstream_commit": "abc123",
      "bases": [],
      "gems": [],
      "skills": [],
      "item_affixes": [
        {"id": "EldritchTest1", "affix_type": "exarch", "source": "eldritch", "affix_name": "",
         "lines": ["+10% to Fire Resistance"], "level": 75, "group": "FireResistance",
         "mod_tags": ["elemental", "fire", "resistance"], "stat_order": [412],
         "weight_keys": ["boots", "default"], "weight_vals": [500, 0]}
      ],
      "enchantments": {
        "sources": [
          {"id": "HARVEST", "label": "Harvest"},
          {"id": "ENDGAME", "label": "Eternal Labyrinth"}
        ],
        "helmet": {
          "Fireball": {
            "ENDGAME": ["40% increased Fireball Damage"]
          }
        },
        "by_type": {
          "Boots": {
            "ENDGAME": ["16% increased Attack and Cast Speed if you've Killed Recently"]
          },
          "Bow": {
            "HARVEST": ["Quality does not increase Physical Damage/1% increased Attack Speed per 8% Quality"]
          }
        }
      },
      "vestigial_mods": [
        {"id": "DivergentMaximumFrenzyChargesUniqueBootsStrDex2",
         "unique_title": "Darkray Vectors",
         "group": "MaximumFrenzyCharges",
         "lines": ["+1 to Maximum Frenzy Charges"],
         "mod_tags": ["frenzy_charge"]}
      ]
    });
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(tables))
        .map_err(|err| err.to_string())?;
    assert_eq!(data.enchantments.sources.len(), 2);
    assert_eq!(data.enchantments.sources[0].id, "HARVEST");
    assert_eq!(
        data.enchantments
            .helmet
            .get("Fireball")
            .and_then(|sources| sources.get("ENDGAME"))
            .map(Vec::as_slice),
        Some(&["40% increased Fireball Damage".to_owned()][..])
    );
    assert_eq!(
        data.enchantments
            .by_type
            .get("Bow")
            .and_then(|sources| sources.get("HARVEST"))
            .map(Vec::as_slice),
        Some(
            &["Quality does not increase Physical Damage/1% increased Attack Speed per 8% Quality"
                .to_owned()][..]
        )
    );
    assert_eq!(data.vestigial_mods.len(), 1);
    assert_eq!(data.vestigial_mods[0].unique_title, "Darkray Vectors");
    assert_eq!(
        data.affix_by_id("EldritchTest1")
            .map(|a| a.stat_order.as_slice()),
        Some(&[412.0][..])
    );
    Ok(())
}
