//! The sources that already grant the conditions of a checkbox.

use pob_core::mod_db::{Mod, ModDB, ModStore};
use pob_data_gen::game_data::{ConfigSection, config_condition_sources};
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A checkbox with the id `name` that sets the player condition `name`.
fn sections() -> Result<Vec<ConfigSection>, serde_json::Error> {
    let option = |name: &str| {
        json!({"id": name, "name": name, "label": name, "kind": "check", "choices": [],
            "default": null, "placeholder": null, "tooltip": null, "visibility": [], "implies": [],
            "hide_if_invalid": false, "show_all": "everywhere", "zero_applies": false,
            "has_apply": true, "effects": [{"enemy": false, "replaces": false, "source": "Config",
                "amount": null, "requires": null, "modifier": {"name": format!("Condition:{name}"),
                    "mod_type": "FLAG", "value": true, "flags": 0, "keyword_flags": 0,
                    "tags": []}}]})
    };
    let options = [option("Onslaught"), option("Fortified")];
    serde_json::from_value(json!([{"name": "Section", "headings": [], "options": options}]))
}

#[test]
fn a_checkbox_lists_the_other_sources_of_its_conditions() -> TestResult {
    let mut player = ModDB::new();
    player.add_mod(Mod::flag("Condition:Onslaught").with_source("Tree:Fervour"));
    player.add_mod(Mod::flag("Condition:Onslaught").with_source("Item:Rage Thirst"));
    player.add_mod(Mod::flag("Condition:Onslaught").with_source("Tree:Fervour"));
    player.add_mod(Mod::flag("Condition:Fortified").with_source("Config"));
    let sources = config_condition_sources(&sections()?, &player, &ModDB::new());
    assert_eq!(
        sources.into_iter().collect::<Vec<_>>(),
        [(
            "Onslaught".to_owned(),
            vec!["Fervour".to_owned(), "Rage Thirst".to_owned()]
        )]
    );
    Ok(())
}
