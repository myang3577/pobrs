//! Synthetic-install tests for `PoE` 1 base extraction, unfinished-update reporting, and data
//! parity ledger enforcement, and synthetic-table tests for the `PoE` 2 catalysts.

mod catalysts;
mod fixture;

use std::collections::BTreeMap;
use std::fs;

use pob_core::Game;
use pob_game_files::testing::{Layout, write_install};
use pob_game_files::{DatColumn, SpecSchema};

use super::{BasesConfig, ExtractedBases, extract_bases};
use crate::assets::game_files::GameInstall;
use crate::extract::data_parity::check_bases_parity;
use crate::game_data::{BaseItemDef, CatalystDef};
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
    let schema = SpecSchema::from_tables(&spec_refs);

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
        install: GameInstall::with_schema(install_dir.join("Content.ggpk"), POE1_BUILD, schema),
    })?;
    verify_poe1_extracted(&extracted.bases)?;
    verify_poe1_item_types(&extracted)?;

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

/// The item types take the flags of their item classes, and only the jewellery row of
/// `AlternateQualityTypes` is a catalyst.
fn verify_poe1_item_types(extracted: &ExtractedBases) -> Result<(), String> {
    let item_type = |name: &str| {
        extracted
            .item_types
            .get(name)
            .ok_or_else(|| format!("no item type {name}"))
    };
    let flask = item_type("Flask")?;
    assert_eq!(flask.class_names, ["Utility Flasks"]);
    assert!(flask.can_be_corrupted && !flask.can_have_influence);
    let tincture = item_type("Tincture")?;
    assert!(!tincture.can_be_corrupted && !tincture.can_have_influence);
    let ring = item_type("Ring")?;
    assert!(ring.can_be_corrupted && ring.can_have_influence);
    assert_eq!(
        extracted.catalysts,
        [CatalystDef {
            id: "JewelleryAttackQuality".to_owned(),
            name: "Abrasive".to_owned(),
            base_id: "Metadata/Items/Currency/CurrencyJewelleryQualityAttack".to_owned(),
            jewel_base_id: None,
            quality_line: "Quality (Attack Modifiers)".to_owned(),
            tags: Vec::new(),
            item_classes: Vec::new(),
        }]
    );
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

    let err = extract_bases(&BasesConfig {
        game: Game::Poe1,
        install: GameInstall::with_schema(install_dir, POE1_BUILD, SpecSchema::from_tables(&[])),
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
