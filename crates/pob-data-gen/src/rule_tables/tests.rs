//! The rule tables of the committed `data-src/` build the keys of the committed `data/`. The keys
//! that also read the game files (vestigial modifiers, rare-like unique bases, jewel radii, and
//! the `data.misc` expressions) need an export with the game installs.

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{config_options, constants, display, items, jewels, lua_number, weapon_types};
use crate::game_data::{GemDef, PantheonDef, PantheonSoulDef};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn data_src() -> PathBuf {
    repo().join("data-src")
}

fn committed<T: for<'de> Deserialize<'de>>(name: &str) -> Result<T, String> {
    super::read_json(&repo().join("data").join(name))
}

/// The keys of a committed game data bundle that the rule tables write.
#[derive(Deserialize)]
struct CommittedBundle {
    bases: Value,
    gems: Vec<GemDef>,
    config_options: Value,
    #[serde(default)]
    renamed_bases: Value,
    #[serde(default)]
    crucible: Map<String, Value>,
    legion: Value,
    #[serde(default)]
    timeless_index: Value,
    weapon_types: Value,
    #[serde(default)]
    pantheons: Vec<PantheonDef>,
}

#[test]
fn lua_number_writes_integral_values_without_a_fraction() -> Result<(), String> {
    assert_eq!(lua_number(90.0)?.to_string(), "90");
    assert_eq!(lua_number(-200.0)?.to_string(), "-200");
    assert_eq!(lua_number(0.0175)?.to_string(), "0.0175");
    assert!(lua_number(f64::NAN).is_err());
    Ok(())
}

#[test]
fn game_data_keys_match_the_committed_bundles() -> Result<(), String> {
    for game in [Game::Poe1, Game::Poe2] {
        let bundle: CommittedBundle = committed(&format!("game-data-{game}.json"))?;
        let dir = super::game_dir(&data_src(), game);
        assert_eq!(
            Value::Array(config_options::read(&dir, &bundle.gems, &bundle.pantheons)?),
            bundle.config_options,
            "{game}"
        );
        assert_eq!(
            weapon_types::weapon_types(&dir, &bundle.bases)?,
            bundle.weapon_types,
            "{game}"
        );
        assert_eq!(
            pob_fixtures::weapon_types(game.as_str()),
            bundle.weapon_types,
            "{game} fixture"
        );
        let names = match game {
            Game::Poe1 => jewels::abyss_notable_names(&dir)?,
            Game::Poe2 => {
                assert_eq!(items::renamed_bases(&dir)?, bundle.renamed_bases);
                Map::new()
            }
        };
        assert_eq!(jewels::legion(&dir, names)?, bundle.legion, "{game}");
        if game == Game::Poe1 {
            assert_eq!(jewels::timeless_index(&dir)?, bundle.timeless_index);
            let mut crucible = Map::new();
            items::merge_crucible_uniques(&dir, &mut crucible)?;
            for key in ["caster_uniques", "minion_uniques"] {
                assert_eq!(crucible.get(key), bundle.crucible.get(key), "{key}");
            }
        }
    }
    Ok(())
}

#[test]
fn a_new_transfigured_gem_joins_the_skill_rules_of_its_base_gem() -> Result<(), String> {
    let mut bundle: CommittedBundle = committed("game-data-poe1.json")?;
    let base = bundle
        .gems
        .iter()
        .find(|gem| gem.name == "Bladestorm")
        .ok_or("no Bladestorm gem")?
        .clone();
    bundle.gems.push(GemDef {
        id: format!("{}AltZ", base.id),
        name: "Bladestorm of Testing".to_owned(),
        ..base
    });
    let dir = super::game_dir(&data_src(), Game::Poe1);
    let sections = config_options::read(&dir, &bundle.gems, &bundle.pantheons)?;
    let heading = sections
        .iter()
        .filter_map(|section| section["headings"].as_array())
        .flatten()
        .find(|heading| heading["label"] == "Bladestorm:")
        .ok_or("no Bladestorm heading")?;
    assert_eq!(
        heading["visibility"],
        json!([{
            "kind": "ifSkill",
            "values": ["bladestorm", "bladestorm of testing", "bladestorm of uncertainty"],
        }])
    );
    Ok(())
}

/// The choices of the option `name` as `(value, label, tooltip)`.
fn choices(sections: &[Value], name: &str) -> Vec<(String, String, String)> {
    let text = |choice: &Value, key: &str| choice[key].as_str().unwrap_or_default().to_owned();
    sections
        .iter()
        .filter_map(|section| section["options"].as_array())
        .flatten()
        .filter(|option| option["name"] == name)
        .filter_map(|option| option["choices"].as_array())
        .flatten()
        .map(|choice| {
            let value = text(choice, "value");
            (value, text(choice, "label"), text(choice, "tooltip"))
        })
        .collect()
}

