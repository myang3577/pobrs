//! Reads synthetic installs of each layout: the pack versions 3 and 4, and the Steam folder.

use std::error::Error as StdError;
use std::fs;
use std::path::PathBuf;

use pob_game_files::testing::{Layout, datc64, spec_lua, temp_dir, write_install};
use pob_game_files::{ColumnType, DatColumn, DatTable, Error, GameFiles, SpecSchema, Value};

type TestResult = Result<(), Box<dyn StdError>>;

fn install_path(dir: &std::path::Path, layout: Layout) -> PathBuf {
    match layout {
        Layout::Folder => dir.to_path_buf(),
        Layout::GgpkV3 | Layout::GgpkV4 => dir.join("Content.ggpk"),
    }
}

#[test]
fn reads_files_of_each_layout() -> TestResult {
    // Longer than one block of the synthetic bundle, so the read joins blocks.
    let long: Vec<u8> = (0..=255).cycle().take(300).collect();
    let files: [(&str, &[u8]); 3] = [
        ("Data/Mods.datc64", b"mods"),
        ("Art/2DItems/Rings/IronRing.dds", &long),
        ("Data/Empty.datc64", b""),
    ];
    for (name, layout) in [
        ("v3", Layout::GgpkV3),
        ("v4", Layout::GgpkV4),
        ("folder", Layout::Folder),
    ] {
        let dir = temp_dir(&format!("layout-{name}"))?;
        write_install(&dir, layout, &files)?;
        let game = GameFiles::open(&install_path(&dir, layout))?;
        assert_eq!(game.file_count(), 3, "{name}");
        assert_eq!(game.read("Data/Mods.datc64")?, b"mods", "{name}");
        assert_eq!(game.read("art/2ditems/rings/ironring.dds")?, long, "{name}");
        assert!(game.read("Data/Empty.datc64")?.is_empty(), "{name}");
        assert!(game.contains("DATA/MODS.DATC64"), "{name}");
        assert!(matches!(
            game.read("Data/Stats.datc64"),
            Err(Error::NotFound(_))
        ));
        let paths: Vec<&str> = files.iter().map(|(path, _)| *path).collect();
        assert_eq!(game.paths()?, paths, "{name}");
        let _ = fs::remove_dir_all(&dir);
    }
    Ok(())
}

#[test]
fn unfinished_update_is_a_clear_error() -> TestResult {
    let dir = temp_dir("unfinished")?;
    write_install(&dir, Layout::Folder, &[("Data/Mods.datc64", b"mods")])?;
    let data = dir.join("Bundles2/Folders/Data.bundle.bin");
    fs::write(&data, vec![0; fs::metadata(&data)?.len().try_into()?])?;
    let game = GameFiles::open(&dir)?;
    let err = game.read("Data/Mods.datc64").err();
    assert!(
        matches!(&err, Some(Error::UpdateNotFinished(name)) if name == "Bundles2/Folders/Data.bundle.bin"),
        "{err:?}"
    );

    let index = dir.join("Bundles2/_.index.bin");
    fs::write(&index, [])?;
    let err = GameFiles::open(&dir).err();
    assert!(
        err.as_ref()
            .is_some_and(|err| err.to_string().contains("has not finished its update")),
        "{err:?}"
    );
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

/// The index and the changed bundle read, so only the hash of the pack shows the old bytes.
#[test]
fn pack_with_a_bundle_that_differs_from_its_hash_is_not_finished() -> TestResult {
    for (name, layout) in [("v3", Layout::GgpkV3), ("v4", Layout::GgpkV4)] {
        let dir = temp_dir(&format!("hash-{name}"))?;
        write_install(&dir, layout, &[("Data/Mods.datc64", b"new mods")])?;
        let path = install_path(&dir, layout);
        GameFiles::open(&path)?.read("Data/Mods.datc64")?;
        let mut pack = fs::read(&path)?;
        let at = pack
            .windows(8)
            .position(|bytes| bytes == b"new mods")
            .ok_or("the pack has no table")?;
        pack[at..at + 3].copy_from_slice(b"old");
        fs::write(&path, pack)?;
        let err = GameFiles::open(&path)?.read("Data/Mods.datc64").err();
        assert!(
            matches!(&err, Some(Error::UpdateNotFinished(name)) if name == "Bundles2/Folders/Data.bundle.bin"),
            "{name}: {err:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
    Ok(())
}

#[test]
fn block_that_is_not_downloaded_is_a_clear_error() -> TestResult {
    let dir = temp_dir("unfinished-block")?;
    // Longer than one block of the synthetic bundle, so that only the last block is zero.
    let long: Vec<u8> = (1..=255).cycle().take(300).collect();
    write_install(&dir, Layout::Folder, &[("Art/A.dds", &long)])?;
    let data = dir.join("Bundles2/Folders/Data.bundle.bin");
    let mut bundle = fs::read(&data)?;
    let last_block = bundle.len() - (long.len() % 64 + 2);
    bundle[last_block..].fill(0);
    fs::write(&data, bundle)?;
    let err = GameFiles::open(&dir)?.read("Art/A.dds").err();
    assert!(
        matches!(&err, Some(Error::UpdateNotFinished(name)) if name == "Bundles2/Folders/Data.bundle.bin"),
        "{err:?}"
    );
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn reads_a_table_with_the_spec_layout() -> TestResult {
    let column = |name: &str, ty, list| DatColumn {
        name: name.to_owned(),
        ty,
        list,
    };
    let columns = [
        column("Id", ColumnType::String, false),
        column("Stats", ColumnType::Key, true),
        column("Next", ColumnType::ShortKey, false),
        column("Hidden", ColumnType::Bool, false),
    ];
    let rows = [
        vec![
            Value::String("first".into()),
            Value::List(vec![Value::Key(Some(4)), Value::Key(Some(2))]),
            Value::Key(Some(1)),
            Value::Bool(false),
        ],
        vec![
            Value::String("second".into()),
            Value::List(Vec::new()),
            Value::Key(None),
            Value::Bool(true),
        ],
    ];
    let dir = temp_dir("table")?;
    let table_bytes = datc64(&columns, &rows)?;
    write_install(
        &dir,
        Layout::GgpkV4,
        &[("Data/Balance/Things.datc64", &table_bytes)],
    )?;
    let game = GameFiles::open(&dir.join("Content.ggpk"))?;
    let schema = SpecSchema::from_json(
        &SpecSchema::parse_lua(&spec_lua(&[("Things", &columns)]))?.to_json()?,
    )?;
    let table = DatTable::parse(
        game.read("Data/Balance/Things.datc64")?,
        schema.columns("Things")?,
    )?;
    assert_eq!(table.row_count(), 2);
    let read: Vec<Vec<Value>> = table
        .rows()
        .map(|row| columns.iter().map(|column| row.get(&column.name)).collect())
        .collect::<Result<_, _>>()?;
    assert_eq!(read, rows);
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn reads_the_client_build_of_the_app_next_to_the_pack() -> TestResult {
    let dir = temp_dir("client")?;
    let contents = dir.join("Path of Exile 2.app/Contents");
    fs::create_dir_all(&contents)?;
    fs::write(
        contents.join("Info.plist"),
        "<plist><dict>\n\t<key>CFBundleVersion</key>\n\t<string>334416</string>\n</dict></plist>",
    )?;
    assert_eq!(
        pob_game_files::client_build(&dir.join("Content.ggpk"))?,
        334_416
    );
    assert_eq!(pob_game_files::client_build(&dir)?, 334_416);
    let empty = temp_dir("client-none")?;
    assert!(pob_game_files::client_build(&empty).is_err());
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&empty);
    Ok(())
}
