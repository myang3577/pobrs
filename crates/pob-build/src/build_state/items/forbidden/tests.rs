//! Forbidden Flame and Forbidden Flesh stay a pair with the same notable.

use pob_core::Game;
use serde_json::json;

use crate::tests::edit::{doc, state_with};
use crate::tests::game_data;
use crate::{BuildState, item_controls_meta};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn jewel(title: &str, base: &str, other: &str) -> String {
    format!(
        "Rarity: UNIQUE\n{title}\n{base}\nVariant: (Duelist) Bane of Legends\n\
         Variant: (Marauder) Unstoppable\nLimited to: 1\n\
         {{variant:1}}Requires Class Duelist\n\
         {{variant:1}}Allocates Bane of Legends if you have the matching modifier on {other}\n\
         {{variant:2}}Requires Class Marauder\n\
         {{variant:2}}Allocates Unstoppable if you have the matching modifier on {other}\nCorrupted"
    )
}

fn flame() -> String {
    jewel("Forbidden Flame", "Crimson Jewel", "Forbidden Flesh")
}

fn flesh() -> String {
    jewel("Forbidden Flesh", "Cobalt Jewel", "Forbidden Flame")
}

fn state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = state_with(
        "<PathOfBuilding><Build level=\"90\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree></PathOfBuilding>",
    )?;
    let mut game_data = game_data(Game::Poe1)?;
    let unique = |name: &str, base: &str, raw: String| {
        json!({"name": name, "base_name": base, "item_type": "Jewel", "raw": raw,
               "league": null, "source": null, "req_level": 0, "req_str": 0, "req_dex": 0,
               "req_int": 0})
    };
    game_data.data.uniques = serde_json::from_value(json!([
        unique("Forbidden Flame", "Crimson Jewel", flame()),
        unique("Forbidden Flesh", "Cobalt Jewel", flesh()),
    ]))?;
    state.load_game_data(game_data);
    Ok(state)
}

/// Titles and selected notables of the items of the build.
fn jewels(state: &BuildState) -> Result<Vec<(String, String)>, Box<dyn std::error::Error>> {
    let build = doc(state)?;
    let data = state.game_data(Game::Poe1).map(|game_data| &game_data.data);
    build
        .items
        .iter()
        .map(|item| {
            let title = item.text.lines().nth(1).ok_or("missing title")?.to_owned();
            let meta = item_controls_meta(Game::Poe1, item, data);
            let selected = meta.selected_variant.ok_or("missing variant")?;
            let label = meta
                .variant_options
                .into_iter()
                .find(|option| option.id == selected)
                .ok_or("missing option")?
                .label;
            Ok((title, label))
        })
        .collect()
}

fn pair(notable: &str) -> Vec<(String, String)> {
    ["Forbidden Flame", "Forbidden Flesh"]
        .map(|title| (title.to_owned(), notable.to_owned()))
        .to_vec()
}

#[test]
fn adding_a_forbidden_jewel_adds_its_counterpart_with_the_same_notable() -> TestResult {
    let mut state = state()?;
    state.add_item(&format!("{}\nSelected Variant: 1", flame()))?;
    assert_eq!(jewels(&state)?, pair("(Duelist) Bane of Legends"));
    // A second jewel of the same notable has its counterpart already.
    state.add_item(&format!("{}\nSelected Variant: 1", flesh()))?;
    assert_eq!(jewels(&state)?.len(), 3);
    Ok(())
}

#[test]
fn another_notable_on_one_jewel_moves_its_counterpart() -> TestResult {
    let mut state = state()?;
    let id = state.add_item(&format!("{}\nSelected Variant: 1", flame()))?;
    state.set_item_variant(id, 2)?;
    assert_eq!(jewels(&state)?, pair("(Marauder) Unstoppable"));
    state.undo()?;
    assert_eq!(jewels(&state)?, pair("(Duelist) Bane of Legends"));
    Ok(())
}
