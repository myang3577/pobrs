//! Extracts `PoE` 2 Liquid Emotion jewel crafting mappings (`Data/LiquidEmotions.lua` upstream)
//! from `LiquidEmotionOutcomes.datc64`.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_game_files::{GameFiles, SpecSchema};
use serde::{Deserialize, Serialize};

use crate::assets::game_files::GameInstall;
use crate::extract::tables::{
    base_id_and_name, col_int, col_key, col_str, open_game_install, read_table,
};

const JEWEL_BASES: [&str; 4] = ["Ruby", "Sapphire", "Emerald", "Diamond"];
const AFFIX_TYPES: [&str; 2] = ["Prefix", "Suffix"];

/// One Liquid Emotion entry with the fields that `game_data/item_tables/craft_sources.rs` reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LiquidEmotionEntry {
    /// Display name (`BaseItemTypes.Name`).
    pub name: String,
    /// Whether this emotion applies to Time-Lost radius jewels (`RadiusJewel == 1`).
    #[serde(rename = "radiusJewel")]
    pub radius_jewel: bool,
    /// Mapping of jewel base color (`Ruby`, `Sapphire`, `Emerald`, `Diamond`) to
    /// `Prefix`/`Suffix` modifier IDs.
    pub mods: BTreeMap<String, BTreeMap<String, String>>,
}

/// Extracted Liquid Emotion table keyed by `BaseItemTypes.Id`.
pub(crate) type LiquidEmotionTable = BTreeMap<String, LiquidEmotionEntry>;

/// Opens `install`, verifies `client_build`, and extracts the `PoE` 2 Liquid Emotions table.
///
/// # Errors
///
/// Returns an error if `game` is not `PoE` 2, or opening the install / reading tables fails.
pub(crate) fn extract_liquid_emotions(
    game: Game,
    install: &GameInstall,
) -> Result<LiquidEmotionTable, String> {
    if game != Game::Poe2 {
        return Err(format!(
            "liquid_emotions is only defined for poe2, got {game}"
        ));
    }
    let (files, schema) = open_game_install(game, install)?;
    extract_liquid_emotions_from_files(&files, &schema)
}

/// Extracts the `PoE` 2 Liquid Emotions table from already-opened game files and schema.
///
/// # Errors
///
/// Returns an error if any required `.datc64` table or column cannot be read.
pub(crate) fn extract_liquid_emotions_from_files(
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<LiquidEmotionTable, String> {
    let outcomes = read_table(files, schema, Game::Poe2, "LiquidEmotionOutcomes")?;
    let base_items = read_table(files, schema, Game::Poe2, "BaseItemTypes")?;
    let mods_table = read_table(files, schema, Game::Poe2, "Mods")?;

    let mut out = LiquidEmotionTable::new();
    for row in outcomes.rows() {
        let Some((id, name)) = base_id_and_name(row, &base_items)? else {
            continue;
        };
        let radius_jewel = col_int(row, "RadiusJewel")? == 1;
        let mut mods = BTreeMap::new();
        for color in JEWEL_BASES {
            let mut by_affix = BTreeMap::new();
            for affix_type in AFFIX_TYPES {
                let col_name = format!("{color}{affix_type}");
                if let Some(mod_row) = col_key(row, &col_name)?.and_then(|k| mods_table.row(k)) {
                    by_affix.insert(affix_type.to_owned(), col_str(mod_row, "Id")?);
                }
            }
            mods.insert(color.to_owned(), by_affix);
        }
        out.insert(
            id,
            LiquidEmotionEntry {
                name,
                radius_jewel,
                mods,
            },
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use pob_game_files::testing::{Layout, datc64, temp_dir, write_install};
    use pob_game_files::{ColumnType, DatColumn, GameFiles, SpecSchema, Value};

    use super::{AFFIX_TYPES, JEWEL_BASES, extract_liquid_emotions_from_files};

    fn col(name: &str, ty: ColumnType) -> DatColumn {
        DatColumn {
            name: name.to_owned(),
            ty,
            list: false,
        }
    }

    #[test]
    fn extracts_poe2_liquid_emotions_with_radius_flag_and_jewel_mods() -> Result<(), String> {
        let base_cols = [
            col("Id", ColumnType::String),
            col("Name", ColumnType::String),
        ];
        let mod_cols = [col("Id", ColumnType::String)];
        let mut outcome_cols = vec![
            col("BaseItemType", ColumnType::Key),
            col("RadiusJewel", ColumnType::Int),
        ];
        for color in JEWEL_BASES {
            for affix in AFFIX_TYPES {
                outcome_cols.push(col(&format!("{color}{affix}"), ColumnType::Key));
            }
        }

        let mut row = vec![Value::Key(Some(0)), Value::Int(1)];
        for color in JEWEL_BASES {
            for affix in AFFIX_TYPES {
                row.push(Value::Key(
                    (color == "Ruby" && affix == "Prefix").then_some(0),
                ));
            }
        }

        let base_bytes = datc64(
            &base_cols,
            &[vec![
                Value::String("Metadata/Items/Currency/DistilledEmotionTimeLost1".to_owned()),
                Value::String("Ancient Diluted Liquid Ire".to_owned()),
            ]],
        )?;
        let mod_bytes = datc64(
            &mod_cols,
            &[vec![Value::String("JewelRadiusArmour".to_owned())]],
        )?;
        let outcome_bytes = datc64(&outcome_cols, &[row])?;
        let schema = SpecSchema::from_tables(&[
            ("BaseItemTypes", &base_cols),
            ("Mods", &mod_cols),
            ("LiquidEmotionOutcomes", &outcome_cols),
        ]);
        let dir = temp_dir("liquid-emotions").map_err(|err| err.to_string())?;
        write_install(
            &dir,
            Layout::Folder,
            &[
                ("Data/Balance/BaseItemTypes.datc64", &base_bytes),
                ("Data/Balance/Mods.datc64", &mod_bytes),
                ("Data/Balance/LiquidEmotionOutcomes.datc64", &outcome_bytes),
            ],
        )
        .map_err(|err| err.to_string())?;

        let table = extract_liquid_emotions_from_files(
            &GameFiles::open(&dir).map_err(|err| err.to_string())?,
            &schema,
        )?;
        let entry = &table["Metadata/Items/Currency/DistilledEmotionTimeLost1"];
        assert_eq!(entry.name, "Ancient Diluted Liquid Ire");
        assert!(entry.radius_jewel);
        assert_eq!(
            entry.mods["Ruby"].get("Prefix").map(String::as_str),
            Some("JewelRadiusArmour")
        );
        assert!(entry.mods["Diamond"].is_empty());
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
