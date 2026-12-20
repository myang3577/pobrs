//! Command-line handlers for game-file extraction and data parity.

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde_json::{Value, json};

use super::data_files::cli::{run_data_file_parity, run_export_data_file, run_prepare_data_files};
use super::data_files::extract_runes;
use super::data_parity::mods::check_mods_parity;
use super::mods::cli::{read_mods_table, run_export_mods};
use crate::assets::export::replace_file_atomic;
use crate::assets::game_files::GameInstall;
use crate::extract::bases::{BasesConfig, BasesSummary, extract_bases};
use crate::extract::data_parity::{DataParityReport, check_bases_parity};
use crate::extract::pins::{ExtractedTable, game_pin, parse_pins};
use crate::game_data::{BaseItemDef, GameDataBundle};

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

pub(super) fn parity_summary(report: &DataParityReport) -> (Value, Option<String>) {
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
    replace_file_atomic(data_path, &json_with_table(data_path, key, table)?)
}

/// Returns the text of a game data bundle file with one top-level JSON key replaced and sorted
/// keys. It does not write the file.
///
/// # Errors
///
/// Returns an error if reading or encoding fails.
pub fn json_with_table(
    data_path: &Path,
    key: &str,
    table: &impl serde::Serialize,
) -> Result<String, String> {
    let data_bytes = fs::read(data_path)
        .map_err(|err| format!("failed to read {}: {err}", data_path.display()))?;
    let mut data: Value = serde_json::from_slice(&data_bytes)
        .map_err(|err| format!("invalid JSON in {}: {err}", data_path.display()))?;
    let object = data
        .as_object_mut()
        .ok_or_else(|| "game data is not a JSON object".to_owned())?;
    object.insert(
        key.to_owned(),
        serde_json::to_value(table).map_err(|err| format!("failed to encode {key}: {err}"))?,
    );
    data.sort_all_objects();
    serde_json::to_string(&data).map_err(|err| format!("failed to serialize game data: {err}"))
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
    if let Some(client_build) = pin.extracted_build(ExtractedTable::Runes) {
        let install = GameInstall {
            install: PathBuf::from(install),
            spec: PathBuf::from(spec),
            client_build,
        }
        .open(game)?;
        replace_json_table(
            data_path,
            ExtractedTable::Runes.as_str(),
            &extract_runes(&install)?,
        )?;
    }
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
        [cmd, table, game, install, spec, client_build, out_path] if cmd == "export-data-file" => {
            Some(parse_game(game).and_then(|game| {
                let build = parse_build(client_build)?;
                run_export_data_file([table, install, spec, out_path], game, build)
                    .map(|value| (value, None))
            }))
        }
        [cmd, game, pins, install, spec, out_dir] if cmd == "prepare-extracted-data-files" => {
            Some(parse_game(game).and_then(|game| {
                let pins = read_pins(pins)?;
                run_prepare_data_files(game, game_pin(&pins, game)?, [install, spec, out_dir])
                    .map(|value| (value, None))
            }))
        }
        [
            cmd,
            game,
            install,
            spec,
            client_build,
            pob_src,
            upstream_dir,
            ledger,
            repo,
        ] if cmd == "data-parity-data-files" => Some(parse_game(game).and_then(|game| {
            run_data_file_parity(
                game,
                parse_build(client_build)?,
                [install, spec, pob_src, upstream_dir, ledger, repo],
            )
        })),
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
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;

    use serde_json::json;

    use super::replace_json_table;
    use crate::game_data::UniqueItemDef;

    #[test]
    fn replace_table_replaces_read_only_file_atomically() -> Result<(), Box<dyn std::error::Error>>
    {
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
}
