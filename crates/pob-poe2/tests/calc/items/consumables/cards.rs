//! The cards of flasks and charms in a calculated build: their effective stats, the colors of
//! their requirements, and their class.

use pob_core::item::card::ItemCard;
use pob_core::item::requirements::StatState;
use serde_json::json;

use crate::common::builders::{life_flask, silver_charm};
use crate::common::card_in_build;

/// The card of `text`, equipped in `slot`, with what the calculated build gives it. `mods` are
/// custom modifiers of the build.
fn build_card(slot: &str, text: &str, mods: &str) -> Result<ItemCard, String> {
    let data = json!({ "gems": [], "skills": [], "bases": [life_flask(), silver_charm()] });
    let items = format!(
        "<Items activeItemSet=\"1\"><Item id=\"1\">{text}</Item>\
         <ItemSet id=\"1\"><Slot name=\"{slot}\" itemId=\"1\" active=\"true\"/></ItemSet></Items>"
    );
    let config = format!("<Input name=\"customMods\" string=\"{mods}\"/>");
    card_in_build(&data, &items, &config, text)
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
