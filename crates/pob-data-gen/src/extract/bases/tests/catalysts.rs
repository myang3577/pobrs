//! The `PoE` 2 catalysts from synthetic `AlternateQualityTypes`, `ModEffectStats`, and `Tags`
//! tables.

use pob_game_files::testing::datc64;
use pob_game_files::{ColumnType, DatColumn, DatTable, Value};

use super::super::catalysts::poe2_catalysts;
use crate::game_data::CatalystDef;

fn column(name: &str, ty: ColumnType, list: bool) -> DatColumn {
    DatColumn {
        name: name.to_owned(),
        ty,
        list,
    }
}

fn table(columns: &[DatColumn], rows: &[Vec<Value>]) -> Result<DatTable, String> {
    DatTable::parse(datc64(columns, rows)?, columns.to_vec()).map_err(|err| err.to_string())
}

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

/// Only the jewellery row is a catalyst. The Refined catalyst of jewels shares its tags.
#[test]
fn poe2_catalysts_take_the_tags_of_their_mod_effect_stat() -> Result<(), String> {
    let quality_types = table(
        &[
            column("Id", ColumnType::String, false),
            column("Description", ColumnType::String, false),
            column("BaseItemType", ColumnType::Key, false),
            column("ModEffectStat", ColumnType::Key, false),
        ],
        &[
            vec![
                text("JewelleryQualityDefence"),
                text("Quality (Defence Modifiers)"),
                Value::Key(Some(0)),
                Value::Key(Some(0)),
            ],
            vec![
                text("CurrencyJewelQualityDefences"),
                text("Quality (Defence Modifiers)"),
                Value::Key(Some(1)),
                Value::Key(Some(0)),
            ],
        ],
    )?;
    let base_items = table(
        &[column("Name", ColumnType::String, false)],
        &[
            vec![text("Carapace Catalyst")],
            vec![text("Refined Carapace Catalyst")],
        ],
    )?;
    let effect_stats = table(
        &[
            column("Stats", ColumnType::Key, false),
            column("Tags", ColumnType::Key, true),
        ],
        &[vec![
            Value::Key(None),
            Value::List(vec![Value::Key(Some(1)), Value::Key(Some(0))]),
        ]],
    )?;
    let tags = table(
        &[column("Id", ColumnType::String, false)],
        &[vec![text("armour")], vec![text("defences")]],
    )?;

    assert_eq!(
        poe2_catalysts(&quality_types, &base_items, &effect_stats, &tags)?,
        [CatalystDef {
            id: "JewelleryQualityDefence".to_owned(),
            name: "Carapace".to_owned(),
            quality_line: "Quality (Defence Modifiers)".to_owned(),
            tags: vec!["defences".to_owned(), "armour".to_owned()],
        }]
    );
    Ok(())
}
