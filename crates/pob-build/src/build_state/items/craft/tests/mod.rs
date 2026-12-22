//! Item crafting edits: properties, identity, modifiers, and advanced copy headers.

mod advanced_copy;
pub(super) mod affix;
mod affix_identity;
mod affix_preview;
mod anoint;
mod bases;
mod custom_mods;
mod enchant;
mod foulborn;
mod pools;
mod round_trip;
mod sockets;
pub(super) mod sources;
mod special_sources;

use pob_core::Game;
use pob_core::build_xml::RawItem;
use serde_json::json;

use crate::tests::edit::{doc, state_with};
use crate::tests::{data_with_tree, with_test_bases};
use crate::{
    AnointPatch, BuildError, BuildState, ItemCraftPatch, ItemCraftState, TaggedModLine,
    evaluate_build, item_craft_state_with_data, passive_tree_annotations,
};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(super) fn craft_build(
    game: Game,
    text: &str,
) -> Result<BuildState, Box<dyn std::error::Error>> {
    let (root, class, version) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder", "3_30"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress", "0_5"),
    };
    // A ring is worn only in a ring slot.
    let slot = if text.lines().any(|line| line.ends_with(" Ring")) {
        "Ring 1"
    } else {
        "Amulet"
    };
    let xml = format!(
        r#"<{root}><Build level="40" className="{class}"/>
        <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
        <Items activeItemSet="1"><Item id="1">{text}</Item>
        <ItemSet id="1"><Slot name="{slot}" itemId="1"/></ItemSet></Items></{root}>"#
    );
    let mut state = state_with(&xml)?;
    state.load_game_data(data_with_tree(game, json!({
        "mastery_effects": {},
        "game": game, "tree_version": version, "upstream_commit": "test",
        "classes": [{"id": 1, "name": class, "start_node": 1, "ascendancies": [],
                     "base_str": 20, "base_dex": 10, "base_int": 10}],
        "groups": [],
        "nodes": [
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 1, "name": "Start", "kind": "class_start", "stats": [],
             "out_edges": [], "in_edges": [], "grant_passive_points": 0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 15, "name": "Heavy Buffer", "kind": "notable", "stats": ["+100 to maximum Life"],
             "out_edges": [], "in_edges": [], "grant_passive_points": 0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 16, "name": "Unstoppable", "kind": "notable", "ascendancy_name": "Juggernaut",
             "stats": ["+50 to maximum Life"], "out_edges": [], "in_edges": [],
             "grant_passive_points": 0},
        ],
    }))?);
    Ok(state)
}

/// [`craft_build`] with the test bases, which give the item its item type.
pub(super) fn craft_build_with_bases(
    game: Game,
    text: &str,
) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = craft_build(game, text)?;
    let data = state.game_data(game).cloned().ok_or("missing game data")?;
    state.load_game_data(with_test_bases(data)?);
    Ok(state)
}

/// The craft state of the first item, read with the game data of `state`.
pub(super) fn craft_state(
    state: &BuildState,
) -> Result<ItemCraftState, Box<dyn std::error::Error>> {
    let game = doc(state)?.game;
    Ok(item_craft_state_with_data(
        game,
        raw(state)?,
        state.game_data(game),
    ))
}

pub(super) fn apply(
    state: &mut BuildState,
    edit: impl FnOnce(&mut ItemCraftPatch),
) -> Result<(), BuildError> {
    let mut patch = ItemCraftPatch::default();
    edit(&mut patch);
    state.update_item_craft(1, patch)
}

pub(super) fn load_bases(state: &mut BuildState, bases: &serde_json::Value) -> TestResult {
    set_bundle_fields(state, Game::Poe1, &json!({ "bases": bases }))
}

/// Sets the fields of `fields` in the game data bundle of `game`.
pub(super) fn set_bundle_fields(
    state: &mut BuildState,
    game: Game,
    fields: &serde_json::Value,
) -> TestResult {
    let mut game_data = state.game_data(game).cloned().ok_or("missing game data")?;
    let mut bundle = serde_json::to_value(&game_data.data)?;
    for (key, value) in fields.as_object().ok_or("fields are not an object")? {
        bundle[key] = value.clone();
    }
    game_data.data = serde_json::from_value(bundle)?;
    state.load_game_data(game_data);
    Ok(())
}

pub(super) fn tag(tag: &str, text: &str) -> TaggedModLine {
    TaggedModLine {
        tag: tag.to_owned(),
        text: text.to_owned(),
    }
}

pub(super) fn raw(state: &BuildState) -> Result<&RawItem, Box<dyn std::error::Error>> {
    doc(state)?
        .items
        .first()
        .ok_or_else(|| "missing item".into())
}

/// A change of the first anoint.
pub(super) fn anoint(notable: Option<&str>) -> AnointPatch {
    AnointPatch {
        slot: 0,
        notable: notable.map(str::to_owned),
    }
}

pub(super) fn assert_anoint(state: &BuildState, present: bool) -> TestResult {
    let build = doc(state)?;
    let game_data = state.game_data(build.game).ok_or("missing game data")?;
    let annotations = passive_tree_annotations(build, game_data)?;
    let ids: Vec<_> = annotations
        .anointed_nodes
        .iter()
        .map(|node| node.node_id)
        .collect();
    assert_eq!(ids, if present { &[15][..] } else { &[] });
    Ok(())
}

pub(super) fn life(state: &BuildState) -> Result<f64, Box<dyn std::error::Error>> {
    let build = doc(state)?;
    let game_data = state.game_data(build.game).ok_or("missing game data")?;
    evaluate_build(build, game_data)?
        .stat("Life")
        .ok_or_else(|| "missing life".into())
}
