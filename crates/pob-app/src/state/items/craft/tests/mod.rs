//! Item crafting edits: properties, identity, modifiers, and advanced copy headers.

mod advanced_copy;
pub(super) mod affix;
mod affix_identity;
mod affix_preview;
mod anoint;
mod custom_mods;
mod foulborn;
mod identity;
mod pools;
mod round_trip;
mod shared_bases;
pub(super) mod sources;
mod special_sources;
mod variant_bases;

use pob_core::Game;
use pob_core::build_xml::RawItem;
use serde_json::json;

use crate::edit_tests::{doc, state_with};
use crate::tests::bundle_with_tree;
use crate::{
    AnointPatch, AppError, AppState, ItemCraftPatch, TaggedModLine, evaluate_build,
    passive_tree_annotations,
};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(super) fn craft_build(game: Game, text: &str) -> Result<AppState, Box<dyn std::error::Error>> {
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
    state.load_bundle(bundle_with_tree(game, json!({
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

pub(super) fn apply(
    state: &mut AppState,
    edit: impl FnOnce(&mut ItemCraftPatch),
) -> Result<(), AppError> {
    let mut patch = ItemCraftPatch::default();
    edit(&mut patch);
    state.update_item_craft(1, patch)
}

pub(super) fn load_bases(state: &mut AppState, bases: serde_json::Value) -> TestResult {
    let mut bundle = state.bundle(Game::Poe1).cloned().ok_or("missing bundle")?;
    bundle.data.bases = serde_json::from_value(bases)?;
    state.load_bundle(bundle);
    Ok(())
}

pub(super) fn tag(tag: &str, text: &str) -> TaggedModLine {
    TaggedModLine {
        tag: tag.to_owned(),
        text: text.to_owned(),
    }
}

pub(super) fn raw(state: &AppState) -> Result<&RawItem, Box<dyn std::error::Error>> {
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

pub(super) fn assert_anoint(state: &AppState, present: bool) -> TestResult {
    let build = doc(state)?;
    let bundle = state.bundle(build.game).ok_or("missing bundle")?;
    let annotations = passive_tree_annotations(build, bundle)?;
    let ids: Vec<_> = annotations
        .anointed_nodes
        .iter()
        .map(|node| node.node_id)
        .collect();
    assert_eq!(ids, if present { &[15][..] } else { &[] });
    Ok(())
}

pub(super) fn life(state: &AppState) -> Result<f64, Box<dyn std::error::Error>> {
    let build = doc(state)?;
    let bundle = state.bundle(build.game).ok_or("missing bundle")?;
    evaluate_build(build, bundle)?
        .stat("Life")
        .ok_or_else(|| "missing life".into())
}
