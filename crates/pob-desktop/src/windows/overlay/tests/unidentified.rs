//! Tests for the price check of an item that is not identified.

use gpui::TestAppContext;

use super::price::{check_price_of, click};

/// An unidentified item with the base `base`.
fn hidden(class: &str, rarity: &str, base: &str) -> String {
    format!(
        "Item Class: {class}\r\nRarity: {rarity}\r\n{base}\r\n--------\r\n\
         Item Level: 84\r\n--------\r\nUnidentified\r\n"
    )
}

#[gpui::test]
fn a_rare_item_gets_a_search_of_its_base(cx: &mut TestAppContext) {
    let ring = hidden("Rings", "Rare", "Ruby Ring");
    let (_overlay, site, mut popup) = check_price_of(&ring, "hidden_rare", Vec::new(), cx);
    let searches = site.searches();
    assert_eq!(searches.len(), 1);
    assert_eq!(searches[0]["query"]["type"], "Ruby Ring");
    for part in ["price-trade-site", "price-listing-0"] {
        assert!(popup.debug_bounds(part).is_some(), "{part}");
    }
}

#[gpui::test]
fn a_unique_item_gets_a_search_after_the_choice_of_its_name(cx: &mut TestAppContext) {
    let belt = hidden("Belts", "Unique", "Leather Belt");
    let (_overlay, site, mut popup) = check_price_of(&belt, "hidden_unique", Vec::new(), cx);
    assert_eq!(site.searches().len(), 0, "a search needs the name");
    assert!(popup.debug_bounds("price-trade-site").is_none());

    click("price-unique-0", &mut popup);
    popup.run_until_parked();
    let searches = site.searches();
    assert_eq!(searches.len(), 1);
    assert_eq!(searches[0]["query"]["name"], "Bear's Girdle");
    assert!(popup.debug_bounds("price-unique-0").is_none());
    assert!(popup.debug_bounds("price-listing-0").is_some());
}

#[gpui::test]
fn a_unique_item_that_is_the_only_one_of_its_base_needs_no_choice(cx: &mut TestAppContext) {
    let talisman = hidden("Amulets", "Unique", "Shield Crab Talisman");
    let (_overlay, site, mut popup) = check_price_of(&talisman, "hidden_only", Vec::new(), cx);
    assert!(popup.debug_bounds("price-unique-0").is_none());
    assert_eq!(site.searches().len(), 1);
}
