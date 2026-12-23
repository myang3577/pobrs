//! The notes below the affinity and the Wildwood Empowerment lines of an item card, with the item
//! counts and the charms of the build (`ItemsTabClass:AddItemTooltip`).

use pob_core::item::card_note::NoteTone;
use serde_json::json;

use crate::common::builders::silver_charm;
use crate::common::card_in_build;
use crate::items::equipment_and_skill_gates::plain_base;

const RING: &str = "Rarity: RARE\nA\nTest Ring\nImplicits: 0\nGrants Lesser Agility Affinity";
const ROBE: &str = "Rarity: RARE\nB\nTest Robe\nImplicits: 0\n\
    Grants Wildwood Empowerment bonuses based on your Charms";

/// The notes of the lines of `text` in a build with the ring, boots with a speed modifier, the
/// robe, and a Ruby Charm.
fn notes(text: &str) -> Result<Vec<Vec<(String, NoteTone)>>, String> {
    let mut charm = silver_charm();
    charm["name"] = json!("Ruby Charm");
    let data = json!({
        "bases": [plain_base("Test Ring", "Ring"), plain_base("Test Boots", "Boots"),
            plain_base("Test Robe", "Body Armour"), charm],
        "affinities": {"lesser agility affinity": {"tag": "speed", "lines": [
            "4% increased Skill Speed", "", "Gains a stat that does not parse"
        ]}},
        "charm_empowerments": {"ruby charm": ["+20% to Fire Resistance"]},
        "gems": [], "skills": []
    });
    let items = format!(
        "<Items activeItemSet=\"1\"><Item id=\"1\">{RING}</Item>\
         <Item id=\"2\">Rarity: RARE\nC\nTest Boots\nImplicits: 0\n\
         {{tags:speed}}10% increased Movement Speed</Item>\
         <Item id=\"3\">{ROBE}</Item><Item id=\"4\">Rarity: NORMAL\nRuby Charm</Item>\
         <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/><Slot name=\"Boots\" itemId=\"2\"/>\
         <Slot name=\"Body Armour\" itemId=\"3\"/><Slot name=\"Charm 1\" itemId=\"4\"/>\
         </ItemSet></Items>"
    );
    let config = r#"<Input name="customMods" string="Has 1 Charm Slot"/>"#;
    let card = card_in_build(&data, &items, config, text)?;
    Ok(card
        .lines
        .iter()
        .filter_map(|line| line.note.as_ref())
        .map(|note| {
            note.lines()
                .into_iter()
                .map(|line| (line.text, line.tone))
                .collect()
        })
        .collect())
}

fn line(text: &str, tone: NoteTone) -> (String, NoteTone) {
    (text.to_owned(), tone)
}

#[test]
fn an_affinity_line_shows_the_bonuses_that_the_equipped_items_reach() -> Result<(), String> {
    assert_eq!(
        notes(RING)?,
        [vec![
            line(
                "Per Equipped Item with a Speed modifier (1):",
                NoteTone::Muted
            ),
            line("1: 4% increased Skill Speed", NoteTone::Magic),
            line("3: Gains a stat that does not parse", NoteTone::Unsupported),
        ]]
    );
    Ok(())
}

#[test]
fn a_wildwood_line_shows_the_empowerments_of_the_equipped_charms() -> Result<(), String> {
    assert_eq!(
        notes(ROBE)?,
        [vec![
            line("From your Charms:", NoteTone::Muted),
            line("Ruby Charm: +20% to Fire Resistance", NoteTone::Magic),
        ]]
    );
    Ok(())
}
