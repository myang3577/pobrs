//! Tests of the price tables.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_craft::item::CraftItem;
use pob_craft::method::Cost;

use super::{CHAOS_ORB, DIVINE_ORB, PriceSource, PriceTable, PriceUnit, UserPrice, items_for};
use crate::crafting::tests::{TestResult, base, shipped};

const ALCHEMY: &str = "Metadata/Items/Currency/CurrencyUpgradeToRare";

fn user(amount: f64, unit: PriceUnit) -> UserPrice {
    UserPrice { amount, unit }
}

fn exchange() -> PriceTable {
    let mut table = PriceTable::default();
    table.set_exchange_prices(BTreeMap::from([
        (CHAOS_ORB.to_owned(), 0.01),
        (ALCHEMY.to_owned(), 0.002),
        ("bad".to_owned(), f64::NAN),
    ]));
    table
}

fn amount(table: &PriceTable, base_id: &str) -> Option<String> {
    table
        .price(base_id)
        .map(|(amount, _)| table.unit.text(Some(amount)))
}

#[test]
fn a_user_price_wins_over_the_exchange() {
    let mut table = exchange();
    assert_eq!(
        amount(&table, ALCHEMY).as_deref(),
        Some("0.002 Divine Orbs")
    );
    assert!(table.set_user_price(ALCHEMY, Some(user(0.5, PriceUnit::Chaos))));
    assert_eq!(
        amount(&table, ALCHEMY).as_deref(),
        Some("0.005 Divine Orbs")
    );
    assert!(!table.set_user_price(ALCHEMY, Some(user(-1.0, PriceUnit::Chaos))));
    table.unit = PriceUnit::Chaos;
    assert_eq!(table.price(ALCHEMY), Some((0.5, PriceSource::User)));
    assert_eq!(
        amount(&table, DIVINE_ORB).as_deref(),
        Some("100 Chaos Orbs")
    );
    assert_eq!(table.price(CHAOS_ORB), Some((1.0, PriceSource::Unit)));
    assert!(table.set_user_price(ALCHEMY, None));
    assert_eq!(amount(&table, ALCHEMY).as_deref(), Some("0.2 Chaos Orbs"));
    assert_eq!(table.prices().0.len(), 3);
}

#[test]
fn an_unknown_price_makes_an_unknown_total() {
    let line = |base_id: &str, count| Cost {
        base_id: base_id.to_owned(),
        count,
    };
    let table = exchange();
    let total = table.total(&[line(ALCHEMY, 5), line(CHAOS_ORB, 1)]);
    assert_eq!(table.unit.text(total.amount), "0.02 Divine Orbs");
    let total = table.total(&[line(ALCHEMY, 5), line("bad", 1)]);
    assert_eq!(table.unit.text(total.amount), "Unknown");
    assert!(total.missing.contains("bad"));

    let mut empty = PriceTable::default();
    assert_eq!(empty.price(CHAOS_ORB), None);
    empty.set_user_price(ALCHEMY, Some(user(1.0, PriceUnit::Chaos)));
    assert_eq!(empty.price(ALCHEMY), None);
    empty.set_user_price(DIVINE_ORB, Some(user(200.0, PriceUnit::Chaos)));
    assert_eq!(
        amount(&empty, ALCHEMY).as_deref(),
        Some("0.005 Divine Orbs")
    );
}

#[test]
fn lists_the_items_of_the_methods_by_name() -> TestResult {
    let rows = exchange().rows(&*shipped(Game::Poe1)?, "orb alch", None);
    let names: Vec<_> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["Orb of Alchemy"]);
    assert_eq!(rows[0].text, "0.002 Divine Orbs");
    let rows = PriceTable::default().rows(&*shipped(Game::Poe2)?, "alchemy", None);
    assert!(
        rows.iter()
            .any(|row| row.price.is_none() && row.text == "Unknown")
    );
    Ok(())
}

#[test]
fn the_items_for_an_item_are_its_base_and_what_its_methods_use() -> TestResult {
    for (id, base_name, used, unused) in [
        (
            Game::Poe1,
            "Vaal Regalia",
            "Potent Chaotic Resonator",
            "Mirror of Kalandra",
        ),
        (
            Game::Poe2,
            "Sapphire Ring",
            "Omen of Sinistral Erasure",
            "Mirror of Kalandra",
        ),
    ] {
        let game = shipped(id)?;
        let item = CraftItem::new(base(&game, base_name)?, 86);
        let only = items_for(&game, &item);
        let rows = PriceTable::default().rows(&game, "", Some(&only));
        let has = |name: &str| rows.iter().any(|row| row.name == name);
        assert!(has(base_name) && has("Chaos Orb") && has(used));
        assert!(!has(unused));
    }
    Ok(())
}
