//! Tests for the `Data/Uniques` parser and the optional `uniques` table of a game data bundle.

use std::fs;
use std::path::PathBuf;

use pob_data_gen::game_data::{BaseItemDef, GameDataBundle, parse_uniques_dir, parse_uniques_lua};
use serde_json::json;

const HELMET_LUA: &str = r"-- Item data (c) Grinding Gear Games

return {
-- Helmet: Armour
[[
Abyssus
Ezomyte Burgonet
Variant: Pre 2.2.0
Variant: Current
+(20-25) to all Attributes
{variant:1}+(100-150)% to Melee Critical Strike Multiplier
(100-120)% increased Armour
]],[[
Replica Abyssus
Unknown Base
League: Heist
Implicits: 0
+(20-25) to all Attributes
]],
}
";

fn bases() -> Result<Vec<BaseItemDef>, serde_json::Error> {
    serde_json::from_value(json!([{
        "name": "Ezomyte Burgonet", "item_type": "Helmet", "tags": [], "req_level": 1,
        "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
    }]))
}

#[test]
fn parses_multi_line_blocks_with_base_or_file_item_type() -> Result<(), Box<dyn std::error::Error>>
{
    let uniques = parse_uniques_lua(HELMET_LUA, "helmet", &bases()?);
    assert_eq!(uniques.len(), 2);
    assert_eq!(uniques[0].name, "Abyssus");
    assert_eq!(uniques[0].base_name, "Ezomyte Burgonet");
    assert_eq!(uniques[0].item_type, "Helmet");
    assert!(
        uniques[0]
            .raw
            .starts_with("Rarity: UNIQUE\nAbyssus\nEzomyte Burgonet\nVariant: Pre")
    );
    assert!(uniques[0].raw.ends_with("(100-120)% increased Armour"));
    // Falls back to the file name when the base is not in the bundle.
    assert_eq!(uniques[1].item_type, "Helmet");
    assert!(uniques[1].raw.contains("League: Heist"));
    Ok(())
}

#[test]
fn skips_blocks_with_unknown_base_and_file() {
    assert_eq!(
        parse_uniques_lua(HELMET_LUA, "mystery", &[]),
        [] as [pob_data_gen::game_data::UniqueItemDef; 0]
    );
}

#[test]
fn parses_lua_files_of_a_directory_in_name_order() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("uniques_loader");
    fs::create_dir_all(dir.join("Special"))?;
    fs::write(dir.join("helmet.lua"), HELMET_LUA)?;
    fs::write(
        dir.join("ring.lua"),
        "return {\n[[\nAndvarius\nGold Ring\n+1 to Life\n]],\n}\n",
    )?;
    fs::write(dir.join("notes.txt"), "[[\nIgnored\nBase\n]]")?;
    fs::write(dir.join("Special").join("race.lua"), HELMET_LUA)?;
    let uniques = parse_uniques_dir(&dir, &bases()?)?;
    let names: Vec<_> = uniques.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["Abyssus", "Replica Abyssus", "Andvarius"]);
    assert_eq!(uniques[2].item_type, "Ring");
    assert!(parse_uniques_dir(&dir.join("missing"), &[]).is_err());
    Ok(())
}

#[test]
fn bundle_without_uniques_deserializes_with_an_empty_table() -> Result<(), serde_json::Error> {
    let bundle: GameDataBundle = serde_json::from_value(json!({
        "game": "poe1", "upstream_commit": "abc", "bases": [], "gems": [], "skills": [],
    }))?;
    assert_eq!(
        bundle.uniques,
        [] as [pob_data_gen::game_data::UniqueItemDef; 0]
    );
    let with: GameDataBundle = serde_json::from_value(json!({
        "game": "poe1", "upstream_commit": "abc", "bases": [], "gems": [], "skills": [],
        "uniques": [{"name": "A", "base_name": "B", "item_type": "Ring", "raw": "Rarity: UNIQUE\nA\nB"}],
    }))?;
    assert_eq!(with.uniques.len(), 1);
    Ok(())
}
