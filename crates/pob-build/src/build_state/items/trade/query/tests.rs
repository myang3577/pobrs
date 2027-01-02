use serde_json::json;

use super::*;
use crate::trade::{TradePriceFilter, TradeStatus};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn weight(trade_id: &str, weight: f64, mean_stat_diff: f64) -> TradeModWeight {
    TradeModWeight {
        trade_id: trade_id.to_owned(),
        weight,
        mean_stat_diff,
        invert: false,
    }
}

fn forty_weights() -> Vec<TradeModWeight> {
    (1..=40)
        .map(|index| {
            weight(
                &format!("explicit.stat_{index}"),
                1.0,
                f64::from(41 - index),
            )
        })
        .collect()
}

fn query(
    game: Game,
    weights: &[TradeModWeight],
    options: &TradeQueryOptions,
) -> Result<Value, BuildError> {
    category_query(game, "accessory.ring", weights, options)
}

fn category_query(
    game: Game,
    category: &str,
    weights: &[TradeModWeight],
    options: &TradeQueryOptions,
) -> Result<Value, BuildError> {
    let target = QueryTarget {
        kind: QueryKind::Category(category),
        min_weight: 12.5,
        weights,
    };
    build_query(game, &target, options)
}

fn weighted_count(query: &Value) -> usize {
    query["stats"][0]["filters"].as_array().map_or(0, Vec::len)
}

#[test]
fn counts_the_option_filters_against_the_complexity_limit() -> TestResult {
    let options = TradeQueryOptions {
        include_mirrored: false,
        sockets: Some(6),
        links: Some(6),
        ..TradeQueryOptions::default()
    };
    let found = query(Game::Poe1, &forty_weights(), &options)?;
    assert_eq!(weighted_count(&found), 31);
    assert_eq!(
        found["filters"]["socket_filters"],
        json!({ "disabled": false, "filters": { "sockets": { "min": 6, "max": 6 }, "links": { "min": 6, "max": 6 } } })
    );
    assert_eq!(
        found["filters"]["misc_filters"]["filters"]["mirrored"],
        json!(false)
    );
    // Account searches also work without a maximum price.
    let options = TradeQueryOptions {
        account: Some("ExampleAccount".to_owned()),
        max_level: Some(80),
        links: Some(5),
        ..TradeQueryOptions::default()
    };
    let found = query(Game::Poe1, &forty_weights(), &options)?;
    assert_eq!(
        found["filters"]["trade_filters"]["filters"]["account"],
        json!({ "input": "ExampleAccount" })
    );
    assert_eq!(
        found["filters"]["req_filters"]["filters"]["lvl"],
        json!({ "max": 80 })
    );
    assert_eq!(
        found["filters"]["socket_filters"]["filters"],
        json!({ "links": { "min": 5, "max": 5 } })
    );
    assert_eq!(found["filters"].get("misc_filters"), None);
    assert_eq!(weighted_count(&found), 31);
    Ok(())
}

#[test]
fn writes_the_weighted_search_of_the_trade_site() -> TestResult {
    let options = TradeQueryOptions {
        status: TradeStatus::Online,
        price: Some(TradePriceFilter {
            max: Some(5.0),
            currency: Some("divine".to_owned()),
        }),
        required_mods: vec![TradeStatFilter {
            trade_id: "explicit.stat_1".to_owned(),
            min: Some(10.0),
        }],
        blocked_mods: vec![TradeStatFilter {
            trade_id: "explicit.stat_2".to_owned(),
            min: None,
        }],
        ..TradeQueryOptions::default()
    };
    let weights = [TradeModWeight {
        invert: true,
        ..weight("explicit.stat_3", 2.5, 10.0)
    }];
    let found = query(Game::Poe1, &weights, &options)?;
    assert_eq!(
        found,
        json!({
            "filters": {
                "type_filters": { "filters": { "category": { "option": "accessory.ring" }, "rarity": { "option": "nonunique" } } },
                "trade_filters": { "filters": { "price": { "option": "divine", "max": 5.0 } } },
            },
            "status": { "option": "online" },
            "stats": [
                { "type": "weight", "value": { "min": 12.5 }, "filters": [{ "id": "explicit.stat_3", "value": { "weight": -2.5 } }] },
                { "type": "and", "filters": [{ "id": "explicit.stat_1", "value": { "min": 10.0 } }] },
                { "type": "not", "filters": [{ "id": "explicit.stat_2", "value": {} }] },
            ],
        })
    );
    Ok(())
}

#[test]
fn poe1_uses_pseudo_stats_for_single_and_hybrid_resistances() -> TestResult {
    let cold_and_fire = hash_stats(&["fire_and_cold_damage_resistance_%"]);
    let weights = [
        weight("explicit.stat_3372524247", 2.0, 30.0),
        weight(&format!("explicit.stat_{cold_and_fire}"), 3.0, 25.0),
        weight("implicit.stat_3372524247", 4.0, 20.0),
        weight("explicit.stat_2901986750", 5.0, 15.0),
        weight("explicit.stat_1", 1.0, 10.0),
    ];
    let options = TradeQueryOptions::default();
    let ids = |found: &Value| -> Vec<(String, f64)> {
        found["stats"][0]["filters"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|filter| {
                let id = filter["id"].as_str().unwrap_or_default().to_owned();
                (id, filter["value"]["weight"].as_f64().unwrap_or_default())
            })
            .collect()
    };
    let found = query(Game::Poe1, &weights, &options)?;
    assert_eq!(
        ids(&found),
        [
            ("pseudo.pseudo_total_fire_resistance".to_owned(), 4.0),
            ("explicit.stat_1".to_owned(), 1.0),
        ]
    );
    let found = query(Game::Poe2, &weights, &options)?;
    assert_eq!(ids(&found).len(), 5);
    Ok(())
}

