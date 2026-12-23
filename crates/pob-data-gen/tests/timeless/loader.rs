//! Tests for the Legion tables of a game data bundle and the timeless jewel lookup tables.

use std::fs;
use std::path::{Path, PathBuf};

use pob_data_gen::game_data::GameDataBundle;
use pob_fixtures::{DesktopFixture, write_timeless_table};

const BUNDLE: &str = r##"{
  "minions": {}, "uniques": [], "rares": [], "item_affixes": [], "mod_scalability": {}, "config_options": [], "boss_skills": {}, "flavour_text": [], "stat_descriptions": {"scopes": {}, "value_names": {}}, "costs": [], "weapon_types": {}, "item_types": {},
  "catalysts": [{"id": "JewelleryAttackQuality", "name": "Abrasive", "base_id": "abrasive", "quality_line": "Quality (Attack Modifiers)"}],
  "timeless_jewel_types": [{"id": "Vaal", "row": 1, "keystones": []}],
  "jewel_radii": [{"label": "Large", "size": "Large", "inner": 0, "outer": 1800, "color": "#2222cc", "increased_percent": null}],
  "game": "poe1", "upstream_commit": "test",
  "crucible": {"mods": [], "caster_uniques": [], "minion_uniques": []}, "unique_valid_bases": {}, "bases": [], "gems": [], "skills": [], "skill_types": [],
  "legion": {
    "abyss_notable_names": {},
    "nodes": [{"id": "karui_keystone_1", "name": "Strength of Blood", "stat_lines": ["a"],
               "sorted_stats": [], "stats": []}],
    "additions": []
  },
  "tattoos": [{"name": "Acrobatics", "icon": "icon.png", "active_effect_image": "effect.png",
               "stats": [], "target_type": "Keystone", "target_value": "", "min_connected": 0,
               "legacy": false, "override_type": "KeystoneTattoo"}],
  "enchantments": {"sources": [{"id": "ENDGAME", "label": "Eternal Labyrinth"}], "helmet": {}, "by_type": {}},
  "vestigial_mods": [{"id": "DivergentTest", "unique_title": "Test", "group": "G", "lines": ["+1"], "mod_tags": []}],
  "pantheons": [{"id": "Yugul", "major": false, "souls": [{"name": "Soul of Yugul", "lines": []}]}],
  "timeless_index": {
    "size": 2, "size_notable": 1,
    "nodes": [{"id": 6, "index": 0, "size": 2}, {"id": 529, "index": 1, "size": 3}],
    "local_to_global": [[[0, 337]], [[0, 337]]]
  }
}"##;

#[test]
fn poe1_bundle_needs_its_timeless_tables() -> Result<(), Box<dyn std::error::Error>> {
    let (_, dir, _temp) = load("required")?;
    let bundle = dir.with_file_name("game-data-poe1.json");
    fs::remove_file(dir.join("LethalPride.zip"))?;
    // Upstream has some tables in pieces. The export joins them, and a piece is not a table.
    fs::rename(
        dir.join("AbyssZorath.zip"),
        dir.join("AbyssZorath.zip.part0"),
    )?;
    let err = GameDataBundle::from_path(&bundle).err().unwrap_or_default();
    assert!(err.contains("missing timeless jewel tables"), "{err}");
    assert!(err.ends_with(": LethalPride.zip, AbyssZorath.zip"), "{err}");

    pob_fixtures::write_timeless_tables(dir.parent().ok_or("no parent")?)?;
    fs::write(&bundle, BUNDLE.replace("timeless_index", "unknown"))?;
    let err = GameDataBundle::from_path(&bundle).err().unwrap_or_default();
    assert!(err.contains("no timeless_index"), "{err}");

    // `PoE` 2 has no lookup tables and no tattoos.
    let poe2 = pob_fixtures::complete_game_data(serde_json::json!({
        "game": "poe2", "upstream_commit": "test"
    }));
    fs::write(&bundle, serde_json::to_string(&poe2)?)?;
    fs::remove_dir_all(&dir)?;
    assert!(GameDataBundle::from_path(&bundle).is_ok());
    Ok(())
}

#[test]
fn poe1_bundle_needs_its_tattoos() -> Result<(), Box<dyn std::error::Error>> {
    let (_, dir, _temp) = load("tattoos")?;
    let bundle = dir.with_file_name("game-data-poe1.json");
    fs::write(&bundle, BUNDLE.replace("tattoos", "unknown"))?;
    let err = GameDataBundle::from_path(&bundle).err().unwrap_or_default();
    assert!(err.contains("no tattoos in"), "{err}");
    Ok(())
}

#[test]
fn poe1_bundle_needs_its_pantheon_gods() -> Result<(), Box<dyn std::error::Error>> {
    let (_, dir, _temp) = load("pantheons")?;
    let bundle = dir.with_file_name("game-data-poe1.json");
    fs::write(&bundle, BUNDLE.replace("pantheons", "unknown"))?;
    let err = GameDataBundle::from_path(&bundle).err().unwrap_or_default();
    assert!(err.contains("no pantheons in"), "{err}");
    Ok(())
}

/// Loads [`BUNDLE`] from a new temporary directory `name`, with its timeless tables. Returns the
/// directory of the tables, and the temporary directory, which the drop removes.
fn load(
    name: &str,
) -> Result<(GameDataBundle, PathBuf, DesktopFixture), Box<dyn std::error::Error>> {
    let temp = DesktopFixture::new(&format!("timeless_loader_{name}"))?;
    let dir = temp.root();
    fs::write(dir.join("game-data-poe1.json"), BUNDLE)?;
    pob_fixtures::write_timeless_tables(dir)?;
    let bundle = GameDataBundle::from_path(&dir.join("game-data-poe1.json"))?;
    Ok((bundle, dir.join("timeless"), temp))
}

