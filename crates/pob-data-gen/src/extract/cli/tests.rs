use std::env;
use std::fs;

use serde_json::json;

use super::replace_json_table;
use crate::game_data::UniqueItemDef;

#[test]
fn replace_table_replaces_read_only_file_atomically() -> Result<(), Box<dyn std::error::Error>> {
    let dir = env::temp_dir().join(format!("pob-data-gen-atomic-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let target = dir.join("game-data-poe1.json");
    fs::write(
        &target,
        serde_json::to_string(&json!({
            "game": "poe1"
        }))?,
    )?;
    let mut perms = fs::metadata(&target)?.permissions();
    perms.set_readonly(true);
    fs::set_permissions(&target, perms)?;

    replace_json_table(&target, "uniques", &Vec::<serde_json::Value>::new())?;

    let temp = target.with_file_name(format!("game-data-poe1.json.{}.tmp", std::process::id()));
    assert!(!temp.exists());
    assert!(fs::read_to_string(&target)?.contains("\"uniques\":[]"));
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn replace_table_sorts_object_keys_recursively() -> Result<(), Box<dyn std::error::Error>> {
    let dir = env::temp_dir().join(format!("pob-data-gen-sorted-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let target = dir.join("game-data-poe1.json");
    fs::write(&target, r#"{"zeta":1,"game":"poe1"}"#)?;

    let uniques = vec![UniqueItemDef {
        name: "That Which Was Taken".to_owned(),
        base_name: "Crimson Jewel".to_owned(),
        item_type: "Jewel".to_owned(),
        raw: "Rarity: UNIQUE\nThat Which Was Taken\nCrimson Jewel".to_owned(),
        league: None,
        source: None,
        req_level: 0,
        req_str: 0,
        req_dex: 0,
        req_int: 0,
    }];
    replace_json_table(&target, "uniques", &uniques)?;

    let written = fs::read_to_string(&target)?;
    let _ = fs::remove_dir_all(&dir);
    let game_pos = written.find("\"game\"");
    let uniques_pos = written.find("\"uniques\"");
    let zeta_pos = written.find("\"zeta\"");
    assert!(game_pos < uniques_pos && uniques_pos < zeta_pos);
    let base_pos = written.find("\"base_name\"");
    let name_pos = written.find("\"name\"");
    assert!(base_pos.is_some() && base_pos < name_pos);
    Ok(())
}
