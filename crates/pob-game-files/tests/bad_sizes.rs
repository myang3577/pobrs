//! Size fields of a damaged install give an error before any allocation of that size.

use std::error::Error as StdError;
use std::fs;
use std::path::Path;

use pob_game_files::testing::{Layout, stored_bundle, temp_dir, write_install};
use pob_game_files::{Error, GameFiles};

type TestResult = Result<(), Box<dyn StdError>>;

/// The fixed part of a bundle head, with `block_count` block sizes of 0 after it.
fn bundle_head(decompressed_len: u64, block_count: u32, granularity: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for word in [1u32, 0, 0, 8, 1] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(&decompressed_len.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&block_count.to_le_bytes());
    out.extend_from_slice(&granularity.to_le_bytes());
    out.extend_from_slice(&[0; 16]);
    out
}

fn with_block_sizes(mut head: Vec<u8>, count: usize) -> Vec<u8> {
    head.resize(head.len() + count * 4, 0);
    head
}

/// Opens a Steam folder whose bundle index is `index`.
fn open_with_index(name: &str, index: &[u8]) -> Result<Result<GameFiles, Error>, std::io::Error> {
    let dir = temp_dir(&format!("bad-{name}"))?;
    fs::create_dir_all(dir.join("Bundles2"))?;
    fs::write(dir.join("Bundles2/_.index.bin"), index)?;
    let result = GameFiles::open(&dir);
    let _ = fs::remove_dir_all(&dir);
    Ok(result)
}

fn format_error<T>(result: Result<T, Error>) -> String {
    match result {
        Err(Error::Format(message)) => message,
        Err(other) => format!("not a format error: {other}"),
        Ok(_) => "no error".to_owned(),
    }
}

#[test]
fn bundle_blocks_larger_than_the_limit_are_errors() -> TestResult {
    let blocks = 1_000;
    let granularity = u32::MAX;
    let head = bundle_head(blocks * u64::from(granularity), 1_000, granularity);
    let err = format_error(open_with_index(
        "granularity",
        &with_block_sizes(head, 1_000),
    )?);
    assert!(err.contains("block size 4294967295"), "{err}");
    Ok(())
}

#[test]
fn bundle_blocks_that_do_not_decompress_are_errors() -> TestResult {
    // 100,000 empty blocks of 1 MiB: about 100 GiB of output from a file of 400 KB.
    let blocks = 100_000;
    let head = bundle_head(blocks * (1 << 20), 100_000, 1 << 20);
    let result = open_with_index("empty-blocks", &with_block_sizes(head, 100_000))?;
    assert!(
        matches!(result, Err(Error::Decompress(_) | Error::Format(_))),
        "{:?}",
        result.err()
    );
    Ok(())
}

#[test]
fn bundle_head_must_hold_its_block_sizes() -> TestResult {
    let err = format_error(open_with_index(
        "short-head",
        &bundle_head(64_000, 1_000, 64),
    )?);
    assert!(err.contains("too short for 1000 block sizes"), "{err}");
    Ok(())
}

#[test]
fn index_counts_must_fit_the_index() -> TestResult {
    let huge = u32::MAX.to_le_bytes();
    let bundles = stored_bundle(&huge);
    let err = format_error(open_with_index("bundle-count", &bundles)?);
    assert!(err.contains("4294967295 records"), "{err}");

    let files = stored_bundle(&[0u32.to_le_bytes(), huge].concat());
    let err = format_error(open_with_index("file-count", &files)?);
    assert!(err.contains("4294967295 records"), "{err}");
    Ok(())
}

#[test]
fn bundle_reads_must_fit_the_bundle_file() -> TestResult {
    let dir = temp_dir("bad-bundle-file")?;
    write_install(&dir, Layout::Folder, &[("Data/Mods.datc64", b"mods")])?;
    let game = GameFiles::open(&dir)?;
    // A head of about 16 GiB of block sizes, in a file of 60 bytes.
    let head = bundle_head(1, u32::MAX, 64);
    fs::write(dir.join("Bundles2/Folders/Data.bundle.bin"), head)?;
    let err = format_error(game.read("Data/Mods.datc64"));
    assert!(err.contains("past the end"), "{err}");
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

/// A pack of version 3 with a header and a root `PDIR` record of `record_len` bytes with
/// `count` children and an empty name.
fn write_pack(path: &Path, record_len: u32, count: u32) -> Result<(), std::io::Error> {
    let mut out = Vec::new();
    out.extend_from_slice(&28u32.to_le_bytes());
    out.extend_from_slice(b"GGPK");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&28u64.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&record_len.to_le_bytes());
    out.extend_from_slice(b"PDIR");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&[0; 32]);
    out.extend_from_slice(&[0; 2]);
    fs::write(path, out)
}

#[test]
fn pack_records_must_fit_the_pack() -> TestResult {
    let dir = temp_dir("bad-pack")?;
    let pack = dir.join("Content.ggpk");
    write_pack(&pack, u32::MAX, 0)?;
    let err = format_error(GameFiles::open(&pack));
    assert!(err.contains("past the end of Content.ggpk"), "{err}");

    write_pack(&pack, 50, u32::MAX)?;
    let err = format_error(GameFiles::open(&pack));
    assert!(err.contains("4294967295 records"), "{err}");
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}
