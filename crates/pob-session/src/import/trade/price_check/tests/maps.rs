//! Tests for the map and waystone filters.

use pob_build::trade::TradeData;
use pob_core::Game;
use pob_fixtures::workspace_data_dir;
use serde_json::json;

use super::super::super::matching::StatIndex;
use super::{TestResult, check, check_text, properties};

#[test]
fn the_shipped_data_has_each_map_pseudo_stat() -> TestResult {
    let trade = TradeData::load_from_dir(Game::Poe1, &workspace_data_dir())?;
    let index = StatIndex::new(&trade);
    for text in properties::map_stat_texts() {
        assert!(index.pseudo(&text).is_some(), "{text}");
    }
    Ok(())
}

#[test]
fn a_poe2_waystone_has_monster_rarity_and_effectiveness() -> TestResult {
    let mut waystone = check(Game::Poe2, "waystone_effectiveness")?;
    for name in ["Monster effectiveness", "Monster rarity"] {
        let filter = waystone
            .filters
            .iter_mut()
            .find(|filter| filter.text == name)
            .ok_or(name)?;
        assert!(!filter.on, "{name}");
        filter.on = true;
    }
    assert_eq!(
        waystone.query()["filters"]["map_filters"]["filters"],
        json!({
            "map_tier": { "min": 15, "max": 15 },
            "map_magic_monsters": { "min": 44 },
            "map_rare_monsters": { "min": 23 },
        })
    );
    Ok(())
}

#[test]
fn a_poe1_map_has_atlas_drops_and_more_drops() -> TestResult {
    let mut map = check(Game::Poe1, "map_originator")?;
    for name in ["Atlas drops", "More maps"] {
        let filter = map
            .filters
            .iter_mut()
            .find(|filter| filter.text == name)
            .ok_or(name)?;
        assert!(!filter.on, "{name}");
        filter.on = true;
    }
    let query = map.query();
    assert_eq!(
        query["filters"]["map_filters"]["filters"]["map_bonus"],
        json!({ "min": 52 })
    );
    assert_eq!(
        query["stats"][0]["filters"],
        json!([
            { "id": "pseudo.pseudo_map_more_map_drops", "value": { "min": 35 } },
            { "id": "pseudo.pseudo_map_more_scarab_drops", "value": { "min": 95 } },
        ])
    );

    let currency_and_cards = "Item Class: Maps\nRarity: Rare\nTest Map\nMap (Tier 16)\n--------\n\
                              More Currency: +40% (augmented)\n\
                              More Divination Cards: +25% (augmented)\n--------\nItem Level: 83";
    let check = check_text(Game::Poe1, currency_and_cards)?;
    assert_eq!(
        check.query()["stats"][0]["filters"],
        json!([
            { "id": "pseudo.pseudo_map_more_currency_drops", "value": { "min": 40 } },
            { "id": "pseudo.pseudo_map_more_card_drops", "value": { "min": 25 } },
        ])
    );
    Ok(())
}
