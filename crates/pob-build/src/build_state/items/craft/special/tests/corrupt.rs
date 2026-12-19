//! Unit tests for Corrupt Item (`PoE` 1) and Corrupted Item (`PoE` 2) backend queries and edits.

use pob_core::Game;

use super::{load_game_data, poe1_data, poe2_data};
use crate::build_state::items::craft::tests::{TestResult, craft_build, raw};
use crate::{CorruptItemRequest, CorruptMode, CorruptRollRangeEdit};

fn implicits_request(source: &str, ids: &[&str]) -> CorruptItemRequest {
    CorruptItemRequest {
        mode: CorruptMode::Implicits,
        source: Some(source.to_owned()),
        affix_ids: ids.iter().map(|&id| id.to_owned()).collect(),
        roll_ranges: Vec::new(),
    }
}

fn roll_request(explicit_index: usize, value: f64) -> CorruptItemRequest {
    CorruptItemRequest {
        mode: CorruptMode::RollRanges,
        source: None,
        affix_ids: Vec::new(),
        roll_ranges: vec![CorruptRollRangeEdit {
            explicit_index,
            value,
        }],
    }
}

#[test]
fn poe1_corrupt_implicits_scourge_and_roll_ranges() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: UNIQUE\nGlimpse of Chaos\nHubris Circlet\nImplicits: 1\n+5 to Intelligence\n+(40-60) to maximum Life\nCannot be Frozen",
    )?;
    load_game_data(&mut state, Game::Poe1, poe1_data())?;

    let options = state.item_corrupt_options(1)?;
    assert!(options.can_roll_ranges);
    assert_eq!(options.default_source, "Glimpse of Chaos");
    assert_eq!(options.sources[0].source, "Glimpse of Chaos");
    assert_eq!(options.sources[1].source, "Corrupted");
    assert_eq!(options.sources[2].source, "Scourge");
    assert_eq!(options.sources[2].slot_count, 4);
    assert_eq!(options.roll_ranges.len(), 1);
    assert_eq!(options.roll_ranges[0].labels.len(), 45);
    assert_eq!(options.roll_ranges[0].labels[0], "+39 to maximum Life");
    assert_eq!(options.roll_ranges[0].labels[44], "+61 to maximum Life");

    state.corrupt_item(
        1,
        &implicits_request("Corrupted", &["CorruptLife", "CorruptRes"]),
    )?;
    let text = &raw(&state)?.text;
    assert!(text.contains("Corrupted"));
    assert!(text.contains("Implicits: 2"));
    assert!(!text.contains("+5 to Intelligence"));
    assert!(text.contains("{tags:life}+(20-30) to maximum Life"));
    assert!(text.contains("{tags:resistance}+10% to all Elemental Resistances"));

    // Duplicate group rejected.
    assert!(
        state
            .corrupt_item(
                1,
                &implicits_request("Corrupted", &["CorruptLife", "CorruptLifeT2"])
            )
            .is_err()
    );

    // Scourge preserves regular implicits and writes {scourge} tags.
    state.corrupt_item(
        1,
        &implicits_request("Scourge", &["ScourgeUp1", "", "ScourgeDown1"]),
    )?;
    let text = &raw(&state)?.text;
    assert!(text.contains("{tags:attribute}{scourge}+15 to Strength"));
    assert!(text.contains("{tags:fire}{scourge}-15% to Fire Resistance"));
    assert!(text.contains("{tags:life}+(20-30) to maximum Life"));

    // Roll ranges rewrites {corruptedRange:...} and strips at 1.00.
    state.corrupt_item(1, &roll_request(0, 1.22))?;
    assert!(
        raw(&state)?
            .text
            .contains("{corruptedRange:1.22}+(40-60) to maximum Life")
    );

    state.corrupt_item(1, &roll_request(0, 1.0))?;
    assert!(!raw(&state)?.text.contains("{corruptedRange:"));
    Ok(())
}

#[test]
fn poe2_corrupted_item_replaces_enchants_in_stat_order_and_keeps_anoints() -> TestResult {
    let mut state = craft_build(
        Game::Poe2,
        "Rarity: UNIQUE\nAmulet\nGold Amulet\nImplicits: 2\n{enchant}Allocates Beef\n{enchant}+1 to Level\n+(20-40) to maximum Life",
    )?;
    load_game_data(&mut state, Game::Poe2, poe2_data())?;

    let options = state.item_corrupt_options(1)?;
    assert_eq!(options.default_source, "Corrupted");
    assert_eq!(options.sources.len(), 1);
    assert_eq!(options.roll_ranges.len(), 1);

    state.corrupt_item(
        1,
        &implicits_request("Corrupted", &["Poe2CorruptA", "Poe2CorruptB"]),
    )?;
    let text = &raw(&state)?.text;
    assert!(text.contains("Corrupted"));
    assert!(text.contains("{enchant}Allocates Beef"));
    assert!(!text.contains("+1 to Level"));
    // stat_order 100 (+20 Life) comes before stat_order 200 (+10 Spirit).
    let life_pos = text.find("{tags:life}{enchant}+20 to maximum Life");
    let spirit_pos = text.find("{tags:spirit}{enchant}+10 to Spirit");
    assert!(life_pos.is_some() && spirit_pos.is_some() && life_pos < spirit_pos);

    state.corrupt_item(1, &roll_request(0, 0.78))?;
    assert!(
        raw(&state)?
            .text
            .contains("{corruptedRange:0.78}+(20-40) to maximum Life")
    );
    Ok(())
}
