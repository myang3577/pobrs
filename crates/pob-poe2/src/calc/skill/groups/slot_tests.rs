//! Tests for the slots whose items grant skills.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;

use super::tests::{sigil_gem, skill_entry};
use super::with_item_groups;

/// A build with a granting item of the base `base` in `slot`, and a bow in the main hand.
fn build(base: &str, slot: &str) -> Result<BuildDocument, String> {
    let xml = format!(
        r#"<PathOfBuilding2><Build level="80"/>
        <Skills activeSkillSet="1"><SkillSet id="1"/></Skills>
        <Items activeItemSet="1"><Item id="1">Rarity: NORMAL
Crude Bow</Item><Item id="2">Rarity: NORMAL
{base}
Grants Skill: Level 7 Sigil</Item>
        <ItemSet id="1"><Slot name="Weapon 1" itemId="1"/><Slot name="{slot}" itemId="2"/></ItemSet>
        </Items></PathOfBuilding2>"#
    );
    BuildDocument::parse(&xml).map_err(|e| e.to_string())
}

fn data() -> Result<GameDataBundle, String> {
    let base = |name: &str, item_type: &str| {
        serde_json::json!({ "name": name, "item_type": item_type, "tags": [], "req_level": 1,
            "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, "implicit_mod_types": [] })
    };
    serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
        "game": "poe2", "upstream_commit": "t", "gems": [sigil_gem()],
        "bases": [base("Crude Bow", "Bow"), base("Rattling Sceptre", "Sceptre"),
            base("Withered Wand", "Wand"), base("Iron Ring", "Ring"),
            base("Prospero's Coin", "Prospero's Coin")],
        "skills": [skill_entry("SigilOfPowerPlayer", "Sigil", 20)]
    })))
    .map_err(|e| e.to_string())
}

/// Whether the item grants its skill, when the passives set the flags `flags`.
fn grants(base: &str, slot: &str, flags: &[&str]) -> Result<bool, String> {
    let doc = build(base, slot)?;
    let granted = with_item_groups(&doc, &data()?, |name| flags.contains(&name));
    Ok(granted.is_some_and(|granted| granted.skill_sets[0].groups.len() == 1))
}

#[test]
fn off_hand_that_does_not_go_with_the_bow_grants_no_skill() -> Result<(), String> {
    assert!(!grants("Rattling Sceptre", "Weapon 2", &["ArcaneArchery"])?);
    assert!(!grants("Withered Wand", "Weapon 2", &[])?);
    assert!(grants("Withered Wand", "Weapon 2", &["ArcaneArchery"])?);
    // The other weapon set has no bow.
    assert!(grants("Rattling Sceptre", "Weapon 2 Swap", &[])?);
    Ok(())
}

#[test]
fn third_ring_grants_its_skill_only_with_the_passive() -> Result<(), String> {
    assert!(grants("Iron Ring", "Ring 2", &[])?);
    assert!(!grants("Iron Ring", "Ring 3", &[])?);
    assert!(grants("Iron Ring", "Ring 3", &["AdditionalRingSlot"])?);
    Ok(())
}

#[test]
fn prosperos_coins_grant_skills_only_with_the_passive() -> Result<(), String> {
    for slot in ["Prospero's Coin 1", "Prospero's Coin 2"] {
        assert!(!grants("Prospero's Coin", slot, &[])?);
        assert!(grants("Prospero's Coin", slot, &["EnableProsperosCoins"])?);
    }
    Ok(())
}
