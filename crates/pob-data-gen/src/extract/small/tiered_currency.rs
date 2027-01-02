//! Extracts the `PoE` 2 currency with a minimum modifier level from `TieredCurrency.datc64`.

use pob_core::Game;
use pob_core::item::escape_ggg_string;
use pob_game_files::{GameFiles, SpecSchema};

use crate::assets::game_files::GameInstall;
use crate::extract::tables::{
    base_id_and_name, col_int, col_key, col_str, index_by_key, open_game_install, read_table,
};
use crate::game_data::TieredCurrencyDef;

/// Opens `install`, verifies `client_build`, and extracts the tiered currency.
///
/// # Errors
///
/// Returns an error if opening the install or reading a table fails.
pub(crate) fn extract_tiered_currency(
    install: &GameInstall,
) -> Result<Vec<TieredCurrencyDef>, String> {
    let (files, schema) = open_game_install(Game::Poe2, install)?;
    extract_from_files(&files, &schema)
}

fn extract_from_files(
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<Vec<TieredCurrencyDef>, String> {
    let table = read_table(files, schema, Game::Poe2, "TieredCurrency")?;
    let base_items = read_table(files, schema, Game::Poe2, "BaseItemTypes")?;
    let items = read_table(files, schema, Game::Poe2, "CurrencyItems")?;
    let item_rows = index_by_key(&items, "BaseItemType")?;
    let mut currency = Vec::new();
    for row in table.rows() {
        let (base_id, name) = base_id_and_name(row, &base_items)?
            .ok_or("a row of TieredCurrency has no base item")?;
        let number = |column| {
            let value = col_int(row, column)?;
            u32::try_from(value).map_err(|_| format!("{name} has the {column} {value}"))
        };
        let item = col_key(row, "BaseItemType")?
            .and_then(|key| items.row(*item_rows.get(&key)?))
            .ok_or_else(|| format!("{name} is not in CurrencyItems"))?;
        currency.push(TieredCurrencyDef {
            tier: number("Tier")?,
            min_modifier_level: number("MinimumModLevel")?,
            description: escape_ggg_string(&col_str(item, "Description")?),
            base_id,
            name,
        });
    }
    Ok(currency)
}

#[cfg(test)]
mod tests {
    use pob_game_files::testing::{Layout, datc64, temp_dir, write_install};
    use pob_game_files::{ColumnType, DatColumn, Value};

    use super::*;

    #[test]
    fn reads_the_currency_with_its_description() -> Result<(), Box<dyn std::error::Error>> {
        let col = |name: &str, ty| DatColumn {
            name: name.to_owned(),
            ty,
            list: false,
        };
        let text = |text: &str| Value::String(text.to_owned());
        let base_cols = [
            col("Id", ColumnType::String),
            col("Name", ColumnType::String),
        ];
        let item_cols = [
            col("BaseItemType", ColumnType::Key),
            col("Description", ColumnType::String),
        ];
        let currency_cols = [
            col("BaseItemType", ColumnType::Key),
            col("Tier", ColumnType::Int),
            col("MinimumModLevel", ColumnType::Int),
        ];
        let bases = datc64(
            &base_cols,
            &[
                vec![text("Exalted1"), text("Exalted Orb")],
                vec![text("Exalted3"), text("Perfect Exalted Orb")],
            ],
        )?;
        let items = datc64(
            &item_cols,
            &[vec![
                Value::Key(Some(1)),
                text("Augments a [ItemRarity|Rare] item"),
            ]],
        )?;
        let orb = vec![Value::Key(Some(1)), Value::Int(3), Value::Int(50)];
        let currency = datc64(&currency_cols, &[orb])?;
        let dir = temp_dir("tiered-currency")?;
        write_install(
            &dir,
            Layout::Folder,
            &[
                ("Data/Balance/BaseItemTypes.datc64", &bases),
                ("Data/Balance/CurrencyItems.datc64", &items),
                ("Data/Balance/TieredCurrency.datc64", &currency),
            ],
        )?;
        let schema = SpecSchema::from_tables(&[
            ("BaseItemTypes", &base_cols),
            ("CurrencyItems", &item_cols),
            ("TieredCurrency", &currency_cols),
        ]);
        let extracted = extract_from_files(&GameFiles::open(&dir)?, &schema)?;
        std::fs::remove_dir_all(&dir)?;
        let expected = TieredCurrencyDef {
            base_id: "Exalted3".to_owned(),
            name: "Perfect Exalted Orb".to_owned(),
            description: "Augments a Rare item".to_owned(),
            tier: 3,
            min_modifier_level: 50,
        };
        assert_eq!(extracted, [expected]);
        Ok(())
    }
}
