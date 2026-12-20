//! Command-line handlers for game-file extraction and data parity.

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde_json::{Value, json};

use super::cluster_jewels::extract_cluster_jewels;
use super::crucible::extract_crucible_mods;
use super::data_parity::mods::check_mods_parity;
use super::enchantments::extract_enchantments;
use super::legion::{ExtractedLegion, extract_legion};
use super::mods::cli::{read_mods_table, run_export_mods};
use super::tables::open_game_install;
use super::tattoos::extract_tattoos;
use crate::assets::export::replace_file_atomic;
use crate::extract::bases::{BasesConfig, BasesSummary, extract_bases};
use crate::extract::data_parity::{
    DataParityReport, check_bases_parity, check_cluster_jewels_parity, check_crucible_parity,
    check_enchantments_parity, check_legion_parity, check_tattoos_parity,
};
use crate::extract::pins::{ExtractedTable, game_pin, parse_pins};
use crate::game_data::{
    BaseItemDef, ClusterJewelDef, CrucibleMod, EnchantmentCatalog, GameDataBundle, TattooDef,
};

fn parse_build(value: &str) -> Result<u32, String> {
    value
        .parse()
        .map_err(|err| format!("invalid client build '{value}': {err}"))
}

fn to_json(summary: &impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(summary).map_err(|err| format!("failed to encode summary: {err}"))
}

/// Runs `export-bases`, writes sorted JSON to `out_path`, and returns its JSON summary.
///
/// # Errors
///
/// Returns an error if extraction or serialization fails.
pub fn run_export_bases(
    game: Game,
    install: &str,
    spec: &str,
    client_build: &str,
    out_path: &str,
) -> Result<Value, String> {
    let extracted = extract_bases(&BasesConfig {
        game,
        install: PathBuf::from(install),
        spec: PathBuf::from(spec),
        client_build: parse_build(client_build)?,
    })?;
    let mut encoded = serde_json::to_value(&extracted.bases)
        .map_err(|err| format!("failed to encode bases: {err}"))?;
    encoded.sort_all_objects();
    let text = serde_json::to_string(&encoded)
        .map_err(|err| format!("failed to serialize bases: {err}"))?;
    replace_file_atomic(Path::new(out_path), &text)?;
    to_json(&BasesSummary {
        game: extracted.game,
        client_build: extracted.client_build,
        base_count: extracted.bases.len(),
    })
}

/// Runs `data-parity` for bases and returns `(summary_json, Option<failure_message>)`.
///
/// # Errors
///
/// Returns an error if reading game files, upstream JSON, or the ledger fails.
pub fn run_data_parity(game: Game, args: [&str; 6]) -> Result<(Value, Option<String>), String> {
    let [
        install,
        spec,
        client_build,
        upstream_path,
        ledger_dir,
        repo_root,
    ] = args;
    let extracted = extract_bases(&BasesConfig {
        game,
        install: PathBuf::from(install),
        spec: PathBuf::from(spec),
        client_build: parse_build(client_build)?,
    })?;
    let upstream_bytes =
        fs::read(upstream_path).map_err(|err| format!("failed to read {upstream_path}: {err}"))?;
    let upstream: Vec<BaseItemDef> = serde_json::from_slice(&upstream_bytes)
        .map_err(|err| format!("invalid upstream bases in {upstream_path}: {err}"))?;
    let report = check_bases_parity(
        game,
        &extracted.bases,
        &upstream,
        Path::new(ledger_dir),
        Some(Path::new(repo_root)),
    )?;
    Ok(parity_summary(&report))
}

fn parity_summary(report: &DataParityReport) -> (Value, Option<String>) {
    let summary = json!({
        "game": report.game,
        "table": report.table,
        "extracted_count": report.extracted_count,
        "upstream_count": report.upstream_count,
        "diff_count": report.diffs.len(),
        "ledgered_count": report.ledger.ledgered.len(),
        "new_failure_count": report.ledger.new_failures.len(),
        "stale_count": report.ledger.stale.len(),
        "disallowed_addition_count": report.disallowed_additions.len(),
    });
    let failure = (!report.is_clean()).then(|| report.failure_message());
    (summary, failure)
}

