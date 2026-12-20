//! Synthetic-install tests for `PoE` 1 and `PoE` 2 flavour text extraction.

use std::fs;

use pob_core::Game;
use pob_game_files::testing::{Layout, datc64, temp_dir, write_install};
use pob_game_files::{ColumnType, DatColumn, GameFiles, SpecSchema, Value};

use super::extract_flavour_text_from_files;
use crate::extract::tables::table_folder;
use crate::game_data::FlavourTextDef;

fn col(name: &str, ty: ColumnType) -> DatColumn {
    DatColumn {
        name: name.to_owned(),
        ty,
        list: false,
    }
}

struct FlavourFixture<'a> {
    words: &'a [&'a str],
    visuals: &'a [&'a str],
    flavour: &'a [(&'a str, &'a str)],
    origins: &'a [&'a str],
    unique_origins: &'a [(usize, usize)],
}

fn string_rows(items: &[&str]) -> Vec<Vec<Value>> {
    items
        .iter()
        .map(|s| vec![Value::String((*s).to_owned())])
        .collect()
}

fn key_pair_rows(pairs: impl Iterator<Item = (usize, usize)>) -> Vec<Vec<Value>> {
    pairs
        .map(|(a, b)| vec![Value::Key(Some(a)), Value::Key(Some(b))])
        .collect()
}

fn run_flavour_fixture(
    game: Game,
    tag: &str,
    fixture: &FlavourFixture<'_>,
) -> Result<Vec<FlavourTextDef>, String> {
    let words_cols = [col("Text2", ColumnType::String)];
    let visual_cols = [col("Id", ColumnType::String)];
    let layout_cols = [
        col("WordsKey", ColumnType::Key),
        col("ItemVisualIdentity", ColumnType::Key),
    ];
    let flavour_cols = [
        col("Id", ColumnType::String),
        col("Text", ColumnType::String),
    ];
    let origin_cols = [col("Id", ColumnType::String)];
    let unique_origins_cols = [
        col("Unique", ColumnType::Key),
        col("Origin", ColumnType::Key),
    ];

    let flavour_rows: Vec<_> = fixture
        .flavour
        .iter()
        .map(|(id, text)| {
            vec![
                Value::String((*id).to_owned()),
                Value::String((*text).to_owned()),
            ]
        })
        .collect();

    let folder = table_folder(game);
    let mut owned = vec![
        (
            format!("{folder}/Words.datc64"),
            datc64(&words_cols, &string_rows(fixture.words))?,
        ),
        (
            format!("{folder}/ItemVisualIdentity.datc64"),
            datc64(&visual_cols, &string_rows(fixture.visuals))?,
        ),
        (
            format!("{folder}/UniqueStashLayout.datc64"),
            datc64(
                &layout_cols,
                &key_pair_rows((0..fixture.words.len()).map(|i| (i, i))),
            )?,
        ),
        (
            format!("{folder}/FlavourText.datc64"),
            datc64(&flavour_cols, &flavour_rows)?,
        ),
    ];
    let mut schema_tables: Vec<(&str, &[DatColumn])> = vec![
        ("Words", &words_cols),
        ("ItemVisualIdentity", &visual_cols),
        ("UniqueStashLayout", &layout_cols),
        ("FlavourText", &flavour_cols),
    ];
    if game == Game::Poe2 {
        owned.push((
            format!("{folder}/Origin.datc64"),
            datc64(&origin_cols, &string_rows(fixture.origins))?,
        ));
        owned.push((
            format!("{folder}/UniqueOrigins.datc64"),
            datc64(
                &unique_origins_cols,
                &key_pair_rows(fixture.unique_origins.iter().copied()),
            )?,
        ));
        schema_tables.push(("Origin", &origin_cols));
        schema_tables.push(("UniqueOrigins", &unique_origins_cols));
    }

    let schema = SpecSchema::from_tables(&schema_tables);
    let refs: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    let dir = temp_dir(tag).map_err(|err| err.to_string())?;
    write_install(&dir, Layout::Folder, &refs).map_err(|err| err.to_string())?;
    let result = extract_flavour_text_from_files(
        &GameFiles::open(&dir).map_err(|err| err.to_string())?,
        &schema,
        game,
    );
    let _ = fs::remove_dir_all(&dir);
    result
}

#[test]
fn extracts_poe1_forced_names_before_sorted_stash_entries() -> Result<(), String> {
    let entries = run_flavour_fixture(
        Game::Poe1,
        "flavour-poe1",
        &FlavourFixture {
            words: &["The Iron Fortress", "Headhunter", "Skipped Map"],
            visuals: &["UniqueBodyStr9__", "UniqueBelt4", "UniqueMap1"],
            flavour: &[
                ("FatedUnique57_", "{Fated} line"),
                ("UniqueBodyStr9", "Base line"),
                ("UniqueBelt4", "Belt line"),
                ("UniqueMap1", "Map line"),
            ],
            origins: &[],
            unique_origins: &[],
        },
    )?;
    assert_eq!(
        entries,
        vec![
            FlavourTextDef {
                id: "FatedUnique57".to_owned(),
                name: "The Iron Fortress".to_owned(),
                origin: None,
                text: vec!["Fated line".to_owned()],
            },
            FlavourTextDef {
                id: "UniqueBodyStr9".to_owned(),
                name: "Iron Heart".to_owned(),
                origin: None,
                text: vec!["Base line".to_owned()],
            },
            FlavourTextDef {
                id: "UniqueBelt4".to_owned(),
                name: "Headhunter".to_owned(),
                origin: None,
                text: vec!["Belt line".to_owned()],
            },
            FlavourTextDef {
                id: "UniqueBodyStr9".to_owned(),
                name: "The Iron Fortress".to_owned(),
                origin: None,
                text: vec!["Base line".to_owned()],
            },
        ]
    );
    Ok(())
}

#[test]
fn extracts_poe2_flavour_text_with_origins_and_forced_names() -> Result<(), String> {
    let entries = run_flavour_fixture(
        Game::Poe2,
        "flavour-poe2",
        &FlavourFixture {
            words: &["Greed's Embrace"],
            visuals: &["FourUniqueBodyStr8_a"],
            flavour: &[
                ("FourUniqueBodyStr8_", "  First line \r\n\r\n Second line "),
                ("VaalLimbReplacements", "Limb text"),
            ],
            origins: &["Vaal"],
            unique_origins: &[(0, 0)],
        },
    )?;
    assert_eq!(
        entries,
        vec![
            FlavourTextDef {
                id: "FourUniqueBodyStr8_".to_owned(),
                name: "Greed's Embrace".to_owned(),
                origin: Some("Vaal".to_owned()),
                text: vec!["First line".to_owned(), "Second line".to_owned()],
            },
            FlavourTextDef {
                id: "VaalLimbReplacements".to_owned(),
                name: "Transcendent Limb".to_owned(),
                origin: None,
                text: vec!["Limb text".to_owned()],
            },
        ]
    );
    Ok(())
}
