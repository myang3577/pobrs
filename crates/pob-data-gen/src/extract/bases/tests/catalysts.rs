//! The `PoE` 2 catalysts from synthetic `AlternateQualityTypes`, `ItemClasses`, `ModEffectStats`,
//! and `Tags` tables.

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

fn keys(keys: &[usize]) -> Value {
    Value::List(keys.iter().map(|&key| Value::Key(Some(key))).collect())
}

/// An `AlternateQualityTypes` row: id, quality line, base item, `ModEffectStats` row, and the
/// `ItemClasses` rows.
fn quality_type(id: &str, line: &str, base: usize, classes: &[usize]) -> Vec<Value> {
    vec![
        text(id),
        text(line),
        Value::Key(Some(base)),
        Value::Key(Some(0)),
        keys(classes),
    ]
}

/// The catalysts of `rows`, with the bases `Carapace Catalyst` and `Refined Carapace Catalyst`,
/// the item classes `Rings`, `Amulets`, and `Jewels`, and one `ModEffectStats` row.
fn catalysts(rows: &[Vec<Value>]) -> Result<Vec<CatalystDef>, String> {
    let quality_types = table(
        &[
            column("Id", ColumnType::String, false),
            column("Description", ColumnType::String, false),
            column("BaseItemType", ColumnType::Key, false),
            column("ModEffectStat", ColumnType::Key, false),
            column("ItemClass", ColumnType::Key, true),
        ],
        rows,
    )?;
    let base_items = table(
        &[
            column("Id", ColumnType::String, false),
            column("Name", ColumnType::String, false),
        ],
        &[
            vec![
                text("Currency/JewelleryDefences"),
                text("Carapace Catalyst"),
            ],
            vec![
                text("Currency/JewelDefences"),
                text("Refined Carapace Catalyst"),
            ],
        ],
    )?;
    let item_classes = table(
        &[column("Name", ColumnType::String, false)],
        &[
            vec![text("Rings")],
            vec![text("Amulets")],
            vec![text("Jewels")],
        ],
    )?;
    let effect_stats = table(
        &[
            column("Stats", ColumnType::Key, false),
            column("Tags", ColumnType::Key, true),
        ],
        &[vec![Value::Key(None), keys(&[1, 0])]],
    )?;
    let tags = table(
        &[column("Id", ColumnType::String, false)],
        &[vec![text("armour")], vec![text("defences")]],
    )?;
    poe2_catalysts(
        &quality_types,
        &base_items,
        &item_classes,
        &effect_stats,
        &tags,
    )
}

/// Only the jewellery row is a catalyst. The Refined catalyst of jewels shares its tags and adds
/// its item class and its base item.
#[test]
fn poe2_catalysts_take_the_tags_and_item_classes_of_their_rows() -> Result<(), String> {
    let defence = "Quality (Defence Modifiers)";
    assert_eq!(
        catalysts(&[
            quality_type("JewelleryQualityDefence", defence, 0, &[0, 1]),
            quality_type("CurrencyJewelQualityDefences", defence, 1, &[2]),
        ])?,
        [CatalystDef {
            id: "JewelleryQualityDefence".to_owned(),
            name: "Carapace".to_owned(),
            base_id: "Currency/JewelleryDefences".to_owned(),
            jewel_base_id: Some("Currency/JewelDefences".to_owned()),
            quality_line: defence.to_owned(),
            tags: vec!["defences".to_owned(), "armour".to_owned()],
            item_classes: vec![
                "Amulets".to_owned(),
                "Jewels".to_owned(),
                "Rings".to_owned()
            ],
        }]
    );
    Ok(())
}

/// A row that is not the Refined catalyst of a jewellery row, a catalyst for no item class, or a
/// catalyst without a Refined catalyst fails the export.
#[test]
fn poe2_catalysts_need_item_classes_and_a_jewellery_row() {
    let defence = "Quality (Defence Modifiers)";
    assert!(
        catalysts(&[
            quality_type("JewelleryQualityDefence", defence, 0, &[0]),
            quality_type(
                "CurrencyJewelQualityLife",
                "Quality (Life Modifiers)",
                1,
                &[2]
            ),
        ])
        .is_err()
    );
    let refined = quality_type("CurrencyJewelQualityDefences", defence, 1, &[]);
    let jewellery = |classes| quality_type("JewelleryQualityDefence", defence, 0, classes);
    assert!(catalysts(&[jewellery(&[]), refined]).is_err());
    assert!(catalysts(&[jewellery(&[0])]).is_err());
}
