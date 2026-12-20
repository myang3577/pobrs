//! The cards of flasks and charms in a calculated build: their effective stats, the colors of
//! their requirements, and their class.

use pob_core::build_xml::RawItem;
use pob_core::item::card::ItemCard;
use pob_core::item::requirements::StatState;
use pob_core::{CalcLists, CalcRequest};
use pob_poe2::calc::{Poe2GameData, calculate_request, item_card};
use serde_json::json;

use crate::common::builders::{life_flask, silver_charm};
use crate::common::{build_inputs, standard_constants};

/// The card of `text`, equipped in `slot`, with what the calculated build gives it. `mods` are
/// custom modifiers of the build.
fn build_card(slot: &str, text: &str, mods: &str) -> Result<ItemCard, String> {
    let data = json!({ "gems": [], "skills": [], "bases": [life_flask(), silver_charm()] });
    let items = format!(
        "<Items activeItemSet=\"1\"><Item id=\"1\">{text}</Item>\
         <ItemSet id=\"1\"><Slot name=\"{slot}\" itemId=\"1\" active=\"true\"/></ItemSet></Items>"
    );
    let config = format!("<Input name=\"customMods\" string=\"{mods}\"/>");
    let (doc, tree, data) = build_inputs(&data, "", &items, "", &config)?;
    let constants = standard_constants()?;
    let game = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
        conquest_source: None,
    };
    let request = CalcRequest {
        lists: CalcLists {
            item_card: true,
            ..CalcLists::default()
        },
        ..CalcRequest::default()
    };
    let context = calculate_request(&doc, &game, &request)
        .item_card
        .ok_or("no item card context")?;
    let raw = RawItem {
        text: text.to_owned(),
        ..RawItem::default()
    };
    let mut card = item_card(&raw, &data, &constants, 1);
    context.apply(&mut card);
    Ok(card)
}

#[test]
fn a_charm_shows_its_effect_and_duration_in_the_build() -> Result<(), String> {
    let card = build_card(
        "Charm 1",
        "Rarity: NORMAL\nSilver Charm\nQuality: 10",
        "20% increased Charm Effect Duration",
    )?;
    assert_eq!(
        card.effective.map_or_default(|stats| stats.texts()),
        [
            "Effective charm stats:",
            "Charm effect modifier: +10%",
            "Charm effect duration: 5.30s",
        ]
    );
    Ok(())
}

#[test]
fn a_life_flask_shows_its_recovery_in_the_build() -> Result<(), String> {
    let card = build_card(
        "Flask 1",
        "Rarity: NORMAL\nUltimate Life Flask",
        "50% increased Life Recovery from Flasks",
    )?;
    assert_eq!(
        card.effective.map_or_default(|stats| stats.texts()),
        ["Effective flask stats:", "Life recovered: 1,380 over 3.00s"]
    );
    Ok(())
}

#[test]
fn the_build_colors_the_level_requirement_and_the_class() -> Result<(), String> {
    let card = build_card(
        "Flask 1",
        "Rarity: NORMAL\nUltimate Life Flask\nRequires Class Witch",
        "",
    )?;
    let build = card.build.as_ref().ok_or("no build")?;
    assert_eq!(build.class_name.as_deref(), Some("Sorceress"));
    let parts = card.requirements.parts(Some(build));
    assert_eq!(parts[0].shown(), "Level 60");
    assert_eq!(parts[0].state, StatState::Unmet);
    assert_eq!(card.class_restriction.as_deref(), Some("Witch"));
    Ok(())
}