#[test]
fn reads_legion_tables_and_global_ids() -> Result<(), Box<dyn std::error::Error>> {
    let (bundle, _, _temp) = load("tables")?;
    assert_eq!(
        bundle
            .legion
            .node_by_id("karui_keystone_1")
            .map(|n| n.name.as_str()),
        Some("Strength of Blood")
    );
    assert_eq!(bundle.timeless_index.global_id(2, 0), 337);
    assert_eq!(bundle.timeless_index.global_id(2, 5), 5);
    Ok(())
}

#[test]
fn reads_one_byte_for_each_seed_and_passive() -> Result<(), Box<dyn std::error::Error>> {
    let (bundle, dir, _temp) = load("bytes")?;
    // Lethal Pride: one byte per seed (10000 to 18000) for each indexed passive.
    let mut table = vec![9; 8001];
    table[7] = 0;
    write_timeless_table(&dir.join("LethalPride.zip"), &table)?;
    let lut = bundle.legion_lut(2)?;
    // The first passive has local id 0, which maps to 337.
    assert_eq!(bundle.timeless_lookup(&lut, 10007, 6), vec![337]);
    assert_eq!(bundle.timeless_lookup(&lut, 10008, 6), vec![9]);
    // Seeds out of range and unknown passives find nothing.
    assert_eq!(bundle.timeless_lookup(&lut, 9999, 6), [] as [u32; 0]);
    assert_eq!(bundle.timeless_lookup(&lut, 10007, 1), [] as [u32; 0]);
    Ok(())
}

#[test]
fn reads_glorious_vanity_entries_of_variable_length() -> Result<(), Box<dyn std::error::Error>> {
    let (bundle, dir, _temp) = load("vanity")?;
    // 7901 seeds for each of the two passives, then the data of passive 0 and passive 1.
    let mut table = vec![0; 2 * 7901];
    table[1] = 2; // Passive 0, seed 101.
    table[7901] = 3; // Passive 1, seed 100.
    table.extend([0, 20, 0, 5, 6]);
    write_timeless_table(&dir.join("GloriousVanity.zip"), &table)?;
    let lut = bundle.legion_lut(1)?;
    assert_eq!(bundle.timeless_lookup(&lut, 101, 6), vec![337, 20]);
    assert_eq!(bundle.timeless_lookup(&lut, 100, 529), vec![337, 5, 6]);
    assert_eq!(bundle.timeless_lookup(&lut, 102, 6), [] as [u32; 0]);
    Ok(())
}

/// Checks that the Lethal Pride and the Tecrod table of `bundle` give an error that names the
/// file.
fn assert_unreadable(bundle: &GameDataBundle, dir: &Path) {
    for (err, file) in [
        (bundle.legion_lut(2).err(), "LethalPride.zip"),
        (bundle.abyss_lut(7).err(), "AbyssTecrod.zip"),
    ] {
        let err = err.unwrap_or_default();
        let path = dir.join(file).display().to_string();
        assert!(err.contains(&path), "{file}: {err}");
    }
}

#[test]
fn a_table_that_cannot_be_read_is_an_error() -> Result<(), Box<dyn std::error::Error>> {
    // The tables of the fixture inflate, but they lack the data of the passives.
    let (bundle, dir, _temp) = load("damaged")?;
    assert_unreadable(&bundle, &dir);

    for damage in ["empty", "truncated", "not zlib data"] {
        let (bundle, dir, _temp) = load("damaged")?;
        for file in ["LethalPride.zip", "AbyssTecrod.zip"] {
            write_timeless_table(&dir.join(file), &vec![9; 8001])?;
            let bytes = fs::read(dir.join(file))?;
            let damaged = match damage {
                "empty" => &[],
                "truncated" => &bytes[..bytes.len() / 2],
                text => text.as_bytes(),
            };
            fs::write(dir.join(file), damaged)?;
        }
        assert_unreadable(&bundle, &dir);
        let message = bundle.legion_lut(2).err().unwrap_or_default();
        assert!(
            message.ends_with("is truncated or damaged"),
            "{damage}: {message}"
        );
    }

    let (bundle, dir, _temp) = load("damaged")?;
    fs::remove_dir_all(&dir)?;
    assert_unreadable(&bundle, &dir);
    Ok(())
}

#[test]
fn an_index_that_overflows_the_table_is_an_error() -> Result<(), Box<dyn std::error::Error>> {
    use pob_data_gen::game_data::{TimelessIndex, TimelessNodeIndex};
    let (mut bundle, dir, _temp) = load("overflow")?;
    write_timeless_table(&dir.join("GloriousVanity.zip"), &vec![0; 7901])?;
    let nodes = [(5, 0), (6, u32::MAX)].map(|(id, index)| TimelessNodeIndex {
        id,
        index,
        size: u32::MAX,
    });
    bundle.timeless_index = TimelessIndex {
        size: u32::MAX,
        size_notable: u32::MAX,
        nodes: nodes.to_vec(),
        local_to_global: Vec::new(),
    };
    assert!(bundle.legion_lut(1).is_err() && bundle.legion_lut(2).is_err());
    Ok(())
}
