//! The chosen listing and the notes of a row of the trade search.

use pob_build::trade::{TradeItemBase, TradeListingRating};
use pob_trade::{ListedItem, ListingNumbers, Realm, TradeListing};
use serde_json::Value;

use super::Results;
use super::run::COUNT_NOTE;

fn rated(id: &str) -> (TradeListing, TradeListingRating) {
    let listing = TradeListing {
        id: id.to_owned(),
        item_text: String::new(),
        item: ListedItem::default(),
        numbers: ListingNumbers::default(),
        price: None,
        listed_at: None,
        whisper: None,
        seller: String::new(),
        weight: 0.0,
    };
    let rating = TradeListingRating {
        item_text: String::new(),
        base: TradeItemBase {
            name: String::new(),
            base_id: None,
            item_type: String::new(),
            default_slot: None,
            weapon_type: None,
        },
        weight: 0.0,
        changes: Vec::new(),
    };
    (listing, rating)
}

fn results() -> Results {
    Results {
        realm: Realm::Pc,
        league: "Standard".to_owned(),
        body: Value::Null,
        rated: vec![rated("a"), rated("b"), rated("c")],
        order: vec![0, 1, 2],
        chosen: None,
        note: None,
    }
}

fn chosen_id(results: &Results) -> Option<&str> {
    results.chosen().map(|(listing, _)| listing.id.as_str())
}

#[test]
fn new_results_choose_the_first_listing_of_the_sort() {
    let mut results = results();
    results.order = vec![2, 0, 1];
    assert_eq!(chosen_id(&results), Some("c"));
    assert_eq!(results.chosen_position(), 0);
}

#[test]
fn a_new_sort_keeps_the_chosen_listing() {
    let mut results = results();
    results.choose(1);
    assert_eq!(chosen_id(&results), Some("b"));
    results.order = vec![2, 1, 0];
    assert_eq!(chosen_id(&results), Some("b"));
    assert_eq!(results.chosen_position(), 1);
    results.order = vec![1, 0, 2];
    assert_eq!(results.chosen_position(), 0);
}

#[test]
fn the_note_without_a_login_has_single_spaces() {
    assert!(!COUNT_NOTE.contains("  "), "{COUNT_NOTE}");
    assert!(COUNT_NOTE.contains("signed in, so these results"));
}