#[test]
fn the_pantheon_gods_of_the_data_are_the_god_choices() -> Result<(), String> {
    let mut bundle: CommittedBundle = committed("game-data-poe1.json")?;
    bundle.pantheons.push(PantheonDef {
        id: "Testgod".to_owned(),
        major: true,
        souls: vec![
            PantheonSoulDef {
                name: "Soul of Testgod".to_owned(),
                lines: vec!["Line 1".to_owned(), "Line 2".to_owned()],
            },
            PantheonSoulDef {
                name: "Herald".to_owned(),
                lines: vec!["Line 3".to_owned()],
            },
        ],
    });
    let dir = super::game_dir(&data_src(), Game::Poe1);
    let sections = config_options::read(&dir, &bundle.gems, &bundle.pantheons)?;
    let major = choices(&sections, "pantheonMajorGod");
    assert_eq!(major.first().map(|choice| choice.0.as_str()), Some("None"));
    assert_eq!(
        major.last(),
        Some(&(
            "Testgod".to_owned(),
            "Soul of Testgod".to_owned(),
            "Soul of Testgod\nLine 1\nLine 2\n\nHerald\nLine 3\n".to_owned(),
        ))
    );
    let minor = choices(&sections, "pantheonMinorGod");
    assert!(minor.iter().all(|choice| choice.0 != "Testgod"));
    assert_eq!(
        major.len() + minor.len(),
        bundle.pantheons.len() + 2,
        "each god and each Nothing choice"
    );

    bundle.pantheons.retain(|god| god.major);
    let error = config_options::read(&dir, &bundle.gems, &bundle.pantheons).err();
    assert!(
        error.is_some_and(|error| error.contains("no minor pantheon god")),
        "a list of gods needs a god"
    );
    Ok(())
}

#[test]
fn display_lists_match_the_committed_files() -> Result<(), String> {
    let out = std::env::temp_dir().join(format!("pobrs-display-{}", std::process::id()));
    fs::create_dir_all(&out).map_err(|err| err.to_string())?;
    for game in [Game::Poe1, Game::Poe2] {
        let name = format!("display-{game}.json");
        let expected: Value = committed(&name)?;
        let commit = expected["upstream_commit"].as_str().ok_or("no commit")?;
        let path = out.join(&name);
        display::export(game, commit, &data_src(), &path)?;
        assert_eq!(super::read_json::<Value>(&path)?, expected, "{game}");
    }
    fs::remove_dir_all(&out).map_err(|err| err.to_string())
}

#[test]
fn constants_match_the_committed_files() -> Result<(), String> {
    for game in [Game::Poe1, Game::Poe2] {
        let expected: Value = committed(&format!("constants-{game}.json"))?;
        let source = constants::read_source(&data_src(), game)?;
        assert_eq!(
            serde_json::to_value(constants::high_precision_mods(&source.high_precision_mods))
                .map_err(|err| err.to_string())?,
            expected["high_precision_mods"],
            "{game}"
        );
        // The entries that are numbers in the source. The export evaluates the others with the
        // game constants of the game files.
        for (name, number) in constants::misc_numbers(&data_src(), game)? {
            assert_eq!(
                expected["misc_constants"][&name],
                lua_number(number)?,
                "{game} {name}"
            );
        }
    }
    Ok(())
}

fn weapon_base(name: &str, item_type: &str, tags: &[&str], weapon: bool) -> Value {
    json!({ "name": name, "item_type": item_type, "sub_type": null, "tags": tags,
        "weapon": weapon.then(|| json!({})) })
}

fn build_weapon_types(source: &str, bases: &[Value]) -> Result<Value, String> {
    let source = toml::from_str(source).map_err(|err| err.to_string())?;
    let bases = Vec::<weapon_types::Base>::deserialize(Value::Array(bases.to_vec()))
        .map_err(|err| err.to_string())?;
    serde_json::to_value(weapon_types::build(source, &bases)?).map_err(|err| err.to_string())
}

#[test]
fn a_weapon_type_takes_its_hands_from_the_tags_of_its_bases() -> Result<(), String> {
    let source = r#"
        "Staff" = { flag = "Staff", melee = true, label = "Quarterstaff" }
        "Warstaff" = { flag = "Warstaff", melee = true }
    "#;
    let mut warstaff = weapon_base("Long Quarterstaff", "Staff", &["twohand"], true);
    warstaff["sub_type"] = json!("Warstaff");
    let caster = weapon_base("Ashen Staff", "Staff", &["twohand", "staff"], false);
    assert_eq!(
        build_weapon_types(source, &[warstaff.clone(), caster])?,
        json!({
            "Staff": { "flag": "Staff", "one_hand": false, "melee": true, "label": "Quarterstaff" },
            "Warstaff": { "flag": "Warstaff", "one_hand": false, "melee": true, "label": null },
        })
    );
    let one_hand = weapon_base("Odd Staff", "Staff", &["onehand"], true);
    assert_eq!(
        build_weapon_types(source, &[warstaff, one_hand]),
        Err("the bases of the weapon type Staff differ in hands".to_owned())
    );
    Ok(())
}

#[test]
fn each_weapon_base_needs_a_weapon_type() {
    let source = r#""Bow" = { flag = "Bow", melee = false }"#;
    let bow = weapon_base("Short Bow", "Bow", &["twohand"], true);
    let rod = weapon_base("Fishing Rod", "Fishing Rod", &["twohand"], true);
    assert_eq!(
        build_weapon_types(source, &[bow, rod]),
        Err("weapon_types.toml has no item type Fishing Rod of the weapon Fishing Rod".to_owned())
    );
    let gamble = weapon_base("Random Bow", "Bow", &["default"], false);
    assert_eq!(
        build_weapon_types(source, &[gamble]),
        Err("no base of the weapon type Bow has a onehand or twohand tag".to_owned())
    );
    let both = weapon_base("Short Bow", "Bow", &["onehand", "twohand"], true);
    assert_eq!(
        build_weapon_types(source, &[both]),
        Err("the base Short Bow has the onehand and twohand tags".to_owned())
    );
}
