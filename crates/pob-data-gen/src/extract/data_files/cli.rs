//! Commands that export the data file tables and check their data parity.

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde_json::{Value, json};

use super::{
    DATA_FILE_TABLES, extract_affinities, extract_charm_empowerments, extract_runes,
    extract_stat_lookups, extract_table,
};
use crate::assets::export::replace_file_atomic;
use crate::assets::game_files::{GameInstall, OpenInstall};
use crate::extract::cli::{parse_build, parse_game, read_pins, replace_json_table};
use crate::extract::data_parity::data_files::check_data_file_parity;
use crate::extract::pins::{ExtractedTable, Pin, game_pin};
use crate::game_data::parse_mod_runes;

fn open(game: Game, install: &str, client_build: u32) -> Result<OpenInstall, String> {
    GameInstall::vendored(PathBuf::from(install), client_build).open(game)
}

fn table_by_name(name: &str) -> Result<ExtractedTable, String> {
    ExtractedTable::from_name(name)
        .filter(|table| DATA_FILE_TABLES.contains(table))
        .ok_or_else(|| format!("unknown data file table '{name}'"))
}

/// Dispatches the data file table commands. Returns `None` when `args` is not one of them.
pub(in crate::extract) fn dispatch_data_file_cli(
    args: &[String],
) -> Option<Result<(Value, Option<String>), String>> {
    match args {
        [cmd, table, game, install, client_build, out_path] if cmd == "export-data-file" => {
            Some(parse_game(game).and_then(|game| {
                let build = parse_build(client_build)?;
                run_export_data_file([table, install, out_path], game, build)
                    .map(|value| (value, None))
            }))
        }
        [cmd, game, pins, install, out_dir] if cmd == "prepare-extracted-data-files" => {
            Some(parse_game(game).and_then(|game| {
                let pins = read_pins(pins)?;
                run_prepare_data_files(game, game_pin(&pins, game)?, [install, out_dir])
                    .map(|value| (value, None))
            }))
        }
        [cmd, game, pins, install, data] if cmd == "merge-extracted-runes" => {
            Some(parse_game(game).and_then(|game| {
                merge_extracted_runes(game, pins, install, Path::new(data))
                    .map(|value| (value, None))
            }))
        }
        [
            cmd,
            game,
            install,
            client_build,
            pob_src,
            upstream_dir,
            ledger,
            repo,
        ] if cmd == "data-parity-data-files" => Some(parse_game(game).and_then(|game| {
            run_data_file_parity(
                game,
                parse_build(client_build)?,
                [install, pob_src, upstream_dir, ledger, repo],
            )
        })),
        _ => None,
    }
}

fn write_table(path: &Path, table: &Value) -> Result<(), String> {
    let text =
        serde_json::to_string(table).map_err(|err| format!("failed to serialize table: {err}"))?;
    replace_file_atomic(path, &text)
}

/// `export-data-file`: writes one extracted table.
fn run_export_data_file(
    [table, install, out_path]: [&str; 3],
    game: Game,
    client_build: u32,
) -> Result<Value, String> {
    let table = table_by_name(table)?;
    let install = open(game, install, client_build)?;
    write_table(
        Path::new(out_path),
        &extract_table(table, &install, client_build)?,
    )?;
    Ok(json!({ "game": game, "table": table.as_str(), "client_build": client_build }))
}

/// `prepare-extracted-data-files`: writes `<table>.json` to `out_dir` for each pinned data file
/// table that the trade export and the game data merges read. The runes go into the bundle in
/// `merge-extracted-runes`.
fn run_prepare_data_files(
    game: Game,
    pin: &Pin,
    [install, out_dir]: [&str; 2],
) -> Result<Value, String> {
    fs::create_dir_all(out_dir).map_err(|err| format!("failed to create {out_dir}: {err}"))?;
    let tables: Vec<_> = DATA_FILE_TABLES
        .into_iter()
        .filter(|table| *table != ExtractedTable::Runes && table.exists_in(game))
        .filter_map(|table| pin.extracted_build(table).map(|build| (table, build)))
        .collect();
    let mut written = Vec::new();
    if let Some(&(_, client_build)) = tables.first() {
        let install = open(game, install, client_build)?;
        for (table, _) in tables {
            let path = Path::new(out_dir).join(format!("{}.json", table.as_str()));
            write_table(&path, &extract_table(table, &install, client_build)?)?;
            written.push(table.as_str());
        }
    }
    Ok(json!({ "game": game, "extracted_tables": written }))
}