fn mutate_json_bundle(
    data_path: &Path,
    mutate: impl FnOnce(&mut serde_json::Map<String, Value>) -> Result<(), String>,
) -> Result<(), String> {
    let data_bytes = fs::read(data_path)
        .map_err(|err| format!("failed to read {}: {err}", data_path.display()))?;
    let mut data: Value = serde_json::from_slice(&data_bytes)
        .map_err(|err| format!("invalid JSON in {}: {err}", data_path.display()))?;
    let root = data
        .as_object_mut()
        .ok_or_else(|| "game data is not a JSON object".to_owned())?;
    mutate(root)?;
    data.sort_all_objects();
    let text = serde_json::to_string(&data)
        .map_err(|err| format!("failed to serialize game data: {err}"))?;
    replace_file_atomic(data_path, &text)
}

/// Replaces one top-level JSON key of a game data bundle file atomically with sorted keys.
///
/// # Errors
///
/// Returns an error if reading, encoding, or writing the file fails.
pub fn replace_json_table(
    data_path: &Path,
    key: &str,
    table: &impl serde::Serialize,
) -> Result<(), String> {
    let encoded =
        serde_json::to_value(table).map_err(|err| format!("failed to encode {key}: {err}"))?;
    mutate_json_bundle(data_path, |object| {
        object.insert(key.to_owned(), encoded);
        Ok(())
    })
}

/// Replaces the `bases` table of a game data file with a JSON array of [`BaseItemDef`], then
/// validates the whole bundle.
///
/// # Errors
///
/// Returns an error if reading, writing, or validating the bundle fails.
pub fn run_merge_bases(data_path: &Path, bases_path: &Path) -> Result<Value, String> {
    let bases_bytes = fs::read(bases_path)
        .map_err(|err| format!("failed to read {}: {err}", bases_path.display()))?;
    let bases: Vec<BaseItemDef> = serde_json::from_slice(&bases_bytes)
        .map_err(|err| format!("invalid bases in {}: {err}", bases_path.display()))?;
    if bases.is_empty() {
        return Err(format!("no base item in {}", bases_path.display()));
    }
    replace_json_table(data_path, "bases", &bases)?;
    GameDataBundle::from_path(data_path)?;
    Ok(json!({ "base_count": bases.len() }))
}

