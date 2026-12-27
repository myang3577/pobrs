//! Searches of similar items with a small trade data.

use pob_build::trade::{TradeData, TradeItemCategory, TradeStatus};
use pob_core::Game;
use pob_core::item::card::{CardLine, CardLineKind, CardSection, ItemCard};
use serde_json::{Value, json};

use super::matching::StatIndex;
use super::price_check::PriceCheck;
use super::{SimilarItem, SimilarKind};
use crate::views::items::clipboard::game_item::GameItem;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const LIFE: &str = "explicit.stat_3299347043";

fn trade_stats() -> Result<StatIndex, serde_json::Error> {
    let trade: TradeData = serde_json::from_value(json!({
        "game": "poe1",
        "upstream_commit": "test",
        "query_mods": {},
        "pseudo_stats": [],
        "stats": [
            { "types": ["crafted", "explicit", "implicit"], "stats": [
                ["stat_3299347043", "+# to maximum Life"],
            ] },
            { "types": ["explicit"], "stats": [
                ["stat_1", "#% increased Mana Cost of Skills"],
                ["stat_2", "Adds # to # Fire Damage"],
                ["stat_3", "Adds # to # Fire Damage (Local)"],
            ] },
            { "types": ["enchant"], "stats": [["stat_9|123", "Allocates Heavy Buffer"]] },
        ],
        "wordings": [
            { "stat": "stat_1", "text": "#% reduced Mana Cost of Skills", "negated": true },
        ],
        "currency_names": {},
    }))?;
    Ok(StatIndex::new(&trade))
}

fn line(section: CardSection, kind: CardLineKind, text: &str) -> CardLine {
    CardLine {
        section,
        kind,
        text: text.to_owned(),
        range_text: text.to_owned(),
        supported: true,
        disabled: false,
        source: None,
        note: None,
    }
}

fn card(lines: Vec<CardLine>) -> ItemCard {
    ItemCard {
        lines,
        ..ItemCard::default()
    }
}

fn helmet() -> Result<SimilarItem, Box<dyn std::error::Error>> {
    let explicit = |text| line(CardSection::Explicit, CardLineKind::Explicit, text);
    let card = card(vec![
        line(
            CardSection::Enchant,
            CardLineKind::Enchant,
            "Allocates Heavy Buffer",
        ),
        line(
            CardSection::Implicit,
            CardLineKind::Implicit,
            "+10 to maximum Life",
        ),
        explicit("+40 to maximum Life"),
        line(
            CardSection::Explicit,
            CardLineKind::Fractured,
            "+30 to maximum Life",
        ),
        line(
            CardSection::Explicit,
            CardLineKind::Crafted,
            "+20 to maximum Life",
        ),
        explicit("10% reduced Mana Cost of Skills"),
        explicit("Adds 5 to 15 Fire Damage"),
        explicit("Has a Strange Glow"),
    ]);
    let category = TradeItemCategory {
        query: "armour.helmet",
        label: "Helmet".to_owned(),
        base: "Iron Hat".to_owned(),
    };
    Ok(SimilarItem::new(
        Game::Poe1,
        "Rarity: RARE\nDoom Crown\nIron Hat",
        &card,
        Some(category),
        &[],
        &trade_stats()?,
    ))
}

#[test]
fn mods_find_their_trade_stats_and_sum_one_stat() -> TestResult {
    let item = helmet()?;
    let found: Vec<(SimilarKind, Vec<&str>, Option<f64>, bool)> = item
        .mods
        .iter()
        .map(|entry| {
            let ids = entry.ids.iter().map(String::as_str).collect();
            (entry.kind, ids, entry.value, entry.invert)
        })
        .collect();
    assert_eq!(
        found,
        [
            (
                SimilarKind::Enchant,
                vec!["enchant.stat_9|123"],
                None,
                false
            ),
            (
                SimilarKind::Implicit,
                vec!["implicit.stat_3299347043"],
                Some(10.0),
                false
            ),
            (SimilarKind::Explicit, vec![LIFE], Some(70.0), false),
            (
                SimilarKind::Explicit,
                vec!["crafted.stat_3299347043"],
                Some(20.0),
                false
            ),
            (
                SimilarKind::Explicit,
                vec!["explicit.stat_1"],
                Some(10.0),
                true
            ),
            (
                SimilarKind::Explicit,
                vec!["explicit.stat_2", "explicit.stat_3"],
                Some(10.0),
                false
            ),
            (SimilarKind::Explicit, vec![], None, false),
        ]
    );
    assert_eq!(item.mods[2].lines.len(), 2);
    Ok(())
}

