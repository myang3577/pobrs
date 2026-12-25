use pob_build::trade::{TradeItemBase, TradeSlot};
use pob_core::Game;

use super::upgrades::{UpgradeItem, UpgradeOrder, UpgradeOrigin, UpgradeSource, change_text};
use super::{CatalogItem, CharacterLimits, DatabaseFilters, DatabaseKind, SlotRules, item_filter};
use crate::library::SharedItemView;

fn database_item(raw: &str, item_type: &str) -> UpgradeItem {
    let known: [&CatalogItem; 0] = [];
    let shared = SharedItemView {
        id: 1,
        name: String::new(),
        raw: raw.to_owned(),
    };
    let mut item = UpgradeItem::of_shared(&shared, &[], known).item;
    item.item_type = item_type.to_owned();
    UpgradeItem::of_database(DatabaseKind::Unique, item)
}

fn slot(name: &str) -> TradeSlot {
    TradeSlot::Slot(name.to_owned())
}

#[test]
fn a_shared_item_takes_its_type_from_an_item_with_the_same_base() {
    let known = database_item("Rarity: UNIQUE\nAndvarius\nGold Ring", "Ring").item;
    let shared = SharedItemView {
        id: 4,
        name: "Doom Bite, Gold Ring".to_owned(),
        raw: "Rarity: RARE\nDoom Bite\nGold Ring\n+10 to Strength".to_owned(),
    };
    let slots = ["Ring 1".to_owned()];
    let item = UpgradeItem::of_shared(&shared, &slots, [&known]);
    assert_eq!(item.origin, UpgradeOrigin::Shared(4));
    assert_eq!(item.item.name, "Doom Bite");
    assert_eq!(item.item.base_name, "Gold Ring");
    assert_eq!(item.item.item_type, "Ring");
    assert_eq!(item.item.default_slot.as_deref(), Some("Ring 1"));
    assert!(item.fits(SlotRules::of(Game::Poe1, None), &slot("Ring 1")));
    assert!(!item.fits(SlotRules::of(Game::Poe1, None), &slot("Ring 2")));
}

#[test]
fn a_jewel_fits_tree_sockets_and_the_sockets_of_items() {
    let unique = database_item("Rarity: UNIQUE\nEye\nCobalt Jewel", "Jewel");
    let rare = database_item("Rarity: RARE\nEye\nEmerald", "Jewel");
    let abyssal = database_item("Rarity: RARE\nEye\nMurderous Eye Jewel", "Jewel");
    let ring = database_item("Rarity: RARE\nEye\nGold Ring", "Ring");
    let tree = TradeSlot::Socket(7);
    let gear = slot("Body Armour Jewel Socket 1");
    let belt = slot("Belt Abyssal Socket 1");
    let fits = |item: &UpgradeItem| {
        [&tree, &gear, &belt].map(|place| item.fits(SlotRules::of(Game::Poe2, None), place))
    };
    assert_eq!(fits(&unique), [true, false, false]);
    assert_eq!(fits(&rare), [true, true, false]);
    assert_eq!(fits(&abyssal), [true, true, true]);
    assert_eq!(fits(&ring), [false, false, false]);
    assert!(ring.fits(SlotRules::of(Game::Poe2, None), &slot("Ring 2")));
}

#[test]
fn only_poe1_lists_viscera() {
    let viscera = UpgradeSource::Database(DatabaseKind::Viscera);
    assert!(UpgradeSource::lists(Game::Poe1).contains(&viscera));
    assert!(!UpgradeSource::lists(Game::Poe2).contains(&viscera));
}

#[test]
fn the_choices_are_every_source_the_build_the_databases_and_the_trade_site() {
    assert_eq!(
        UpgradeSource::CHOICES.map(UpgradeSource::label),
        [
            "All sources",
            "In this build",
            "Uniques",
            "Rare templates",
            "Trade"
        ]
    );
}

fn trade_base(name: &str, item_type: &str, default_slot: Option<&str>) -> TradeItemBase {
    TradeItemBase {
        name: name.to_owned(),
        base_id: None,
        item_type: item_type.to_owned(),
        default_slot: default_slot.map(str::to_owned),
        weapon_type: None,
    }
}