fn read_json_file<T: serde::de::DeserializeOwned>(path: &str, label: &str) -> Result<T, String> {
    let bytes = fs::read(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    serde_json::from_slice(&bytes).map_err(|err| format!("invalid {label} in {path}: {err}"))
}

fn run_data_parity_table(
    table: &str,
    game: Game,
    args: [&str; 6],
) -> Result<(Value, Option<String>), String> {
    let [
        install,
        spec,
        client_build,
        upstream_path,
        ledger_dir,
        repo_root,
    ] = args;
    let build = parse_build(client_build)?;
    let (files, schema) = open_game_install(game, Path::new(install), Path::new(spec), build)?;
    let ledger = Path::new(ledger_dir);
    let repo = Some(Path::new(repo_root));
    let report = match (table, game) {
        ("enchantments", Game::Poe1) => {
            let extracted = extract_enchantments(&files, &schema)?;
            let upstream: EnchantmentCatalog = read_json_file(upstream_path, "enchantments")?;
            check_enchantments_parity(&extracted, &upstream, ledger, repo)?
        }
        ("cluster_jewels", Game::Poe1) => {
            let extracted = extract_cluster_jewels(&files, &schema)?;
            let upstream: Vec<ClusterJewelDef> = read_json_file(upstream_path, "cluster_jewels")?;
            check_cluster_jewels_parity(&extracted, &upstream, ledger, repo)?
        }
        ("crucible", Game::Poe1) => {
            let extracted = extract_crucible_mods(&files, &schema)?;
            let upstream: Vec<CrucibleMod> = read_json_file(upstream_path, "crucible")?;
            check_crucible_parity(&extracted, &upstream, ledger, repo)?
        }
        ("tattoos", Game::Poe1) => {
            let extracted = extract_tattoos(&files, &schema)?;
            let upstream: Vec<TattooDef> = read_json_file(upstream_path, "tattoos")?;
            check_tattoos_parity(&extracted, &upstream, ledger, repo)?
        }
        ("legion", _) => {
            let extracted = extract_legion(game, &files, &schema)?;
            let upstream: ExtractedLegion = read_json_file(upstream_path, "legion")?;
            check_legion_parity(
                game,
                (&extracted.nodes, &extracted.additions),
                (&upstream.nodes, &upstream.additions),
                ledger,
                repo,
            )?
        }
        _ => {
            return Err(format!(
                "unsupported data parity table '{table}' for {game}"
            ));
        }
    };
    Ok(parity_summary(&report))
}

fn replace_nested_fields(
    data_path: &Path,
    key: &str,
    fields: &[(&str, Value)],
    defaults: &[(&str, Value)],
) -> Result<(), String> {
    mutate_json_bundle(data_path, |root| {
        let entry = root
            .entry(key.to_owned())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        let section = entry
            .as_object_mut()
            .ok_or_else(|| format!("game data field '{key}' is not a JSON object"))?;
        for (field, value) in defaults {
            section
                .entry((*field).to_owned())
                .or_insert_with(|| value.clone());
        }
        for (field, value) in fields {
            section.insert((*field).to_owned(), value.clone());
        }
        Ok(())
    })
}

fn merge_jewel_tables(
    game: Game,
    pin: &super::pins::Pin,
    install: &str,
    spec: &str,
    data_path: &Path,
) -> Result<(), String> {
    let tables = [
        ExtractedTable::Enchantments,
        ExtractedTable::ClusterJewels,
        ExtractedTable::Crucible,
        ExtractedTable::Tattoos,
        ExtractedTable::Legion,
    ];
    let Some(client_build) = tables.iter().find_map(|&t| pin.extracted_build(t)) else {
        return Ok(());
    };
    let (files, schema) =
        open_game_install(game, Path::new(install), Path::new(spec), client_build)?;
    if game == Game::Poe1 {
        merge_poe1_jewel_tables(pin, &files, &schema, data_path)?;
    }
    if pin.extracted_build(ExtractedTable::Legion).is_some() {
        let legion = extract_legion(game, &files, &schema)?;
        let nodes = serde_json::to_value(&legion.nodes)
            .map_err(|err| format!("failed to encode legion nodes: {err}"))?;
        let additions = serde_json::to_value(&legion.additions)
            .map_err(|err| format!("failed to encode legion additions: {err}"))?;
        replace_nested_fields(
            data_path,
            "legion",
            &[("nodes", nodes), ("additions", additions)],
            &[("abyss_notable_names", json!({}))],
        )?;
    }
    Ok(())
}

fn merge_poe1_jewel_tables(
    pin: &super::pins::Pin,
    files: &pob_game_files::GameFiles,
    schema: &pob_game_files::SpecSchema,
    data_path: &Path,
) -> Result<(), String> {
    if pin.extracted_build(ExtractedTable::Enchantments).is_some() {
        replace_json_table(
            data_path,
            "enchantments",
            &extract_enchantments(files, schema)?,
        )?;
    }
    if pin.extracted_build(ExtractedTable::ClusterJewels).is_some() {
        replace_json_table(
            data_path,
            "cluster_jewels",
            &extract_cluster_jewels(files, schema)?,
        )?;
    }
    if pin.extracted_build(ExtractedTable::Crucible).is_some() {
        let mods = serde_json::to_value(extract_crucible_mods(files, schema)?)
            .map_err(|err| format!("failed to encode crucible mods: {err}"))?;
        replace_nested_fields(data_path, "crucible", &[("mods", mods)], &[])?;
    }
    if pin.extracted_build(ExtractedTable::Tattoos).is_some() {
        replace_json_table(data_path, "tattoos", &extract_tattoos(files, schema)?)?;
    }
    Ok(())
}

fn merge_extracted_tables(
    game: Game,
    pins_path: &str,
    install: &str,
    spec: &str,
    data_path: &Path,
) -> Result<Value, String> {
    let pins = read_pins(pins_path)?;
    let pin = game_pin(&pins, game)?;
    let table = ExtractedTable::Bases;
    if let Some(client_build) = pin.extracted_build(table) {
        let extracted = extract_bases(&BasesConfig {
            game,
            install: PathBuf::from(install),
            spec: PathBuf::from(spec),
            client_build,
        })?;
        if extracted.bases.is_empty() {
            return Err(format!("no base item extracted for {game}"));
        }
        replace_json_table(data_path, table.as_str(), &extracted.bases)?;
    }
    merge_jewel_tables(game, pin, install, spec, data_path)?;
    let bundle = GameDataBundle::from_path(data_path)?;
    if bundle.game != game || bundle.upstream_commit != pin.commit {
        return Err(format!(
            "{} does not match the upstream pin for {game}",
            data_path.display()
        ));
    }
    Ok(json!({ "base_count": bundle.bases.len() }))
}

fn read_pins(path: &str) -> Result<std::collections::BTreeMap<String, super::pins::Pin>, String> {
    let text = fs::read_to_string(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    parse_pins(&text)
}

/// Dispatches game-file extraction and data parity commands.
/// Returns `None` when `args` does not match an extraction subcommand.
#[must_use]
pub fn dispatch_extract_cli(args: &[String]) -> Option<Result<(Value, Option<String>), String>> {
    let parse_game = |value: &str| match value {
        "poe1" => Ok(Game::Poe1),
        "poe2" => Ok(Game::Poe2),
        other => Err(format!("unknown game '{other}' (expected poe1 or poe2)")),
    };
    match args {
        [cmd, game, install, spec, client_build, out_path] if cmd == "export-bases" => {
            Some(parse_game(game).and_then(|g| {
                Ok((
                    run_export_bases(g, install, spec, client_build, out_path)?,
                    None,
                ))
            }))
        }
        [cmd, game, install, spec, client_build, out_path] if cmd == "export-mods" => {
            Some(parse_game(game).and_then(|game| {
                run_export_mods(game, install, spec, parse_build(client_build)?, out_path)
            }))
        }
        [cmd, game, pins, install, spec, out_path] if cmd == "prepare-extracted-mods" => {
            Some(parse_game(game).and_then(|game| {
                let pins = read_pins(pins)?;
                let pin = game_pin(&pins, game)?;
                match pin.extracted_build(ExtractedTable::Mods) {
                    Some(build) => run_export_mods(game, install, spec, build, out_path),
                    None => Ok((
                        json!({ "game": game, "table": "mods", "source": "upstream" }),
                        None,
                    )),
                }
            }))
        }
        [cmd, game, extracted, upstream, ledger, repo] if cmd == "data-parity-mods" => {
            Some(parse_game(game).and_then(|game| {
                let report = check_mods_parity(
                    game,
                    read_mods_table(extracted)?,
                    read_mods_table(upstream)?,
                    Path::new(ledger),
                    Path::new(repo),
                )?;
                Ok(parity_summary(&report))
            }))
        }
        [cmd, data, bases] if cmd == "merge-bases" => {
            Some(run_merge_bases(Path::new(data), Path::new(bases)).map(|val| (val, None)))
        }
        [cmd, game, pins, install, spec, data] if cmd == "merge-extracted-tables" => {
            Some(parse_game(game).and_then(|game| {
                merge_extracted_tables(game, pins, install, spec, Path::new(data))
                    .map(|value| (value, None))
            }))
        }
        [
            cmd,
            game,
            install,
            spec,
            client_build,
            upstream,
            ledger,
            repo,
        ] if cmd == "data-parity" => Some(parse_game(game).and_then(|g| {
            run_data_parity(g, [install, spec, client_build, upstream, ledger, repo])
        })),
        [
            cmd,
            table,
            game,
            install,
            spec,
            client_build,
            upstream,
            ledger,
            repo,
        ] if cmd == "data-parity-table" => Some(parse_game(game).and_then(|g| {
            run_data_parity_table(
                table,
                g,
                [install, spec, client_build, upstream, ledger, repo],
            )
        })),
        _ => None,
    }
}
