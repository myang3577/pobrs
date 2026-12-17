use pob_app::{RuneOption, RuneSlotOption, TaggedModLine};
use pob_core::Game;

use crate::views::items::crafting::properties::{
    chosen_influences, clamp_quality, full_catalyst_quality, modifier_rows, rune_entries,
};

#[test]
fn keeps_two_different_influences_in_drop_down_order() {
    let picked = vec!["Shaper".to_owned()];
    assert_eq!(chosen_influences(&picked, 1, "Elder"), ["Shaper", "Elder"]);
    assert_eq!(chosen_influences(&picked, 1, "Shaper"), ["Shaper"]);
    assert_eq!(chosen_influences(&picked, 0, ""), Vec::<String>::new());
}

#[test]
fn clamps_a_quality_box_to_whole_numbers_in_range() {
    assert_eq!(clamp_quality("25", 30), Some(25));
    assert_eq!(clamp_quality("45.7", 30), Some(30));
    assert_eq!(clamp_quality("-3", 30), Some(0));
    assert_eq!(clamp_quality(" ", 30), None);
    assert_eq!(clamp_quality("x", 30), None);
}

#[test]
fn fills_a_new_catalyst_and_a_poe2_breach_ring_to_their_quality() {
    assert_eq!(full_catalyst_quality(Game::Poe1, "Breach Ring"), 20);
    assert_eq!(full_catalyst_quality(Game::Poe2, "Breach Ring"), 50);
    assert_eq!(full_catalyst_quality(Game::Poe2, "Gold Ring"), 20);
}

#[test]
fn keeps_an_imported_or_incompatible_rune_so_it_can_be_cleared() {
    let catalog = [RuneOption {
        name: "Desert Rune".to_owned(),
        slots: vec![RuneSlotOption {
            slot: "weapon".to_owned(),
            kind: "Rune".to_owned(),
            lines: vec!["Adds 7 to 11 Fire Damage".to_owned()],
            bonded: Vec::new(),
        }],
    }];
    let compatible = ["Desert Rune".to_owned(), "Glacial Rune".to_owned()];
    let labels: Vec<String> = rune_entries(Some("Old Rune"), &compatible, &catalog)
        .into_iter()
        .map(|(label, _)| label)
        .collect();
    assert_eq!(
        labels,
        [
            "None",
            "Old Rune (incompatible / imported)",
            "Desert Rune — Adds 7 to 11 Fire Damage",
            "Glacial Rune"
        ]
    );
    assert_eq!(
        rune_entries(Some("Desert Rune"), &compatible, &catalog).len(),
        3
    );
}

#[test]
fn lists_the_crafted_crucible_and_custom_modifiers_with_their_index() {
    let line = |tag: &str, text: &str| TaggedModLine {
        tag: tag.to_owned(),
        text: text.to_owned(),
    };
    let rows = modifier_rows(&[
        line("explicit", "+10 to Strength"),
        line("crafted", "+20 to Dexterity"),
        line("crucible", "Adds 2 to 6 Physical Damage"),
        line("custom", "+5% to Fire Resistance"),
    ]);
    let found: Vec<(usize, &str)> = rows.iter().map(|row| (row.index, row.label)).collect();
    assert_eq!(found, [(1, "Crafted:"), (2, "Crucible:"), (3, "Custom:")]);
}
