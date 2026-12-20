//! Database lines and the lines that a calculated build gives an item card.

use pob_core::item::card::{CardNode, ItemCard};
use pob_core::item::consumable::{EffectiveStats, StatLine};
use pob_core::item::requirements::{CardBuild, StatState};

use super::tests::{CARD_RAW, computed_card, requirements};
use super::{CardColor, ItemDisplay};

fn database_lines(item: &ItemDisplay) -> Vec<String> {
    item.database
        .iter()
        .map(|line| line.iter().map(|part| part.text.as_str()).collect())
        .collect()
}

#[test]
fn a_database_item_shows_its_variant_league_source_and_upgrades() {
    let item = ItemDisplay::parse(
        "Rarity: UNIQUE\nSoul Taker\nSiege Axe\nVariant: Pre 3.0.0\nVariant: Current\n\
         League: Heist\nSource: Drops from unique{Atziri}\n\
         Upgrade: Upgrades to unique{Soul Ripper} via currency{Vial of the Ghost}\n\
         {variant:1}+10 to Strength\n{variant:2}+20 to Strength",
        None,
    );
    assert_eq!(
        database_lines(&item),
        [
            "Variant: Current (2 variants)",
            "Exclusive to: Heist",
            "Source: Drops from Atziri",
            "Upgrades to Soul Ripper via Vial of the Ghost",
        ]
    );
    assert_eq!(item.database[0][0].color, CardColor::Variant);
    assert_eq!(item.database[2][2].color, CardColor::Unique);
    let lines: Vec<_> = item.explicits.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(lines, ["+20 to Strength"], "the upgrade is no modifier");
}

#[test]
fn a_database_item_with_versions_shows_the_version_and_the_group_variants() {
    let item = ItemDisplay::parse(
        "Rarity: UNIQUE\nX\nRing\nVersion: Pre 3.0\nVersion: Current\nVariant: Fire\n\
         Variant: Cold\n{version:2}{group:1}{variant:1}+1 Fire\n{version:2}{group:1}{variant:2}+1 Cold",
        None,
    );
    assert_eq!(
        database_lines(&item),
        ["Version: Current", "Variants: Fire"]
    );
}

#[test]
fn a_class_line_is_no_requirement() {
    let item = ItemDisplay::parse(
        "Rarity: UNIQUE\nX\nCobalt Jewel\nRequires Class Witch\nRequires Level 20",
        None,
    );
    assert_eq!(requirements(&item), ["Level 20"]);
    assert_eq!(
        item.class_restriction,
        Some(("Witch".to_owned(), StatState::Plain))
    );
}

#[test]
fn the_build_colors_requirements_and_the_class_of_a_card() {
    let card = ItemCard {
        class_restriction: Some("Witch".to_owned()),
        build: Some(CardBuild {
            level: 50,
            class_name: Some("Duelist".to_owned()),
            attributes: [100.0, 0.0, 0.0],
            omni: None,
        }),
        ..computed_card()
    };
    let item = ItemDisplay::parse(CARD_RAW, None).with_card(Some(&card), false);
    let states: Vec<_> = item.requirements.iter().map(|part| part.state).collect();
    assert_eq!(states, [StatState::Unmet, StatState::Plain]);
    assert_eq!(
        item.class_restriction,
        Some(("Witch".to_owned(), StatState::Unmet))
    );
}

#[test]
fn a_card_shows_cluster_nodes_effective_stats_and_skills() {
    let card = ItemCard {
        cluster_nodes: vec![CardNode {
            name: "Feed the Fury".to_owned(),
            stats: vec!["10% increased Attack Speed".to_owned()],
        }],
        effective: Some(EffectiveStats {
            heading: "Effective flask stats:".to_owned(),
            lines: vec![StatLine::markup("^8Flask uptime: ^7100%")],
        }),
        ..computed_card()
    };
    let item = ItemDisplay::parse(CARD_RAW, None).with_card(Some(&card), false);
    assert_eq!(item.cluster_nodes, card.cluster_nodes);
    assert_eq!(item.effective, card.effective);
}

#[test]
fn a_card_shows_the_flavour_text_that_the_calculation_gives() {
    assert_eq!(
        ItemDisplay::parse(CARD_RAW, None).flavour,
        Vec::<String>::new()
    );
    let card = ItemCard {
        flavour: vec!["A token from the sea".to_owned()],
        ..computed_card()
    };
    let item = ItemDisplay::parse(CARD_RAW, None).with_card(Some(&card), false);
    assert_eq!(item.flavour, card.flavour);
}

#[test]
fn a_card_gives_the_type_line_and_more_badges() {
    assert_eq!(ItemDisplay::parse(CARD_RAW, None).type_line, None);
    let card = ItemCard {
        type_line: Some("Vaal Quarterstaff".to_owned()),
        badge_markers: vec!["Mutated".to_owned()],
        ..computed_card()
    };
    let item = ItemDisplay::parse(CARD_RAW, None).with_card(Some(&card), false);
    assert_eq!(item.type_line.as_deref(), Some("Vaal Quarterstaff"));
    assert_eq!(item.badge_markers, ["Mutated"]);
    let again = item.with_card(Some(&card), false);
    assert_eq!(again.badge_markers, ["Mutated"]);
}
