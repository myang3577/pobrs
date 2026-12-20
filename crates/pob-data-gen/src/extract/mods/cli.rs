//! Reads and writes the modifier table used by extraction and data parity.

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde_json::{Value, json};

use crate::assets::export::replace_file_atomic;
use crate::assets::game_files::GameInstall;
use crate::extract::data_parity::mods::ModsTable;

pub(in crate::extract) fn read_mods_table(path: &str) -> Result<ModsTable, String> {
    let bytes = fs::read(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    serde_json::from_slice(&bytes).map_err(|err| format!("invalid mods in {path}: {err}"))
}

pub(in crate::extract) fn run_export_mods(
    game: Game,
    install: &str,
    spec: &str,
    client_build: u32,
    out_path: &str,
) -> Result<(Value, Option<String>), String> {
    let install = GameInstall {
        install: PathBuf::from(install),
        spec: PathBuf::from(spec),
        client_build,
    };
    let mods = super::extract_mods(game, &install)?;
    let text = serde_json::to_string(&mods)
        .map_err(|error| format!("failed to serialize mods: {error}"))?;
    replace_file_atomic(Path::new(out_path), &text)?;
    Ok((
        json!({ "game": game, "table": "mods", "source": "client", "client_build": client_build }),
        None,
    ))
}
