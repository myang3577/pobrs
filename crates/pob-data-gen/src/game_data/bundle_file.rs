//! Writes one top-level table of a game data bundle file. The export steps that do not run in
//! `export_game_data.lua` merge their tables this way.

use std::fs;
use std::path::Path;

use crate::assets::export::replace_file_atomic;

/// Replaces one top-level table of a game data file. The file keeps its compact form with sorted
/// object keys, so a table with the same content leaves the file unchanged.
///
/// # Errors
///
/// Returns an error if the file does not read or is not a JSON object, or writing fails.
pub fn replace_table(
    data_path: &Path,
    key: &str,
    table: &impl serde::Serialize,
) -> Result<(), String> {
    let bytes = fs::read(data_path)
        .map_err(|err| format!("failed to read {}: {err}", data_path.display()))?;
    let mut data: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|err| format!("invalid JSON in {}: {err}", data_path.display()))?;
    let object = data
        .as_object_mut()
        .ok_or_else(|| "game data is not a JSON object".to_owned())?;
    object.insert(
        key.to_owned(),
        serde_json::to_value(table).map_err(|err| format!("failed to encode {key}: {err}"))?,
    );
    data.sort_all_objects();
    let text = serde_json::to_string(&data)
        .map_err(|err| format!("failed to serialize game data: {err}"))?;
    replace_file_atomic(data_path, &text)
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use serde_json::json;

    use super::replace_table;

    #[test]
    fn replace_table_replaces_read_only_file_atomically() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = env::temp_dir().join(format!("pob-data-gen-atomic-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let target = dir.join("game-data-poe1.json");
        fs::write(&target, serde_json::to_string(&json!({ "game": "poe1" }))?)?;
        let mut perms = fs::metadata(&target)?.permissions();
        perms.set_readonly(true);
        fs::set_permissions(&target, perms)?;

        replace_table(&target, "uniques", &Vec::<serde_json::Value>::new())?;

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

        let uniques = json!([{ "name": "That Which Was Taken", "base_name": "Crimson Jewel" }]);
        replace_table(&target, "uniques", &uniques)?;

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
