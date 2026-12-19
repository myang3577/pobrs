//! Tests for the poe.ninja names of gems and items.

use pob_core::Game;

use super::names::{support_name, unique_item_name};

#[test]
fn adds_the_in_game_suffix_to_a_poe1_support_gem_once() {
    assert_eq!(support_name(Game::Poe1, "Brutality"), "Brutality Support");
    assert_eq!(
        support_name(Game::Poe1, "Awakened Brutality Support"),
        "Awakened Brutality Support"
    );
}

#[test]
fn keeps_the_name_of_a_poe2_support_gem() {
    assert_eq!(support_name(Game::Poe2, "Brutality"), "Brutality");
}

#[test]
fn reads_the_name_line_after_the_rarity_line_of_a_unique() {
    assert_eq!(
        unique_item_name("Rarity: UNIQUE\nThe Covenant\nSpidersilk Robe\n+1 to Level").as_deref(),
        Some("The Covenant")
    );
    assert_eq!(
        unique_item_name("Rarity: UNIQUE\n--------\nHeadhunter\nLeather Belt").as_deref(),
        Some("Headhunter")
    );
}

#[test]
fn reads_a_relic_after_an_item_class_line_blank_lines_and_crlf() {
    assert_eq!(
        unique_item_name("Item Class: Rings\r\nRarity: Relic\r\n\r\nKaom's Sign\r\nCoral Ring")
            .as_deref(),
        Some("Kaom's Sign")
    );
}

#[test]
fn ignores_other_rarities() {
    assert_eq!(
        unique_item_name("Rarity: RARE\nDoom Bite\nSteel Ring"),
        None
    );
    assert_eq!(unique_item_name("Steel Ring"), None);
}
