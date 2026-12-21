use super::tests::{DELIRIUM_CHOICE_EFFECT, OUTSIDE_ENTITIES, TestResult, committed_atlas_3_30};
use super::*;
use crate::atlas::AtlasLoadout;

/// Regular node in `3.30` granting
/// `Your Maps have 20% increased chance to contain a Mirror of Delirium`.
const DELIRIUM_CHANCE_20: u32 = 23_195;

/// Regular nodes in `3.30` granting `0.2%` Eater of Worlds implicit chance.
const EATER_IMPLICIT_A: u32 = 2111;
const EATER_IMPLICIT_B: u32 = 3296;

/// Keystones in `3.30`.
const WELLSPRING_OF_CREATION: u32 = 2493;
const TWIST_OF_FATE: u32 = 34_389;

/// Regular nodes in `3.30` granting
/// `Tier 1-15 Maps found have 5% chance to become 1 tier higher`.
const HIGHER_MAP_TIER_A: u32 = 23_991;
const HIGHER_MAP_TIER_B: u32 = 28_939;

/// Regular nodes in `3.30` granting
/// `10% increased chance for your Maps to contain Memory Tears (Tier 16+)`.
const MEMORY_TEAR_A: u32 = 7589;
const MEMORY_TEAR_B: u32 = 29_947;

/// Regular nodes in `3.30` granting
/// `An Abyss Pit will have an additional Rare Monster guarding it`.
const ABYSS_PIT_RARE_A: u32 = 14_369;
const ABYSS_PIT_RARE_B: u32 = 38_084;

/// `Trarthan Policy` choice node in `3.30`: header `75% less chance for Mercenaries in your Maps
/// to be`, option `Strength aligned`.
const TRARTHAN_POLICY: u32 = 16_487;
const STRENGTH_ALIGNED_EFFECT: u32 = 64_303;

/// `Unthreaded` choice node in `3.30`: header `Threads found in your Maps cannot be of type`,
/// option `Abyss`.
const UNTHREADED: u32 = 61_620;
const ABYSS_THREAD_EFFECT: u32 = 30_960;

/// `Hunting Grounds` choice node in `3.30`, with two header lines in one stat, option `The Deep`.
const HUNTING_GROUNDS: u32 = 7018;
const THE_DEEP_EFFECT: u32 = 16_876;

fn line(text: &str, count: usize) -> AtlasStatLine {
    AtlasStatLine {
        text: text.to_owned(),
        count,
    }
}

fn loadout_with(nodes: &[u32]) -> AtlasLoadout {
    let mut loadout = AtlasLoadout::new("Totals");
    loadout.nodes.extend(nodes);
    loadout
}

#[test]
fn stat_totals_merge_numbers_include_chosen_effect_and_separate_keystones() -> TestResult {
    let data = committed_atlas_3_30();
    // Nodes inserted directly so totals are exact and easy to assert.
    let mut loadout = loadout_with(&[
        OUTSIDE_ENTITIES,
        DELIRIUM_CHANCE_20,
        EATER_IMPLICIT_A,
        EATER_IMPLICIT_B,
        WELLSPRING_OF_CREATION,
        TWIST_OF_FATE,
    ]);

    // Before selecting a choice on `Outside Entities`, only the 20% Delirium node counts.
    let before_choice = stat_totals(data, &loadout);
    assert!(before_choice.stats.contains(&line(
        "Your Maps have 20% increased chance to contain a Mirror of Delirium",
        1
    )));
    assert!(before_choice.stats.contains(&line(
        "Monsters Influenced by The Eater of Worlds in your Maps have 0.4% chance to drop an item with an Eater of Worlds Implicit Modifier",
        2
    )));

    // Keystones are listed separately in alphabetical order and excluded from `stats`.
    let ks_names: Vec<&str> = before_choice
        .keystones
        .iter()
        .map(|ks| ks.name.as_str())
        .collect();
    assert_eq!(ks_names, vec!["Twist of Fate", "Wellspring of Creation"]);
    assert!(!before_choice.stats.iter().any(|line| {
        line.text
            .contains("Monsters in your Maps have 50% more Life")
    }));

    // Selecting Mirror of Delirium (40%) on `Outside Entities` merges with the 20% node -> 60%.
    // Its instruction header is skipped.
    set_choice(
        data,
        &mut loadout,
        OUTSIDE_ENTITIES,
        Some(DELIRIUM_CHOICE_EFFECT),
    )?;
    let after_choice = stat_totals(data, &loadout);
    assert!(after_choice.stats.contains(&line(
        "Your Maps have 60% increased chance to contain a Mirror of Delirium",
        2
    )));
    assert!(
        !after_choice
            .stats
            .iter()
            .any(|line| line.text.starts_with("Select a type of content"))
    );

    // Verify deterministic alphabetical ordering.
    let lowered: Vec<String> = after_choice
        .stats
        .iter()
        .map(|line| line.text.to_ascii_lowercase())
        .collect();
    let mut sorted = lowered.clone();
    sorted.sort();
    assert_eq!(lowered, sorted);
    Ok(())
}

