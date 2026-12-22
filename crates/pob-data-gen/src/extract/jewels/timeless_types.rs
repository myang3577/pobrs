//! The kinds of timeless jewel from the client table `AlternateTreeVersions`, with the keystones
//! of their conquerors from `AlternatePassiveSkills`.

use std::path::Path;

use pob_core::Game;
use serde_json::{Value, json};

use crate::assets::game_files::OpenInstall;
use crate::extract::cli::{parse_game, replace_json_table};
use crate::extract::tables::{
    col_int, col_int_list, col_key, col_str, open_pinned_install, read_table,
};
use crate::game_data::{TimelessJewelTypeDef, TimelessKeystoneDef};

/// `PassiveType` of a keystone in `AlternatePassiveSkills`.
const KEYSTONE: i32 = 4;

/// The `Id` column of `AlternateTreeVersions`.
const fn id_column(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Id",
        Game::Poe2 => "ConquerorType",
    }
}

fn byte(value: i32, what: &str) -> Result<u8, String> {
    u8::try_from(value).map_err(|err| format!("invalid {what} {value}: {err}"))
}

/// The jewel types that have alternate passives, in row order, with their keystones.
fn extract(install: &OpenInstall) -> Result<Vec<TimelessJewelTypeDef>, String> {
    let table = |name| read_table(&install.files, &install.schema, install.game, name);
    let versions = table("AlternateTreeVersions")?;
    let passives = table("AlternatePassiveSkills")?;
    let mut types: Vec<TimelessJewelTypeDef> = Vec::new();
    for row in passives.rows() {
        let version = col_key(row, "AlternateTreeVersionsKey")?
            .ok_or_else(|| format!("AlternatePassiveSkills row {} has no version", row.index()))?;
        let version_row = versions
            .row(version)
            .ok_or_else(|| format!("AlternatePassiveSkills names missing version {version}"))?;
        let id = col_str(version_row, id_column(install.game))?;
        let position = if let Some(position) = types.iter().position(|kind| kind.id == id) {
            position
        } else {
            let row = u8::try_from(version)
                .map_err(|err| format!("invalid AlternateTreeVersions row {version}: {err}"))?;
            let keystones = Vec::new();
            types.push(TimelessJewelTypeDef { id, row, keystones });
            types.len() - 1
        };
        if col_int_list(row, "PassiveType")?.contains(&KEYSTONE) {
            types[position].keystones.push(TimelessKeystoneDef {
                conqueror_index: byte(col_int(row, "ConquerorIndex")?, "ConquerorIndex")?,
                conqueror_version: byte(col_int(row, "ConquerorVersion")?, "ConquerorVersion")?,
                passive: col_str(row, "Id")?,
            });
        }
    }
    types.sort_by_key(|kind| kind.row);
    if types.is_empty() {
        return Err(format!(
            "no timeless jewel type extracted for {}",
            install.game
        ));
    }
    Ok(types)
}

/// `merge-timeless-jewel-types`: writes `timeless_jewel_types` of the client at the pinned build
/// into the bundle.
fn merge(game: Game, [pins, install, bundle]: [&Path; 3]) -> Result<Value, String> {
    let (install, _, _) = open_pinned_install(game, pins, install)?;
    let types = extract(&install)?;
    replace_json_table(bundle, "timeless_jewel_types", &types)?;
    Ok(json!({ "game": game, "timeless_jewel_types": types.len() }))
}

/// Dispatches `merge-timeless-jewel-types`. Returns `None` for other commands.
pub(in crate::extract) fn dispatch_timeless_types_cli(
    args: &[String],
) -> Option<Result<(Value, Option<String>), String>> {
    match args {
        [cmd, game, pins, install, bundle] if cmd == "merge-timeless-jewel-types" => {
            Some(parse_game(game).and_then(|game| {
                let paths = [pins, install, bundle].map(|path| Path::new(path.as_str()));
                merge(game, paths).map(|value| (value, None))
            }))
        }
        _ => None,
    }
}