#[test]
fn a_magic_trade_result_passes_the_filters_of_its_base() {
    let base = trade_base("Iron Hat", "Helmet", Some("Helmet"));
    let raw = "Rarity: MAGIC\nHale Iron Hat of the Brute";
    let item = UpgradeItem::of_trade(raw, &base, "1 chaos".to_owned(), &slot("Helmet")).item;
    assert_eq!(item.name, "Hale Iron Hat of the Brute");
    assert_eq!(item.base_name, "Iron Hat");
    let passes = |item_type: &str, slot: &str| {
        let filters = DatabaseFilters {
            item_type: item_type.to_owned(),
            slot: slot.to_owned(),
            ..DatabaseFilters::default()
        };
        item_filter(
            &filters,
            &CharacterLimits::default(),
            SlotRules::of(Game::Poe1, None),
        )(&item)
    };
    assert!(passes("Helmet", ""));
    assert!(passes("", "Helmet"));
    assert!(!passes("Ring", ""));
}

#[test]
fn a_trade_result_fits_the_place_of_its_search_and_shows_its_price() {
    let trade = |raw: &str, base: &TradeItemBase, place: &TradeSlot| {
        UpgradeItem::of_trade(raw, base, "3 divine".to_owned(), place)
    };
    let gold = trade_base("Gold Ring", "Ring", Some("Ring 1"));
    let ring = trade("Rarity: RARE\nDoom Bite\nGold Ring", &gold, &slot("Ring 2"));
    assert_eq!(ring.origin_text(), "trade, 3 divine");
    assert_eq!(ring.item.item_type, "Ring");
    assert!(ring.fits(SlotRules::of(Game::Poe1, None), &slot("Ring 2")));
    assert!(!ring.fits(SlotRules::of(Game::Poe1, None), &slot("Ring 1")));

    let socket = TradeSlot::Socket(7);
    let cobalt = trade_base("Cobalt Jewel", "Jewel", None);
    let jewel = trade("Rarity: RARE\nEye\nCobalt Jewel", &cobalt, &socket);
    assert!(jewel.fits(SlotRules::of(Game::Poe1, None), &socket));
    assert!(!jewel.fits(SlotRules::of(Game::Poe1, None), &slot("Ring 2")));
}

#[test]
fn a_change_shows_in_percent_or_as_a_difference_from_zero() {
    assert_eq!(change_text(1000.0, 87.0), "+8.7%");
    assert_eq!(change_text(1000.0, -1240.0), "−124.0%");
    assert_eq!(change_text(-200.0, 20.0), "+10.0%");
    assert_eq!(change_text(1000.0, 0.1), "0%");
    assert_eq!(change_text(0.0, 1250.4), "+1,250");
    assert_eq!(change_text(2_000_000.0, 2_779_462.0), "+139.0%");
    assert_eq!(change_text(0.0, 0.0), "0");
}

#[test]
fn a_large_difference_from_zero_has_three_digits_and_a_unit() {
    for (change, text) in [
        (99_999.4, "+99,999"),
        (99_999.5, "+100K"),
        (999_499.0, "+999K"),
        (999_500.0, "+1.00M"),
        (2_779_462.0, "+2.78M"),
        (-27_794_620.0, "−27.8M"),
        (9_996_000.0, "+10.0M"),
        (999_600_000.0, "+1.00B"),
    ] {
        assert_eq!(change_text(0.0, change), text);
    }
}

#[test]
fn a_change_sorts_the_largest_gain_first_and_an_unknown_change_last() {
    let the_loss = database_item("Rarity: UNIQUE\nThe Loss\nGold Ring", "Ring");
    let alpha = database_item("Rarity: UNIQUE\nAlpha\nGold Ring", "Ring");
    let shared = SharedItemView {
        id: 1,
        name: String::new(),
        raw: "Rarity: RARE\nZeta\nGold Ring".to_owned(),
    };
    let owned = UpgradeItem::of_shared(&shared, &[], [] as [&CatalogItem; 0]);
    let mut rows = [
        ("unknown", UpgradeOrder::by_change(&alpha, None)),
        ("loss", UpgradeOrder::by_change(&the_loss, Some(-5.0))),
        ("equal gain", UpgradeOrder::by_change(&alpha, Some(2.0))),
        (
            "equal gain that the player has",
            UpgradeOrder::by_change(&owned, Some(2.0)),
        ),
        ("gain", UpgradeOrder::by_change(&the_loss, Some(9.0))),
    ];
    rows.sort_by(|(_, left), (_, right)| left.compare(right));
    assert_eq!(
        rows.map(|(name, _)| name),
        [
            "gain",
            "equal gain that the player has",
            "equal gain",
            "loss",
            "unknown"
        ]
    );
}

#[test]
fn names_sort_without_their_article() {
    let the_loss = database_item("Rarity: UNIQUE\nThe Loss\nGold Ring", "Ring");
    let moon = database_item("Rarity: UNIQUE\nMoon\nGold Ring", "Ring");
    assert!(
        UpgradeOrder::by_name(&the_loss)
            .compare(&UpgradeOrder::by_name(&moon))
            .is_lt()
    );
}