#[test]
fn poe2_filters_the_lowest_number_of_augment_sockets() -> TestResult {
    let options = TradeQueryOptions {
        sockets: Some(2),
        links: Some(6),
        ..TradeQueryOptions::default()
    };
    let found = query(Game::Poe2, &forty_weights(), &options)?;
    assert_eq!(
        found["filters"]["equipment_filters"],
        json!({ "disabled": false, "filters": { "rune_sockets": { "min": 2 } } })
    );
    assert_eq!(found["filters"].get("socket_filters"), None);
    Ok(())
}

#[test]
fn poe2_filters_minimum_runic_ward_against_complexity_limit() -> TestResult {
    let weights = forty_weights();
    let run_in = |category, game, sockets, min_ward| {
        category_query(
            game,
            category,
            &weights,
            &TradeQueryOptions {
                min_ward,
                sockets,
                ..TradeQueryOptions::default()
            },
        )
    };
    let run = |game, sockets, min_ward| run_in("armour.chest", game, sockets, min_ward);
    let base = run(Game::Poe2, None, None)?;
    let ward_only = run(Game::Poe2, None, Some(150))?;
    assert_eq!(
        ward_only["filters"]["equipment_filters"],
        json!({ "disabled": false, "filters": { "ward": { "min": 150 } } })
    );
    // The filter and its group take the complexity of two stat filters.
    assert_eq!(weighted_count(&ward_only), weighted_count(&base) - 2);

    let combined = run(Game::Poe2, Some(2), Some(200))?;
    assert_eq!(
        combined["filters"]["equipment_filters"],
        json!({ "disabled": false, "filters": { "rune_sockets": { "min": 2 }, "ward": { "min": 200 } } })
    );
    assert_eq!(
        run(Game::Poe2, None, Some(0))?["filters"].get("equipment_filters"),
        None
    );
    assert_eq!(
        run(Game::Poe1, None, Some(150))?["filters"].get("equipment_filters"),
        None
    );
    for category in [
        "armour.targe",
        "armour.towershield",
        "armour.crestshield",
        "armour.buckler",
        "armour.focus",
    ] {
        let found = run_in(category, Game::Poe2, None, Some(150))?;
        assert_eq!(
            found["filters"]["equipment_filters"]["filters"]["ward"]["min"],
            150
        );
    }
    // A ring has no Runic Ward, so the filter would find nothing.
    assert_eq!(
        run_in("accessory.ring", Game::Poe2, None, Some(150))?["filters"].get("equipment_filters"),
        None
    );
    Ok(())
}

#[test]
fn poe2_fills_the_complexity_limit_and_leaves_room_for_a_price() -> TestResult {
    // 250 - 20 - 40 (weighted) - 2 * 5 (and, not) - 15 (category and rarity) - 5 (price) = 160.
    let found = query(Game::Poe2, &forty_weights(), &TradeQueryOptions::default())?;
    assert_eq!(weighted_count(&found), 32);
    let account = TradeQueryOptions {
        account: Some("ExampleAccount".to_owned()),
        ..TradeQueryOptions::default()
    };
    let found = query(Game::Poe2, &forty_weights(), &account)?;
    assert_eq!(weighted_count(&found), 1);
    Ok(())
}

#[test]
fn a_currency_without_a_maximum_filters_the_price() -> TestResult {
    let price_of = |max, currency: Option<&str>| {
        let options = TradeQueryOptions {
            price: Some(TradePriceFilter {
                max,
                currency: currency.map(str::to_owned),
            }),
            ..TradeQueryOptions::default()
        };
        query(Game::Poe2, &forty_weights(), &options)
            .map(|found| found["filters"]["trade_filters"]["filters"]["price"].clone())
    };
    assert_eq!(
        price_of(None, Some("exalted_divine"))?,
        json!({ "option": "exalted_divine" })
    );
    assert_eq!(price_of(Some(3.0), None)?, json!({ "max": 3.0 }));
    assert_eq!(price_of(Some(0.0), None)?, Value::Null);
    Ok(())
}

#[test]
fn a_search_without_weights_is_an_error() {
    let found = query(Game::Poe1, &[], &TradeQueryOptions::default());
    assert!(matches!(found, Err(BuildError::InvalidInput(_))));
}

#[test]
fn a_unique_search_names_the_unique_and_its_base() -> TestResult {
    let weights = forty_weights();
    let unique = |category| QueryTarget {
        kind: QueryKind::Unique {
            name: "Megalomaniac",
            base_type: Some("Medium Cluster Jewel"),
            category,
        },
        min_weight: 1.0,
        weights: &weights,
    };
    let options = TradeQueryOptions::default();
    let found = build_query(Game::Poe1, &unique(None), &options)?;
    assert_eq!(found["name"], "Megalomaniac");
    assert_eq!(found["type"], "Medium Cluster Jewel");
    assert!(found["filters"].get("type_filters").is_none());
    // The name and the base take the complexity of one stat filter.
    let category = build_query(Game::Poe1, &query_target_of(&weights), &options)?;
    assert_eq!(weighted_count(&found), weighted_count(&category) - 1);
    let found = build_query(Game::Poe1, &unique(Some("jewel")), &options)?;
    assert_eq!(
        found["filters"]["type_filters"]["filters"]["rarity"]["option"],
        "unique"
    );
    Ok(())
}

fn query_target_of(weights: &[TradeModWeight]) -> QueryTarget<'_> {
    QueryTarget {
        kind: QueryKind::Category("jewel"),
        min_weight: 1.0,
        weights,
    }
}
