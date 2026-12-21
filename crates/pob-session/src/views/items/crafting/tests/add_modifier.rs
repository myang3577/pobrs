use pob_build::AffixSource;
use pob_core::Game;

use super::fixtures::{bench_life, bloodmarked_blind, life, strength};
use crate::views::items::crafting::add_modifier::{
    ModifierSourceId, entry_tag, modifier_entries, modifier_sources,
};

fn labels(game: Game, available: &[AffixSource], crafted: bool) -> Vec<&'static str> {
    modifier_sources(game, available, crafted)
        .iter()
        .map(|source| source.label)
        .collect()
}

#[test]
fn lists_the_poe1_sources_of_the_item_in_upstream_order_then_prefix_suffix_and_custom() {
    let available = [
        AffixSource::Explicit,
        AffixSource::Incursion,
        AffixSource::Master,
        AffixSource::Essence,
    ];
    assert_eq!(
        labels(Game::Poe1, &available, false),
        [
            "Crafting Bench",
            "Essence",
            "Incursion Drop-restricted",
            "Prefix",
            "Suffix",
            "Custom"
        ]
    );
}

#[test]
fn drops_prefix_and_suffix_for_a_crafted_item_and_puts_them_first_in_poe2() {
    let poe1 = [AffixSource::Explicit, AffixSource::Master];
    assert_eq!(
        labels(Game::Poe1, &poe1, true),
        ["Crafting Bench", "Custom"]
    );
    let poe2 = [
        AffixSource::Explicit,
        AffixSource::Emotion,
        AffixSource::Bloodmarked,
        AffixSource::RuneInfluenced,
        AffixSource::Desecrated,
    ];
    assert_eq!(
        labels(Game::Poe2, &poe2, false),
        [
            "Prefix",
            "Suffix",
            "Desecrated",
            "Rune-Influenced",
            "Bloodmarked",
            "Emotion",
            "Custom"
        ]
    );
}

#[test]
fn lists_each_tier_with_the_upstream_label_of_its_source() {
    let groups = [life(), bench_life(), strength()];
    let prefixes: Vec<String> = modifier_entries(ModifierSourceId::Prefix, &groups)
        .into_iter()
        .map(|entry| entry.label)
        .collect();
    assert_eq!(
        prefixes,
        [
            "Athlete's   [+(100-109) to maximum Life]",
            "Virile   [+(70-79) to maximum Life]"
        ]
    );
    let bench: Vec<String> =
        modifier_entries(ModifierSourceId::Craft(AffixSource::Master), &groups)
            .into_iter()
            .map(|entry| entry.label)
            .collect();
    assert_eq!(bench, ["+(45-55) to maximum Life (Prefix)"]);
}

#[test]
fn adds_bench_crafts_as_crafted_lines_and_the_others_as_custom_lines() {
    assert_eq!(entry_tag(&bench_life()), None);
    assert_eq!(entry_tag(&life()).as_deref(), Some("custom"));
}

#[test]
fn lists_bloodmarked_modifiers_by_affix_name_and_keeps_their_fractured_tag() {
    let groups = [life(), bloodmarked_blind()];
    let entries = modifier_entries(ModifierSourceId::Craft(AffixSource::Bloodmarked), &groups);
    let labels: Vec<&str> = entries.iter().map(|entry| entry.label.as_str()).collect();
    assert_eq!(labels, ["of Blood   [Warcries inflict Blind]"]);
    assert_eq!(entry_tag(&bloodmarked_blind()), None);
}
