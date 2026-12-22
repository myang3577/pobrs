//! Data parity and bundle merge of the enchantment and jewel tables.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_game_files::{GameFiles, SpecSchema};
use serde_json::Value;

use super::cluster_jewels::{extract_cluster_jewels, extract_cluster_special_skills};
use super::crucible::extract_crucible_mods;
use super::enchantments::extract_enchantments;
use super::legion::extract_legion;
use super::tattoos::extract_tattoos;
use crate::assets::game_files::GameInstall;
use crate::extract::cli::replace_json_table;
use crate::extract::data_parity::DataParityReport;
use crate::extract::data_parity::jewels::{
    check_cluster_jewels_parity, check_crucible_parity, check_enchantments_parity,
    check_legion_parity, check_tattoos_parity,
};
use crate::extract::pins::{ExtractedTable, Pin};
use crate::extract::tables::open_game_install;
use crate::game_data::{
    ClusterJewelDef, ClusterSpecialSkills, CrucibleMod, EnchantmentCatalog, LegionSource, TattooDef,
};

/// The `PoE` 1 tables that the bundle merge takes from the game files.
const POE1_TABLES: [ExtractedTable; 4] = [
    ExtractedTable::Enchantments,
    ExtractedTable::ClusterJewels,
    ExtractedTable::Crucible,
    ExtractedTable::Tattoos,
];

/// Upstream's `Data/ClusterJewels.lua` as `export_upstream_jewels.lua` writes it.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct UpstreamClusterJewels {
    jewels: Vec<ClusterJewelDef>,
    special_skills: ClusterSpecialSkills,
}

