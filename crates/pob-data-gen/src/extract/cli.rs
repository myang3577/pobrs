//! Command-line handlers for game-file extraction and data parity.

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde_json::{Value, json};

use super::data_files::cli::{dispatch_data_file_cli, merge_poe2_data_file_tables};
use super::data_files::keywords::cli::dispatch_keywords_cli;
use super::data_files::trade::cli::dispatch_trade_cli;
use super::data_parity::mods::check_mods_parity;
use super::data_parity::small::{
    check_costs_parity, check_essence_parity, check_flavour_text_parity,
    check_liquid_emotions_parity,
};
use super::data_parity::sources::check_sources;
use super::data_parity::tree::check_tree_parity;
use super::flavour_text::extract_flavour_text;
use super::jewels::cli::{check_jewel_table_parity, merge_jewel_tables};
use super::mods::cli::{read_mods_table, run_export_mods};
use super::monsters::cli::dispatch_monsters_cli;
use super::skills::cli::dispatch_skills_cli;
use super::small::costs::extract_costs;
use super::small::essence::extract_essence;
use super::small::liquid_emotions::extract_liquid_emotions;
use super::stat_descriptions::cli::{merge_stat_descriptions, run_stat_descriptions_parity};
use crate::assets::export::replace_file_atomic;
use crate::assets::game_files::{GameInstall, convert_spec_lua_to_json};
use crate::extract::bases::{BasesConfig, BasesSummary, extract_bases};
use crate::extract::data_parity::{DataParityReport, check_bases_parity};
use crate::extract::pins::{ExtractedTable, Pin, game_pin, parse_pins};
use crate::game_data::{BaseItemDef, GameDataBundle};

/// Parses a command-line game name (`poe1` or `poe2`).
///
/// # Errors
///
/// Returns an error for any other name.
pub fn parse_game(value: &str) -> Result<Game, String> {
    match value {
        "poe1" => Ok(Game::Poe1),
        "poe2" => Ok(Game::Poe2),
        other => Err(format!("unknown game '{other}' (expected poe1 or poe2)")),
    }
}

