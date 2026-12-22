//! `PoE 2` Atlas choice node tests on the committed `data/atlas-poe2-1_0.json` bundle: option
//! IDs and the stat lines a chosen option shows and adds to the totals.

use super::poe2_tests::{JOURNEY_RARITY_OPTION, THE_JOURNEY_AHEAD, committed_atlas_poe2};
use super::tests::TestResult;
use super::*;
use crate::atlas::{AtlasError, AtlasLoadout};

/// `Pack Size` (`10%`) option of `The Journey Ahead`.
const JOURNEY_PACK_SIZE_OPTION: u32 = 56_435;

#[test]
fn poe2_choice_nodes_use_option_ids_and_emit_sentence_options_alone() -> TestResult {
    let data = committed_atlas_poe2();
    let mut loadout = AtlasLoadout::new("Choices");
    allocate(data, &mut loadout, THE_JOURNEY_AHEAD)?;

    let unchosen = node_stats(data, &loadout, THE_JOURNEY_AHEAD).ok_or("missing stats")?;
    assert!(matches!(unchosen, AtlasNodeStats::Unchosen { options, .. } if options.len() == 3));

    set_choice(
        data,
        &mut loadout,
        THE_JOURNEY_AHEAD,
        Some(JOURNEY_PACK_SIZE_OPTION),
    )?;
    let chosen = node_stats(data, &loadout, THE_JOURNEY_AHEAD).ok_or("missing chosen stats")?;
    assert!(
        matches!(chosen, AtlasNodeStats::Chosen { game: Game::Poe2, variant, .. } if variant.effect_id == JOURNEY_PACK_SIZE_OPTION)
    );
    assert_eq!(chosen.display_lines(), vec!["10% increased Pack Size"]);

    assert!(matches!(
        set_choice(data, &mut loadout, THE_JOURNEY_AHEAD, Some(99_999)),
        Err(AtlasError::InvalidChoiceEffect {
            node: THE_JOURNEY_AHEAD,
            effect: 99_999,
        })
    ));
    Ok(())
}

/// Chosen `PoE 2` choice nodes and the stat lines they show and add to the totals.
const CHOSEN_LINES_CASES: &[(u32, u32, &[&str])] = &[
    // Traveller's Woe: Contaminated (label joins the parent line).
    (
        39_561,
        9267,
        &["100% increased chance to find certain Ritual types: Contaminated"],
    ),
    // Atziri's Assets: Designs.
    (
        6151,
        51_460,
        &["Atziri's Vault will contain an additional reward: Medallion"],
    ),
    // Cultivate the Sea: Water.
    (
        379,
        3253,
        &["Ocean and Island Areas are also considered to be another Biome: Water"],
    ),
    // Steady Development: Remnants.
    (
        52_933,
        8574,
        &["Add an Explosive or Verisium Remnant to Expeditions: Remnant"],
    ),
    // Well-equipped Opponents: the option replaces the first parent line only.
    (
        1242,
        51_374,
        &[
            "Rogue Exiles have 100% increased chance to wear Items requiring Strength",
            "20% increased Rarity of Items Dropped by Rogue Exiles of the chosen attribute",
        ],
    ),
    (
        1242,
        45_812,
        &[
            "Rogue Exiles have 100% increased chance to wear Items requiring Dexterity",
            "20% increased Rarity of Items Dropped by Rogue Exiles of the chosen attribute",
        ],
    ),
    (
        1242,
        22_093,
        &[
            "Rogue Exiles have 100% increased chance to wear Items requiring Intelligence",
            "20% increased Rarity of Items Dropped by Rogue Exiles of the chosen attribute",
        ],
    ),
    // The Journey Ahead: Rarity (sentence stands alone; the "Select ..." parent never shows).
    (
        THE_JOURNEY_AHEAD,
        JOURNEY_RARITY_OPTION,
        &["15% increased Rarity of Items found"],
    ),
];

#[test]
fn poe2_chosen_options_keep_parent_meaning_in_display_and_totals() -> TestResult {
    let data = committed_atlas_poe2();
    for &(node_id, option, expected) in CHOSEN_LINES_CASES {
        let mut loadout = AtlasLoadout::new("Chosen lines");
        loadout.nodes.insert(node_id);
        set_choice(data, &mut loadout, node_id, Some(option))?;

        let chosen = node_stats(data, &loadout, node_id).ok_or("missing chosen stats")?;
        assert_eq!(chosen.display_lines(), expected, "{node_id} -> {option}");

        let mut sorted = expected.to_vec();
        sorted.sort_unstable();
        let totals = stat_totals(data, &loadout);
        let texts: Vec<&str> = totals.stats.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(texts, sorted, "{node_id} -> {option} totals");
        let root = data.root_of(node_id).ok_or("missing root")?;
        let tree = totals
            .by_tree
            .iter()
            .find(|tree| tree.root == root)
            .ok_or("missing tree totals")?;
        assert_eq!(tree.stats, totals.stats, "{node_id} -> {option} by tree");
    }
    Ok(())
}