/// `merge-extracted-runes`: writes the `PoE` 2 runes into a game data bundle. The game install is
/// their only source.
fn merge_extracted_runes(
    game: Game,
    pins_path: &str,
    install: &str,
    data_path: &Path,
) -> Result<Value, String> {
    if game != Game::Poe2 {
        return Err(format!("{game} has no runes"));
    }
    let pins = read_pins(pins_path)?;
    let table = ExtractedTable::Runes;
    let client_build = game_pin(&pins, game)?
        .extracted_build(table)
        .ok_or_else(|| format!("the pins of {game} do not extract runes"))?;
    let install = open(game, install, client_build)?;
    let runes = extract_runes(&install)?;
    if runes.is_empty() {
        return Err(format!("no rune extracted for {game}"));
    }
    replace_json_table(data_path, table.as_str(), &runes)?;
    Ok(json!({ "game": game, "rune_count": runes.len(), "client_build": client_build }))
}

/// Writes the `PoE` 2 charm Wildwood Empowerments, affinities, and stat lookup names into a game
/// data bundle when the pins extract them.
pub(in crate::extract) fn merge_poe2_data_file_tables(
    game: Game,
    pin: &Pin,
    install: &str,
    data_path: &Path,
) -> Result<(), String> {
    if let Some(client_build) = pin.extracted_build(ExtractedTable::CharmEmpowerments) {
        let empowerments = extract_charm_empowerments(&open(game, install, client_build)?)?;
        if empowerments.is_empty() {
            return Err(format!("no charm empowerment extracted for {game}"));
        }
        replace_json_table(
            data_path,
            ExtractedTable::CharmEmpowerments.as_str(),
            &empowerments,
        )?;
    }
    if let Some(client_build) = pin.extracted_build(ExtractedTable::Affinities) {
        let affinities = extract_affinities(&open(game, install, client_build)?)?;
        if affinities.is_empty() {
            return Err(format!("no affinity extracted for {game}"));
        }
        replace_json_table(data_path, ExtractedTable::Affinities.as_str(), &affinities)?;
    }
    if let Some(client_build) = pin.extracted_build(ExtractedTable::StatLookups) {
        let lookups = extract_stat_lookups(&open(game, install, client_build)?)?;
        if lookups.is_empty() {
            return Err(format!("no stat lookup name extracted for {game}"));
        }
        replace_json_table(data_path, ExtractedTable::StatLookups.as_str(), &lookups)?;
    }
    Ok(())
}

/// `data-parity-data-files`: compares every data file table of `game` with upstream's. The
/// upstream tables are `<upstream_dir>/<table>.json`, except the runes, which come from
/// `<pob_src>/Data/ModRunes.lua`.
fn run_data_file_parity(
    game: Game,
    client_build: u32,
    [install, pob_src, upstream_dir, ledger, repo]: [&str; 5],
) -> Result<(Value, Option<String>), String> {
    let install = open(game, install, client_build)?;
    let mut summaries = Vec::new();
    let mut failures = Vec::new();
    for table in DATA_FILE_TABLES
        .into_iter()
        .filter(|table| table.exists_in(game))
    {
        let upstream = if table == ExtractedTable::Runes {
            let path = Path::new(pob_src).join("Data/ModRunes.lua");
            let text = fs::read_to_string(&path)
                .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
            serde_json::to_value(parse_mod_runes(&text)?)
                .map_err(|err| format!("failed to encode upstream runes: {err}"))?
        } else {
            let path = Path::new(upstream_dir).join(format!("{}.json", table.as_str()));
            let bytes = fs::read(&path)
                .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|err| format!("invalid JSON in {}: {err}", path.display()))?
        };
        let extracted = extract_table(table, &install, client_build)?;
        let report = check_data_file_parity(
            game,
            table,
            [extracted, upstream],
            Path::new(ledger),
            Path::new(repo),
        )?;
        let (summary, failure) = crate::extract::cli::parity_summary(&report);
        summaries.push(summary);
        failures.extend(failure);
    }
    let failure = (!failures.is_empty()).then(|| failures.join("\n"));
    Ok((Value::Array(summaries), failure))
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;

    use pob_core::Game;

    use super::merge_extracted_runes;

    #[test]
    fn runes_merge_fails_when_the_pins_do_not_extract_runes()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = env::temp_dir().join(format!("pob-data-gen-runes-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let pins = dir.join("pins.toml");
        fs::write(
            &pins,
            "[poe2]\ncommit = 'c'\nclient_build = 334416\nextracted_tables = ['bases']\n",
        )?;
        let bundle = dir.join("game-data-poe2.json");
        let result = merge_extracted_runes(
            Game::Poe2,
            &pins.to_string_lossy(),
            &dir.to_string_lossy(),
            &bundle,
        );
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(
            result.err().as_deref(),
            Some("the pins of poe2 do not extract runes")
        );
        Ok(())
    }
}
