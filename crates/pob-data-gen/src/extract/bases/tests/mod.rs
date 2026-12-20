//! Synthetic-install tests for `PoE` 1 base extraction, unfinished-update reporting, and data
//! parity ledger enforcement.

mod fixture;

use std::collections::BTreeMap;
use std::fs;

use pob_core::Game;
use pob_game_files::DatColumn;
use pob_game_files::testing::{Layout, spec_lua, write_install};

use super::{BasesConfig, extract_bases};
use crate::extract::data_parity::check_bases_parity;
use crate::game_data::BaseItemDef;
use fixture::{
    POE1_BUILD, fresh_temp_dir, poe1_schema, poe1_table_files, poe1_text_files, write_plist,
};

#[test]
fn extracts_poe1_bases_with_tags_implicits_stats_flasks_and_tinctures() -> Result<(), String> {
    let root = fresh_temp_dir("poe1")?;
    let schema_defs = poe1_schema();
    let spec_refs: Vec<(&str, &[DatColumn])> = schema_defs
        .iter()
        .map(|(name, cols)| (*name, cols.as_slice()))
        .collect();
    let spec_path = root.join("spec.lua");
    fs::write(&spec_path, spec_lua(&spec_refs)).map_err(|err| err.to_string())?;

    let mut files_owned = poe1_text_files();
    files_owned.extend(poe1_table_files(&schema_defs)?);
    let files_refs: Vec<(&str, &[u8])> = files_owned
        .iter()
        .map(|(path, bytes)| (*path, bytes.as_slice()))
        .collect();
    let install_dir = root.join("install");
    fs::create_dir_all(&install_dir).map_err(|err| err.to_string())?;
    write_install(&install_dir, Layout::GgpkV3, &files_refs).map_err(|err| err.to_string())?;
    write_plist(&install_dir, "Path of Exile", POE1_BUILD)?;

    let extracted = extract_bases(&BasesConfig {
        game: Game::Poe1,
        install: install_dir.join("Content.ggpk"),
        spec: spec_path,
        client_build: POE1_BUILD,
    })?;
    verify_poe1_extracted(&extracted.bases)?;

    let report = check_bases_parity(
        Game::Poe1,
        &extracted.bases,
        &extracted.bases,
        &root.join("ledger"),
        None,
    )?;
    assert!(report.is_clean());
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

fn verify_poe1_extracted(bases: &[BaseItemDef]) -> Result<(), String> {
    assert_eq!(bases.len(), 4);
    let by_name: BTreeMap<&str, &BaseItemDef> =
        bases.iter().map(|b| (b.name.as_str(), b)).collect();
    assert!(!by_name.contains_key("Royale Ring"));

    let ring = by_name["Coral Ring"];
    assert_eq!(ring.item_type, "Ring");
    assert_eq!(ring.tags, ["custom_ring", "default", "ring"]);
    assert_eq!(
        ring.influence_tags.get("shaper").map(String::as_str),
        Some("ring_shaper")
    );
    assert_eq!(ring.implicit.as_deref(), Some("+(20-30) to maximum Life"));
    assert_eq!(ring.implicit_mod_types, vec![vec!["life"]]);
    assert_eq!(ring.req_level, 8);
    assert_eq!(
        ring.flavour_text,
        vec!["Bound in coral.", "", "^8Tide note"]
    );

    let vest = by_name["Plate Vest"];
    assert_eq!(vest.sub_type.as_deref(), Some("Armour"));
    assert_eq!(vest.socket_limit, Some(6));
    assert_eq!((vest.req_level, vest.req_str), (6, 12));
    let armor = vest.armor.as_ref().ok_or("missing armor")?;
    assert_eq!(
        (armor.armor_min, armor.armor_max, armor.movement_penalty),
        (19.0, 27.0, -5.0)
    );

    let flask = by_name["Quicksilver Flask"]
        .flask
        .as_ref()
        .ok_or("missing flask")?;
    assert_eq!(
        (flask.duration, flask.charges_used, flask.charges_max),
        (6.0, 30.0, 60.0)
    );
    assert_eq!(flask.buff, ["40% increased Movement Speed"]);

    let tinc = by_name["Prismatic Tincture"]
        .tincture
        .as_ref()
        .ok_or("missing tincture")?;
    assert_eq!((tinc.mana_burn, tinc.cooldown), (0.7, 8.0));
    Ok(())
}

#[test]
fn reports_update_not_finished_for_poe1_unfinished_install() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-unfinished")?;
    let install_dir = root.join("install");
    fs::create_dir_all(&install_dir).map_err(|err| err.to_string())?;
    write_install(&install_dir, Layout::Folder, &[("Data/Mods.datc64", b"m")])
        .map_err(|err| err.to_string())?;
    fs::write(install_dir.join("Bundles2/_.index.bin"), []).map_err(|err| err.to_string())?;
    write_plist(&install_dir, "Path of Exile", POE1_BUILD)?;
    let spec_path = root.join("spec.lua");
    fs::write(&spec_path, "return {}\n").map_err(|err| err.to_string())?;

    let err = extract_bases(&BasesConfig {
        game: Game::Poe1,
        install: install_dir,
        spec: spec_path,
        client_build: POE1_BUILD,
    })
    .err()
    .unwrap_or_default();
    assert!(
        err.contains("has not finished its update"),
        "expected UpdateNotFinished error, got: {err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
