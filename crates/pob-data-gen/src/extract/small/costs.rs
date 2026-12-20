//! Extracts skill cost resources (`Data/Costs.lua` upstream) from `CostTypes.datc64`.

use pob_core::Game;
use pob_game_files::{GameFiles, SpecSchema};

use crate::assets::game_files::GameInstall;
use crate::extract::tables::{col_int, col_str, open_game_install, read_table};
use crate::game_data::CostDef;

/// Opens `install`, verifies `client_build`, and extracts the skill cost table for `game`.
///
/// # Errors
///
/// Returns an error if opening the install or reading `CostTypes.datc64` fails.
pub(crate) fn extract_costs(game: Game, install: &GameInstall) -> Result<Vec<CostDef>, String> {
    let (files, schema) = open_game_install(game, install)?;
    extract_costs_from_files(&files, &schema, game)
}

/// Extracts the skill cost table from already-opened game files and schema.
///
/// # Errors
///
/// Returns an error if `CostTypes.datc64` or any required column cannot be read.
pub(crate) fn extract_costs_from_files(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
) -> Result<Vec<CostDef>, String> {
    let table = read_table(files, schema, game, "CostTypes")?;
    let mut costs = Vec::with_capacity(table.row_count() + 1);
    for row in table.rows() {
        let resource = col_str(row, "Resource")?;
        let raw_text = col_str(row, "ResourceString")?;
        let text = if game == Game::Poe2 && resource.starts_with("Ward") {
            raw_text.replace("Ward", "Runic Ward")
        } else {
            raw_text
        };
        let divisor = f64::from(col_int(row, "Divisor")?);
        costs.push(CostDef {
            resource,
            text,
            divisor,
        });
    }
    costs.push(CostDef {
        resource: "Soul".to_owned(),
        text: "{0} Souls Per Use".to_owned(),
        divisor: 1.0,
    });
    Ok(costs)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use pob_core::Game;
    use pob_game_files::testing::{Layout, datc64, temp_dir, write_install};
    use pob_game_files::{ColumnType, DatColumn, GameFiles, SpecSchema, Value};

    use super::extract_costs_from_files;
    use crate::game_data::CostDef;

    fn col(name: &str, ty: ColumnType) -> DatColumn {
        DatColumn {
            name: name.to_owned(),
            ty,
            list: false,
        }
    }

    #[test]
    fn extracts_poe1_and_poe2_costs_in_row_order_with_soul_and_runic_ward() -> Result<(), String> {
        let cols = [
            col("Resource", ColumnType::String),
            col("ResourceString", ColumnType::String),
            col("Divisor", ColumnType::Int),
        ];
        let rows = [
            vec![
                Value::String("Mana".to_owned()),
                Value::String("{0} Mana".to_owned()),
                Value::Int(1),
            ],
            vec![
                Value::String("WardPerMinute".to_owned()),
                Value::String("{0} Ward per second".to_owned()),
                Value::Int(60),
            ],
        ];
        let bytes = datc64(&cols, &rows)?;
        let schema = SpecSchema::from_tables(&[("CostTypes", &cols)]);

        let dir1 = temp_dir("costs-poe1").map_err(|err| err.to_string())?;
        write_install(&dir1, Layout::Folder, &[("Data/CostTypes.datc64", &bytes)])
            .map_err(|err| err.to_string())?;
        let poe1 = extract_costs_from_files(
            &GameFiles::open(&dir1).map_err(|err| err.to_string())?,
            &schema,
            Game::Poe1,
        )?;
        assert_eq!(
            poe1,
            vec![
                CostDef {
                    resource: "Mana".to_owned(),
                    text: "{0} Mana".to_owned(),
                    divisor: 1.0,
                },
                CostDef {
                    resource: "WardPerMinute".to_owned(),
                    text: "{0} Ward per second".to_owned(),
                    divisor: 60.0,
                },
                CostDef {
                    resource: "Soul".to_owned(),
                    text: "{0} Souls Per Use".to_owned(),
                    divisor: 1.0,
                },
            ]
        );
        let _ = fs::remove_dir_all(&dir1);

        let dir2 = temp_dir("costs-poe2").map_err(|err| err.to_string())?;
        write_install(
            &dir2,
            Layout::Folder,
            &[("Data/Balance/CostTypes.datc64", &bytes)],
        )
        .map_err(|err| err.to_string())?;
        let poe2 = extract_costs_from_files(
            &GameFiles::open(&dir2).map_err(|err| err.to_string())?,
            &schema,
            Game::Poe2,
        )?;
        assert_eq!(poe2[1].text, "{0} Runic Ward per second");
        assert_eq!(poe2[2].resource, "Soul");
        let _ = fs::remove_dir_all(&dir2);
        Ok(())
    }
}
