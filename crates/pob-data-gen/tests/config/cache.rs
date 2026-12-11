//! Successive calculations with the same config set make its modifiers once.

use std::cell::Cell;

use pob_core::build_xml::{BuildDocument, ConfigSet};
use pob_core::mod_db::{Mod, ModType};
use pob_data_gen::game_data::{ConfigMods, GameDataBundle};
use serde_json::json;

fn config_set(input: &str) -> Result<ConfigSet, Box<dyn std::error::Error>> {
    let doc = BuildDocument::parse(&format!(
        "<PathOfBuilding><Build/><Config><ConfigSet id=\"1\">{input}</ConfigSet></Config>\
         </PathOfBuilding>"
    ))?;
    Ok(doc.active_config().ok_or("no config set")?.clone())
}

#[test]
fn a_changed_config_set_makes_new_modifiers() -> Result<(), Box<dyn std::error::Error>> {
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(
        json!({"game": "poe1", "upstream_commit": "t"}),
    ))?;
    let made = Cell::new(0.0);
    let count = |set: Option<&ConfigSet>| {
        let resolved = data.resolved_config(set, |_| {
            made.set(made.get() + 1.0);
            ConfigMods {
                player: vec![Mod::number("Life", ModType::Base, made.get())],
                enemy: Vec::new(),
            }
        });
        resolved.mods.player[0].value.as_number()
    };
    let first = config_set(r#"<Input name="enemyLevel" number="80"/>"#)?;
    let second = config_set(r#"<Input name="enemyLevel" number="81"/>"#)?;
    assert_eq!(count(Some(&first)), Some(1.0));
    assert_eq!(count(Some(&first.clone())), Some(1.0));
    assert_eq!(count(Some(&second)), Some(2.0));
    assert_eq!(count(None), Some(3.0));
    Ok(())
}