pub(super) fn parse_build(value: &str) -> Result<u32, String> {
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
    client_build: &str,
    out_path: &str,
) -> Result<Value, String> {
    let extracted = extract_bases(&BasesConfig {
        game,
        install: GameInstall::vendored(PathBuf::from(install), parse_build(client_build)?),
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
pub fn run_data_parity(game: Game, args: [&str; 5]) -> Result<(Value, Option<String>), String> {
    let [install, client_build, upstream_path, ledger_dir, repo_root] = args;
    let extracted = extract_bases(&BasesConfig {
        game,
        install: GameInstall::vendored(PathBuf::from(install), parse_build(client_build)?),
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

pub(in crate::extract) fn parity_summary(report: &DataParityReport) -> (Value, Option<String>) {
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

/// Writes the extracted bases into a game data bundle without validating it. The rule tables and
/// items that later merges build read these bases.
fn merge_extracted_bases(
    game: Game,
    pins_path: &str,
    install: &str,
    data_path: &Path,
) -> Result<Value, String> {
    let pins = read_pins(pins_path)?;
    let table = ExtractedTable::Bases;
    let client_build = game_pin(&pins, game)?
        .extracted_build(table)
        .ok_or_else(|| format!("the pins of {game} do not extract bases"))?;
    let extracted = extract_bases(&BasesConfig {
        game,
        install: GameInstall::vendored(PathBuf::from(install), client_build),
    })?;
    if extracted.bases.is_empty() {
        return Err(format!("no base item extracted for {game}"));
    }
    replace_json_table(data_path, table.as_str(), &extracted.bases)?;
    Ok(json!({ "game": game, "base_count": extracted.bases.len(), "client_build": client_build }))
}

fn merge_extracted_tables(
    game: Game,
    pins_path: &str,
    install: &str,
    data_path: &Path,
) -> Result<Value, String> {
    let pins = read_pins(pins_path)?;
    let pin = game_pin(&pins, game)?;
    if let Some(client_build) = pin.extracted_build(ExtractedTable::Costs) {
        let costs = extract_costs(
            game,
            &GameInstall::vendored(PathBuf::from(install), client_build),
        )?;
        replace_json_table(data_path, ExtractedTable::Costs.as_str(), &costs)?;
    }
    if let Some(client_build) = pin.extracted_build(ExtractedTable::FlavourText) {
        let flavour = extract_flavour_text(
            game,
            &GameInstall::vendored(PathBuf::from(install), client_build),
        )?;
        replace_json_table(data_path, ExtractedTable::FlavourText.as_str(), &flavour)?;
    }
    if let Some(client_build) = pin.extracted_build(ExtractedTable::StatDescriptions) {
        merge_stat_descriptions(
            game,
            &GameInstall::vendored(PathBuf::from(install), client_build),
            data_path,
        )?;
    }
    if game == Game::Poe1 {
        merge_jewel_tables(pin, install, data_path)?;
    }
    merge_poe2_data_file_tables(game, pin, install, data_path)?;
    let bundle = GameDataBundle::from_path(data_path)?;
    if bundle.game != game || bundle.upstream_commit != pin.commit {
        return Err(format!(
            "{} does not match the upstream pin for {game}",
            data_path.display()
        ));
    }
    Ok(json!({
        "base_count": bundle.bases.len(),
        "scope_count": bundle.stat_descriptions.scopes.len(),
    }))
}

pub(in crate::extract) fn read_pins(
    path: &str,
) -> Result<std::collections::BTreeMap<String, Pin>, String> {
    let text = fs::read_to_string(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    parse_pins(&text)
}

fn run_small_parity<T: serde::de::DeserializeOwned>(
    game: Game,
    args: [&str; 5],
    extract: impl FnOnce(Game, &GameInstall) -> Result<T, String>,
    check: impl FnOnce(Game, &T, &T, &Path, Option<&Path>) -> Result<DataParityReport, String>,
) -> Result<(Value, Option<String>), String> {
    let [install, client_build, upstream_path, ledger, repo] = args;
    let extracted = extract(
        game,
        &GameInstall::vendored(PathBuf::from(install), parse_build(client_build)?),
    )?;
    let bytes =
        fs::read(upstream_path).map_err(|err| format!("failed to read {upstream_path}: {err}"))?;
    let upstream: T = serde_json::from_slice(&bytes)
        .map_err(|err| format!("invalid upstream JSON in {upstream_path}: {err}"))?;
    let report = check(
        game,
        &extracted,
        &upstream,
        Path::new(ledger),
        Some(Path::new(repo)),
    )?;
    Ok(parity_summary(&report))
}

fn run_prepare_small<T: serde::Serialize>(
    game: Game,
    table: ExtractedTable,
    [pins_path, install, out_path]: [&str; 3],
    extract: impl FnOnce(Game, &GameInstall) -> Result<T, String>,
) -> Result<(Value, Option<String>), String> {
    let pins = read_pins(pins_path)?;
    let pin = game_pin(&pins, game)?;
    let Some(client_build) = pin.extracted_build(table) else {
        return Ok((
            json!({ "game": game, "table": table.as_str(), "source": "upstream" }),
            None,
        ));
    };
    let extracted = extract(
        game,
        &GameInstall::vendored(PathBuf::from(install), client_build),
    )?;
    let text = serde_json::to_string(&extracted)
        .map_err(|err| format!("failed to serialize {}: {err}", table.as_str()))?;
    replace_file_atomic(Path::new(out_path), &text)?;
    Ok((
        json!({
            "game": game,
            "table": table.as_str(),
            "source": "client",
            "client_build": client_build,
        }),
        None,
    ))
}

/// Dispatches the data parity commands that extract a table from a game install and read
/// `[install, client_build, upstream, ledger, repo]`.
fn dispatch_install_parity(
    cmd: &str,
    game: Game,
    args: [&str; 5],
) -> Option<Result<(Value, Option<String>), String>> {
    match cmd {
        "data-parity-stat-descriptions" => {
            let [install, client_build, upstream, ledger, repo] = args;
            Some(
                GameInstall::parse([install, client_build]).and_then(|install| {
                    let report =
                        run_stat_descriptions_parity(game, &install, [upstream, ledger, repo])?;
                    Ok(parity_summary(&report))
                }),
            )
        }
        "data-parity-costs" => Some(run_small_parity(
            game,
            args,
            extract_costs,
            |g, ext, up, ledger, repo| check_costs_parity(g, ext, up, ledger, repo),
        )),
        "data-parity-flavour-text" => Some(run_small_parity(
            game,
            args,
            extract_flavour_text,
            |g, ext, up, ledger, repo| check_flavour_text_parity(g, ext, up, ledger, repo),
        )),
        "data-parity-essence" => Some(run_small_parity(
            game,
            args,
            extract_essence,
            check_essence_parity,
        )),
        "data-parity-liquid-emotions" => Some(run_small_parity(
            game,
            args,
            extract_liquid_emotions,
            check_liquid_emotions_parity,
        )),
        "data-parity-tree" if game == Game::Poe2 => {
            let [install, client_build, upstream, ledger, repo] = args;
            Some(
                GameInstall::parse([install, client_build]).and_then(|install| {
                    let extracted = crate::tree::export::extract_poe2_tree("1_0", "", &install)?;
                    let report = check_tree_parity(
                        &extracted,
                        Path::new(upstream),
                        Path::new(ledger),
                        Some(Path::new(repo)),
                    )?;
                    Ok(parity_summary(&report))
                }),
            )
        }
        _ => None,
    }
}

/// Dispatches `merge-extracted-bases` and `merge-extracted-tables`.
fn dispatch_merge_cli(args: &[String]) -> Option<Result<(Value, Option<String>), String>> {
    let [cmd, game, pins, install, data] = args else {
        return None;
    };
    let merge = match cmd.as_str() {
        "merge-extracted-bases" => merge_extracted_bases,
        "merge-extracted-tables" => merge_extracted_tables,
        _ => return None,
    };
    Some(
        parse_game(game).and_then(|game| {
            merge(game, pins, install, Path::new(data)).map(|value| (value, None))
        }),
    )
}

/// Dispatches game-file extraction and data parity commands.
/// Returns `None` when `args` does not match an extraction subcommand.
#[must_use]
pub fn dispatch_extract_cli(args: &[String]) -> Option<Result<(Value, Option<String>), String>> {
    match args {
        [cmd, spec_lua, out_json] if cmd == "convert-schema" => Some(
            convert_spec_lua_to_json(Path::new(spec_lua), Path::new(out_json)).map(
                |(table_count, column_count)| {
                    (
                        json!({ "table_count": table_count, "column_count": column_count }),
                        None,
                    )
                },
            ),
        ),
        [cmd, game, install, client_build, out_path] if cmd == "export-bases" => Some(
            parse_game(game)
                .and_then(|g| Ok((run_export_bases(g, install, client_build, out_path)?, None))),
        ),
        [cmd, game, install, client_build, out_path] if cmd == "export-mods" => {
            Some(parse_game(game).and_then(|game| {
                run_export_mods(game, install, parse_build(client_build)?, out_path)
            }))
        }
        [cmd, game, pins, install, out_path] if cmd == "prepare-extracted-mods" => {
            Some(parse_game(game).and_then(|game| {
                let pins = read_pins(pins)?;
                let pin = game_pin(&pins, game)?;
                match pin.extracted_build(ExtractedTable::Mods) {
                    Some(build) => run_export_mods(game, install, build, out_path),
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
        [cmd, game, pins, data_src, upstream_repo] if cmd == "check-sources" => {
            Some(parse_game(game).and_then(|game| {
                check_sources(game, pins, Path::new(data_src), Path::new(upstream_repo))
            }))
        }
        [cmd, data, bases] if cmd == "merge-bases" => {
            Some(run_merge_bases(Path::new(data), Path::new(bases)).map(|val| (val, None)))
        }
        [cmd, game, install, client_build, upstream, ledger, repo] if cmd == "data-parity" => Some(
            parse_game(game)
                .and_then(|g| run_data_parity(g, [install, client_build, upstream, ledger, repo])),
        ),
        [cmd, game, pins, install, out_path] if cmd == "prepare-extracted-essence" => {
            Some(parse_game(game).and_then(|game| {
                run_prepare_small(
                    game,
                    ExtractedTable::Essence,
                    [pins, install, out_path],
                    extract_essence,
                )
            }))
        }
        [cmd, game, pins, install, out_path] if cmd == "prepare-extracted-liquid-emotions" => {
            Some(parse_game(game).and_then(|game| {
                run_prepare_small(
                    game,
                    ExtractedTable::LiquidEmotions,
                    [pins, install, out_path],
                    extract_liquid_emotions,
                )
            }))
        }
        [cmd, game, install, client_build, upstream, ledger, repo]
            if cmd.starts_with("data-parity-") =>
        {
            match parse_game(game) {
                Ok(g) => {
                    let args: [&str; 5] = [install, client_build, upstream, ledger, repo];
                    dispatch_install_parity(cmd, g, args).or_else(|| {
                        check_jewel_table_parity(cmd, g, args)
                            .map(|report| report.map(|report| parity_summary(&report)))
                    })
                }
                Err(err) => Some(Err(err)),
            }
        }
        _ => dispatch_merge_cli(args)
            .or_else(|| dispatch_data_file_cli(args))
            .or_else(|| dispatch_keywords_cli(args))
            .or_else(|| dispatch_skills_cli(args))
            .or_else(|| dispatch_monsters_cli(args))
            .or_else(|| dispatch_trade_cli(args)),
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