fn read_json_file<T: serde::de::DeserializeOwned>(path: &str, label: &str) -> Result<T, String> {
    let bytes = fs::read(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    serde_json::from_slice(&bytes).map_err(|err| format!("invalid {label} in {path}: {err}"))
}

/// Runs `data-parity-<table>` for an enchantment or jewel table. Returns `None` when `cmd` is not
/// one of these commands.
pub(in crate::extract) fn check_jewel_table_parity(
    cmd: &str,
    game: Game,
    [install, client_build, upstream_path, ledger_dir, repo_root]: [&str; 5],
) -> Option<Result<DataParityReport, String>> {
    let table = match cmd {
        "data-parity-enchantments" => ExtractedTable::Enchantments,
        "data-parity-cluster-jewels" => ExtractedTable::ClusterJewels,
        "data-parity-crucible" => ExtractedTable::Crucible,
        "data-parity-tattoos" => ExtractedTable::Tattoos,
        "data-parity-legion" => ExtractedTable::Legion,
        _ => return None,
    };
    Some((|| {
        if table != ExtractedTable::Legion && game != Game::Poe1 {
            return Err(format!("{game} has no {} table", table.as_str()));
        }
        let (files, schema) =
            open_game_install(game, &GameInstall::parse([install, client_build])?)?;
        let ledger = Path::new(ledger_dir);
        let repo = Some(Path::new(repo_root));
        let label = table.as_str();
        match table {
            ExtractedTable::Enchantments => {
                let upstream: EnchantmentCatalog = read_json_file(upstream_path, label)?;
                let extracted = extract_enchantments(&files, &schema)?;
                check_enchantments_parity(&extracted, &upstream, ledger, repo)
            }
            ExtractedTable::ClusterJewels => {
                let upstream: UpstreamClusterJewels = read_json_file(upstream_path, label)?;
                let jewels = extract_cluster_jewels(&files, &schema)?;
                let special_skills = extract_cluster_special_skills(&files, &schema)?;
                check_cluster_jewels_parity(
                    (&jewels, &special_skills),
                    (&upstream.jewels, &upstream.special_skills),
                    ledger,
                    repo,
                )
            }
            ExtractedTable::Crucible => {
                let upstream: Vec<CrucibleMod> = read_json_file(upstream_path, label)?;
                let extracted = extract_crucible_mods(&files, &schema)?;
                check_crucible_parity(&extracted, &upstream, ledger, repo)
            }
            ExtractedTable::Tattoos => {
                let upstream: Vec<TattooDef> = read_json_file(upstream_path, label)?;
                let extracted = extract_tattoos(&files, &schema)?;
                check_tattoos_parity(&extracted, &upstream, ledger, repo)
            }
            ExtractedTable::Legion => {
                let upstream: LegionSource = read_json_file(upstream_path, label)?;
                let extracted = extract_legion(game, &files, &schema)?;
                check_legion_parity(
                    game,
                    (&extracted.nodes, &extracted.additions),
                    (&upstream.nodes, &upstream.additions),
                    ledger,
                    repo,
                )
            }
            other => Err(format!("no jewel data parity for {}", other.as_str())),
        }
    })())
}

/// Replaces the `PoE` 1 enchantment and jewel tables that the pin takes from the game files.
/// It fails when an extracted table is empty.
pub(in crate::extract) fn merge_jewel_tables(
    pin: &Pin,
    install: &str,
    data_path: &Path,
) -> Result<(), String> {
    let Some(client_build) = POE1_TABLES.iter().find_map(|&t| pin.extracted_build(t)) else {
        return Ok(());
    };
    let (files, schema) = open_game_install(
        Game::Poe1,
        &GameInstall::vendored(PathBuf::from(install), client_build),
    )?;
    let switched = |table| pin.extracted_build(table).is_some();
    if switched(ExtractedTable::Enchantments) {
        let enchantments = extract_enchantments(&files, &schema)?;
        require_enchantments(&enchantments)?;
        replace_json_table(data_path, "enchantments", &enchantments)?;
    }
    if switched(ExtractedTable::ClusterJewels) {
        let cluster_jewels = extract_cluster_jewels(&files, &schema)?;
        require_rows(ExtractedTable::ClusterJewels, &cluster_jewels)?;
        replace_json_table(data_path, "cluster_jewels", &cluster_jewels)?;
        let special_skills = extract_cluster_special_skills(&files, &schema)?;
        if special_skills.notable_sort_order.is_empty() || special_skills.keystones.is_empty() {
            return Err("no cluster jewel notable or keystone extracted for poe1".to_owned());
        }
        replace_json_table(data_path, "cluster_special_skills", &special_skills)?;
    }
    if switched(ExtractedTable::Crucible) {
        merge_crucible_mods(&files, &schema, data_path)?;
    }
    if switched(ExtractedTable::Tattoos) {
        let tattoos = extract_tattoos(&files, &schema)?;
        require_rows(ExtractedTable::Tattoos, &tattoos)?;
        replace_json_table(data_path, "tattoos", &tattoos)?;
    }
    Ok(())
}

/// Replaces `crucible.mods` and keeps the unique lists that upstream's Lua writes.
fn merge_crucible_mods(
    files: &GameFiles,
    schema: &SpecSchema,
    data_path: &Path,
) -> Result<(), String> {
    let mods = extract_crucible_mods(files, schema)?;
    require_rows(ExtractedTable::Crucible, &mods)?;
    let bytes = fs::read(data_path)
        .map_err(|err| format!("failed to read {}: {err}", data_path.display()))?;
    let data: Value = serde_json::from_slice(&bytes)
        .map_err(|err| format!("invalid JSON in {}: {err}", data_path.display()))?;
    let mut crucible = match data.get("crucible") {
        Some(Value::Object(section)) => section.clone(),
        Some(_) => return Err("game data field 'crucible' is not a JSON object".to_owned()),
        None => serde_json::Map::new(),
    };
    crucible.insert(
        "mods".to_owned(),
        serde_json::to_value(mods)
            .map_err(|err| format!("failed to encode crucible mods: {err}"))?,
    );
    replace_json_table(data_path, "crucible", &crucible)
}

fn require_rows<T>(table: ExtractedTable, rows: &[T]) -> Result<(), String> {
    if rows.is_empty() {
        return Err(format!("no {} row extracted for poe1", table.as_str()));
    }
    Ok(())
}

fn require_enchantments(catalog: &EnchantmentCatalog) -> Result<(), String> {
    let has_lines = |groups: &BTreeMap<String, BTreeMap<String, Vec<String>>>| {
        groups
            .values()
            .flat_map(BTreeMap::values)
            .any(|lines| !lines.is_empty())
    };
    for (field, groups) in [("helmet", &catalog.helmet), ("by_type", &catalog.by_type)] {
        if !has_lines(groups) {
            return Err(format!("no {field} enchantment extracted for poe1"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{ExtractedTable, require_enchantments, require_rows};
    use crate::game_data::EnchantmentCatalog;

    fn groups(lines: &[&str]) -> BTreeMap<String, BTreeMap<String, Vec<String>>> {
        let lines = lines.iter().map(|&line| line.to_owned()).collect();
        BTreeMap::from([(
            "Boots".to_owned(),
            BTreeMap::from([("HARVEST".to_owned(), lines)]),
        )])
    }

    #[test]
    fn empty_extracted_tables_fail_the_merge() {
        for table in [
            ExtractedTable::ClusterJewels,
            ExtractedTable::Crucible,
            ExtractedTable::Tattoos,
        ] {
            assert!(require_rows::<u8>(table, &[]).is_err(), "{table:?}");
            assert!(require_rows(table, &[1]).is_ok(), "{table:?}");
        }
    }

    #[test]
    fn enchantments_need_helmet_and_item_type_lines() {
        let catalog = |helmet: &[&str], by_type: &[&str]| EnchantmentCatalog {
            helmet: groups(helmet),
            by_type: groups(by_type),
            ..EnchantmentCatalog::default()
        };
        assert!(require_enchantments(&catalog(&["Helmet line"], &["Boots line"])).is_ok());
        for (helmet, by_type) in [
            (&[][..], &["Boots line"][..]),
            (&["Helmet line"][..], &[][..]),
        ] {
            let error = require_enchantments(&catalog(helmet, by_type));
            assert!(error.is_err(), "{helmet:?} {by_type:?}");
        }
        let empty = EnchantmentCatalog::default();
        assert!(require_enchantments(&empty).is_err());
    }
}