#[test]
fn stat_totals_preserve_plus_prefix_and_exact_decimal_sums() {
    let data = committed_atlas_3_30();

    let plus_nodes: Vec<u32> = data
        .tree
        .nodes
        .iter()
        .filter(|node| {
            node.stats
                .iter()
                .any(|stat| stat == "Your Maps have +25% Surpassing Chance to contain a Strongbox")
        })
        .map(|node| node.id)
        .take(2)
        .collect();
    assert_eq!(plus_nodes.len(), 2);

    let totals = stat_totals(data, &loadout_with(&plus_nodes));
    assert!(totals.stats.contains(&line(
        "Your Maps have +50% Surpassing Chance to contain a Strongbox",
        2
    )));
}

#[test]
fn stat_totals_sum_values_but_keep_tiers() {
    let data = committed_atlas_3_30();

    let map_tier = stat_totals(data, &loadout_with(&[HIGHER_MAP_TIER_A, HIGHER_MAP_TIER_B]));
    assert_eq!(
        map_tier.stats,
        vec![line(
            "Tier 1-15 Maps found have 10% chance to become 1 tier higher",
            2
        )]
    );

    let memory_tears = stat_totals(data, &loadout_with(&[MEMORY_TEAR_A, MEMORY_TEAR_B]));
    assert_eq!(
        memory_tears.stats,
        vec![line(
            "20% increased chance for your Maps to contain Memory Tears (Tier 16+)",
            2
        )]
    );
}

#[test]
fn stat_totals_count_identical_lines_without_values() {
    let data = committed_atlas_3_30();

    let totals = stat_totals(data, &loadout_with(&[ABYSS_PIT_RARE_A, ABYSS_PIT_RARE_B]));
    assert_eq!(
        totals.stats,
        vec![line(
            "An Abyss Pit will have an additional Rare Monster guarding it (×2)",
            2
        )]
    );
}

#[test]
fn chosen_choice_nodes_join_header_and_option_in_display_and_totals() -> TestResult {
    let data = committed_atlas_3_30();
    let mut loadout = loadout_with(&[TRARTHAN_POLICY, UNTHREADED, HUNTING_GROUNDS]);
    set_choice(
        data,
        &mut loadout,
        TRARTHAN_POLICY,
        Some(STRENGTH_ALIGNED_EFFECT),
    )?;
    set_choice(data, &mut loadout, UNTHREADED, Some(ABYSS_THREAD_EFFECT))?;
    set_choice(data, &mut loadout, HUNTING_GROUNDS, Some(THE_DEEP_EFFECT))?;

    let display =
        |node_id| node_stats(data, &loadout, node_id).map_or_default(|stats| stats.display_lines());
    let strength = "75% less chance for Mercenaries in your Maps to be Strength aligned";
    let abyss = "Threads found in your Maps cannot be of type Abyss";
    let deep_red = "Red Beasts in your Maps have 100% increased chance to be from The Deep";
    let deep_extra =
        "Your Maps that contain capturable Beasts contain an additional Red Beast from The Deep";
    assert_eq!(display(TRARTHAN_POLICY), vec![strength]);
    assert_eq!(display(UNTHREADED), vec![abyss]);
    assert_eq!(display(HUNTING_GROUNDS), vec![deep_red, deep_extra]);

    let totals = stat_totals(data, &loadout);
    assert_eq!(
        totals.stats,
        vec![
            line(strength, 1),
            line(deep_red, 1),
            line(abyss, 1),
            line(deep_extra, 1),
        ]
    );
    Ok(())
}