#[test]
fn the_query_has_the_chosen_filters() -> TestResult {
    let item = helmet()?;
    let mut choices = item.choices();
    choices.status = TradeStatus::Securable;
    choices.base_type = true;
    choices.item_level.min = Some(84.0);
    for index in [0, 2, 4, 5] {
        choices.mods[index].on = true;
    }
    let query = item.query(&choices);
    assert_eq!(query["status"]["option"], "securable");
    assert_eq!(query["type"], "Iron Hat");
    assert_eq!(
        query["filters"]["type_filters"]["filters"]["category"]["option"],
        "armour.helmet"
    );
    assert_eq!(
        query["filters"]["misc_filters"]["filters"]["ilvl"],
        json!({ "min": 84.0 })
    );
    let and = &query["stats"][0]["filters"];
    assert_eq!(and[0], json!({ "id": "enchant.stat_9|123" }));
    assert_eq!(and[1], json!({ "id": LIFE, "value": { "min": 70.0 } }));
    // 10% reduced is at most -10% increased.
    assert_eq!(
        and[2],
        json!({ "id": "explicit.stat_1", "value": { "max": -10.0 } })
    );
    let count = &query["stats"][1];
    assert_eq!(count["type"], "count");
    assert_eq!(count["filters"].as_array().map(Vec::len), Some(2));
    Ok(())
}

/// `PoE` 2 has the item level among the filters of the item type.
#[test]
fn both_searches_of_a_game_send_the_item_level_in_one_place() -> TestResult {
    let text = "Item Class: Rings\nRarity: Rare\nGale Loop\nRuby Ring\n--------\n\
                Item Level: 84\n--------\n+90 to maximum Life";
    let copied = GameItem::read(text, None).ok_or("not an item")?;
    for (game, group, other) in [
        (Game::Poe1, "misc_filters", "type_filters"),
        (Game::Poe2, "type_filters", "misc_filters"),
    ] {
        let mut check = PriceCheck::new(game, &copied, &trade_stats()?, None);
        for filter in &mut check.filters {
            filter.on = filter.text == "Item level";
            filter.min = Some(84.0);
        }
        let item = SimilarItem::new(
            game,
            "Rarity: RARE\nGale Loop\nRuby Ring",
            &card(Vec::new()),
            None,
            &[],
            &trade_stats()?,
        );
        let mut choices = item.choices();
        choices.item_level.min = Some(84.0);
        for query in [check.query(), item.query(&choices)] {
            let filters = &query["filters"];
            assert_eq!(filters[group]["filters"]["ilvl"], json!({ "min": 84.0 }));
            assert_eq!(filters[other]["filters"].get("ilvl"), None, "{game}");
        }
    }
    Ok(())
}

#[test]
fn a_unique_is_found_by_its_known_name() -> TestResult {
    let uniques = ["Goldrim".to_owned()];
    let item = SimilarItem::new(
        Game::Poe1,
        "Rarity: UNIQUE\nFoulborn Goldrim\nLeather Cap",
        &card(Vec::new()),
        None,
        &uniques,
        &trade_stats()?,
    );
    let query = item.query(&item.choices());
    assert_eq!(query["name"], "Goldrim");
    assert_eq!(query["type"], "Leather Cap");
    assert_eq!(
        query["filters"]["misc_filters"]["filters"]["foulborn_item"]["option"],
        "true"
    );
    let unknown: Value = SimilarItem::new(
        Game::Poe1,
        "Rarity: UNIQUE\nNew Unique\nLeather Cap",
        &card(Vec::new()),
        None,
        &uniques,
        &trade_stats()?,
    )
    .query(&item.choices());
    assert!(unknown.get("name").is_none());
    Ok(())
}

#[test]
fn a_magic_item_searches_its_resolved_base() -> TestResult {
    let category = TradeItemCategory {
        query: "accessory.ring",
        label: "Ring".to_owned(),
        base: "Steel Ring".to_owned(),
    };
    let raw = "Rarity: MAGIC\nSteel Ring of Fire";
    let item = SimilarItem::new(
        Game::Poe1,
        raw,
        &card(Vec::new()),
        Some(category),
        &[],
        &trade_stats()?,
    );
    assert_eq!(item.base_type.as_deref(), Some("Steel Ring"));
    let mut choices = item.choices();
    choices.base_type = true;
    assert_eq!(item.query(&choices)["type"], "Steel Ring");
    // Without a known base, the search has no base filter.
    let unknown = SimilarItem::new(
        Game::Poe1,
        raw,
        &card(Vec::new()),
        None,
        &[],
        &trade_stats()?,
    );
    assert_eq!(unknown.base_type, None);
    assert!(unknown.query(&choices).get("type").is_none());
    Ok(())
}
