//! Unit tests for `minions` and `boss_skills` extraction and `data-src` loading.

mod boss_skills;
mod data_src;
mod minions;

use pob_game_files::testing::datc64;
use pob_game_files::{ColumnType, DatColumn, DatTable, Value};
use serde_json::json;

use super::minions::{json_number, lua_round};
use super::object_template::ObjectTemplateReader;
use crate::extract::tables::test_dat_col;

pub(super) fn col(name: &str, ty: ColumnType) -> DatColumn {
    test_dat_col(name, ty, false)
}

pub(super) fn list(name: &str, ty: ColumnType) -> DatColumn {
    test_dat_col(name, ty, true)
}

pub(super) fn table(cols: &[DatColumn], rows: &[Vec<Value>]) -> Result<DatTable, String> {
    let bytes = datc64(cols, rows)?;
    DatTable::parse(bytes, cols.to_vec()).map_err(|err| err.to_string())
}

fn encode_utf16le(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 + text.len() * 2);
    out.extend_from_slice(&0xFEFF_u16.to_le_bytes());
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

#[test]
fn lua_round_and_json_number_match_upstream_rules() -> Result<(), String> {
    assert!((lua_round(5.004, 2) - 5.0).abs() < f64::EPSILON);
    assert!((lua_round(5.005, 2) - 5.01).abs() < f64::EPSILON);
    assert_eq!(json_number(42.0)?, json!(42));
    assert_eq!(json_number(2.93)?, json!(2.93));
    assert!(json_number(f64::NAN).is_err());
    Ok(())
}

pub(super) fn with_test_files<T>(
    tag: &str,
    files: &[(&str, &[u8])],
    run: impl FnOnce(&pob_game_files::GameFiles) -> Result<T, String>,
) -> Result<T, String> {
    let dir = pob_game_files::testing::temp_dir(tag).map_err(|err| err.to_string())?;
    pob_game_files::testing::write_install(&dir, pob_game_files::testing::Layout::Folder, files)
        .map_err(|err| err.to_string())?;
    let game_files = pob_game_files::GameFiles::open(&dir).map_err(|err| err.to_string())?;
    let result = run(&game_files);
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[test]
fn object_template_reader_follows_extends_and_breaks_cycles() -> Result<(), String> {
    let base_tpl = encode_utf16le(
        "extends \"Metadata/Monsters/Cycle\"\r\nStats\r\n{\r\n\tbase_stat = 10\r\n\t// comment = 99\r\n}\r\n",
    );
    let child_tpl = encode_utf16le(
        "extends \"Metadata/Monsters/Base\"\r\nStats\r\n{\r\n\tchild_stat = -5\r\n}\r\n",
    );
    let cycle_tpl = encode_utf16le("extends \"Metadata/Monsters/Child\"\r\n");
    let stats = with_test_files(
        "obj-template",
        &[
            ("Metadata/Monsters/Base.ot", base_tpl.as_slice()),
            ("Metadata/Monsters/Child.ot", child_tpl.as_slice()),
            ("Metadata/Monsters/Cycle.ot", cycle_tpl.as_slice()),
        ],
        |files| {
            let mut reader = ObjectTemplateReader::new(files);
            let mut out = Vec::new();
            reader.collect_stats("Metadata/Monsters/Child", &mut out);
            Ok(out)
        },
    )?;
    assert_eq!(
        stats,
        vec![
            ("base_stat".to_owned(), 10.0),
            ("child_stat".to_owned(), -5.0),
        ]
    );
    Ok(())
}
