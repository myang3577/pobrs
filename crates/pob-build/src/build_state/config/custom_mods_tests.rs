//! Tests that a custom modifier block edit keeps the unmodeled data of the blocks that remain.

use super::tests::mod_block;
use crate::tests::edit::{doc, state_with};
use crate::{BuildState, CustomModifierInput};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const XML: &str = r#"<PathOfBuilding>
<Build level="10" className="Marauder"/>
<Config activeConfigSet="1"><ConfigSet id="1">
  <CustomModifierBlock title="A" enabled="true" first="1">+10 to Strength</CustomModifierBlock>
  <CustomModifierBlock title="B" enabled="true" second="2">+20 to Dexterity</CustomModifierBlock>
</ConfigSet></Config>
</PathOfBuilding>"#;

/// The title, text, and unmodeled attribute names of the blocks.
fn blocks(state: &BuildState) -> Result<Vec<(String, String, Vec<String>)>, crate::BuildError> {
    Ok(doc(state)?.config_sets[0]
        .custom_modifier_blocks
        .iter()
        .map(|block| {
            (
                block.title.clone(),
                block.text.clone(),
                block
                    .unmodeled
                    .attributes
                    .iter()
                    .map(|(name, _)| name.clone())
                    .collect(),
            )
        })
        .collect())
}

fn edit(state: &mut BuildState, new: Vec<CustomModifierInput>) -> TestResult {
    state.set_custom_modifier_blocks(new)?;
    Ok(())
}

fn entry(title: &str, text: &str, attributes: &[&str]) -> (String, String, Vec<String>) {
    (
        title.to_owned(),
        text.to_owned(),
        attributes.iter().map(|name| (*name).to_owned()).collect(),
    )
}

#[test]
fn an_edit_of_one_block_keeps_the_data_of_both() -> TestResult {
    let mut state = state_with(XML)?;
    edit(
        &mut state,
        vec![
            mod_block("A", true, "+10 to Strength"),
            mod_block("B", true, "+25 to Dexterity"),
        ],
    )?;
    assert_eq!(
        blocks(&state)?,
        [
            entry("A", "+10 to Strength", &["first"]),
            entry("B", "+25 to Dexterity", &["second"]),
        ]
    );
    Ok(())
}

#[test]
fn removing_the_first_block_does_not_give_its_data_to_the_second() -> TestResult {
    let mut state = state_with(XML)?;
    edit(&mut state, vec![mod_block("B", true, "+20 to Dexterity")])?;
    assert_eq!(
        blocks(&state)?,
        [entry("B", "+20 to Dexterity", &["second"])]
    );
    Ok(())
}

#[test]
fn a_renamed_block_keeps_the_data_of_its_position() -> TestResult {
    let mut state = state_with(XML)?;
    edit(
        &mut state,
        vec![
            mod_block("A", true, "+10 to Strength"),
            mod_block("Renamed", true, "+20 to Dexterity"),
        ],
    )?;
    assert_eq!(
        blocks(&state)?,
        [
            entry("A", "+10 to Strength", &["first"]),
            entry("Renamed", "+20 to Dexterity", &["second"]),
        ]
    );
    Ok(())
}

#[test]
fn one_old_block_gives_its_data_to_one_new_block() -> TestResult {
    let mut state = state_with(XML)?;
    edit(
        &mut state,
        vec![
            mod_block("A", true, "one"),
            mod_block("A", true, "two"),
            mod_block("New", true, "three"),
        ],
    )?;
    assert_eq!(
        blocks(&state)?,
        [
            entry("A", "one", &["first"]),
            entry("A", "two", &["second"]),
            entry("New", "three", &[]),
        ]
    );
    Ok(())
}

#[test]
fn undo_restores_the_data_after_an_edit() -> TestResult {
    let mut state = state_with(XML)?;
    edit(&mut state, vec![mod_block("B", true, "+20 to Dexterity")])?;
    state.undo()?;
    assert_eq!(
        blocks(&state)?,
        [
            entry("A", "+10 to Strength", &["first"]),
            entry("B", "+20 to Dexterity", &["second"]),
        ]
    );
    Ok(())
}
