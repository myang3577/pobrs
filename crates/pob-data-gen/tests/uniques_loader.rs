//! Tests for the `uniques` and `flavour_text` tables of a game data bundle, and the flavour text of
//! bases.

use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn bundle_holds_its_uniques() -> Result<(), serde_json::Error> {
    let with: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "abc", "bases": [], "gems": [], "skills": [],
        "uniques": [{"name": "A", "base_name": "B", "item_type": "Ring", "raw": "Rarity: UNIQUE\nA\nB",
            "league": "Delve", "source": null, "req_level": 5, "req_str": 0, "req_dex": 0,
            "req_int": 12}],
        "rares": [{"name": "C", "base_name": "B", "item_type": "Ring", "raw": "Rarity: RARE\nC\nB"}],
        "viscera": [{"name": "Lesser Scorched Arm", "base_name": "Scorched Arm", "item_type": "Viscera", "raw": "Rarity: NORMAL\nScorched Arm"}],
    })))?;
    assert_eq!(with.uniques.len(), 1);
    assert_eq!(with.viscera.len(), 1);
    assert_eq!(with.viscera[0].name, "Lesser Scorched Arm");
    Ok(())
}

fn flavour_bundle(
    game: &str,
    base: &serde_json::Value,
) -> Result<GameDataBundle, serde_json::Error> {
    let flavour =
        |id: &str, name: &str, text: &[&str]| json!({"id": id, "name": name, "text": text});
    let tables = json!({
        "game": game, "upstream_commit": "test",
        "bases": [base],
        "flavour_text": [
            flavour("UniqueJewel165", "Grand Spectrum", &["A wellspring of vitality bubbling from within."]),
            flavour("UniqueRing2", "Kaom's Way", &["A token from the sea"]),
            flavour("UniqueJewel166", "Grand Spectrum", &["A mountain fortress safe from the storm."]),
        ],
    });
    serde_json::from_value(pob_fixtures::complete_game_data(tables))
}

fn base(name: &str) -> serde_json::Value {
    json!({"name": name, "item_type": "Amulet", "tags": [], "implicit_mod_types": [],
        "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
        "granted_skills_have_no_reservation": false})
}

#[test]
fn the_flavour_texts_of_a_name_keep_the_upstream_order() -> TestResult {
    for game in ["poe1", "poe2"] {
        let data = flavour_bundle(game, &base("Amber Amulet"))?;
        let ids: Vec<_> = data
            .flavour_texts("Grand Spectrum")
            .map(|entry| entry.id.as_str())
            .collect();
        assert_eq!(ids, ["UniqueJewel165", "UniqueJewel166"], "{game}");
        assert_eq!(data.flavour_texts("Missing").count(), 0, "{game}");
    }
    Ok(())
}

#[test]
fn a_base_has_flavour_text_only_when_the_export_writes_it() -> TestResult {
    let mut talisman = base("Black Maw Talisman");
    talisman["flavour_text"] =
        json!(["\"I know where we found our belief in", "the First Ones.\""]);
    let data = flavour_bundle("poe1", &talisman)?;
    let lines = data
        .base_by_name("Black Maw Talisman")
        .map(|base| &base.flavour_text);
    assert_eq!(lines.map(Vec::len), Some(2));

    let data = flavour_bundle("poe1", &base("Amber Amulet"))?;
    let lines = data
        .base_by_name("Amber Amulet")
        .map(|base| &base.flavour_text);
    assert_eq!(lines, Some(&Vec::new()));
    let saved = serde_json::to_value(data.base_by_name("Amber Amulet").ok_or("no base")?)?;
    assert!(saved.get("flavour_text").is_none());
    Ok(())
}

#[test]
fn a_flavour_text_has_an_origin_only_when_the_export_writes_it() -> TestResult {
    let tables = json!({
        "game": "poe2", "upstream_commit": "test", "bases": [],
        "flavour_text": [
            {"id": "FourUniqueBodyStr2", "name": "Blackbraid", "origin": "Ezomyte", "text": ["An Ezomyte endures."]},
            {"id": "FourUniqueJewel9", "name": "From Nothing", "text": ["Nothing"]},
        ],
    });
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(tables))?;
    let origin = |name: &str| {
        data.flavour_texts(name)
            .next()
            .map(|entry| entry.origin.clone())
    };
    assert_eq!(origin("Blackbraid"), Some(Some("Ezomyte".to_owned())));
    assert_eq!(origin("From Nothing"), Some(None));
    let saved = serde_json::to_value(&data.flavour_text[1])?;
    assert!(saved.get("origin").is_none());
    Ok(())
}
