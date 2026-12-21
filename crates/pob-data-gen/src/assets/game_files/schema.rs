//! Vendored `.datc64` table schemas for `PoE` 1 and `PoE` 2 and the sync-time `spec.lua` converter.

use std::fs;
use std::path::Path;

use pob_core::Game;
use pob_game_files::SpecSchema;

use crate::assets::export::replace_file_atomic;

const POE1_SCHEMA_JSON: &str = include_str!("../../../schemas/poe1.json");
const POE2_SCHEMA_JSON: &str = include_str!("../../../schemas/poe2.json");

/// Loads the vendored `.datc64` JSON schema for `game`.
///
/// # Errors
///
/// Returns an error if the embedded schema JSON fails to parse.
pub fn vendored_schema(game: Game) -> Result<SpecSchema, String> {
    let text = match game {
        Game::Poe1 => POE1_SCHEMA_JSON,
        Game::Poe2 => POE2_SCHEMA_JSON,
    };
    SpecSchema::from_json(text)
        .map_err(|err| format!("failed to parse vendored {game} schema: {err}"))
}

/// Converts an upstream `src/Export/spec.lua` file into a vendored JSON schema file and returns
/// `(table_count, column_count)`.
///
/// # Errors
///
/// Returns an error if reading `spec_lua_path`, parsing Lua table definitions, encoding JSON, or
/// writing `out_json_path` fails.
pub fn convert_spec_lua_to_json(
    spec_lua_path: &Path,
    out_json_path: &Path,
) -> Result<(usize, usize), String> {
    let lua = fs::read_to_string(spec_lua_path)
        .map_err(|err| format!("failed to read {}: {err}", spec_lua_path.display()))?;
    let schema = SpecSchema::parse_lua(&lua)
        .map_err(|err| format!("failed to parse {}: {err}", spec_lua_path.display()))?;
    let json = schema
        .to_json()
        .map_err(|err| format!("failed to encode schema JSON: {err}"))?;
    replace_file_atomic(out_json_path, &json)?;
    Ok((schema.table_count(), schema.column_count()))
}
