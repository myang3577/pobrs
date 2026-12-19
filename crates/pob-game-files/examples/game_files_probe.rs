//! Reads item art and passive tables from a local game install, and times each step.
//!
//! `cargo run --release -p pob-game-files --example game_files_probe -- <Content.ggpk or Steam
//! folder> <upstream spec.lua> <output folder> [base item id] [--paths]`
//!
//! It writes only to the output folder.

#![expect(clippy::print_stdout, reason = "the probe reports to the terminal")]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use pob_data_gen::assets::dds::{RgbaImage, write_png};
use pob_game_files::{DatRow, DatTable, Error, GameFiles, SpecSchema, Value};

const DEFAULT_BASE: &str = "Metadata/Items/Rings/Ring1";

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let [_, install, spec, out, rest @ ..] = args.as_slice() else {
        return Err(
            "usage: game_files_probe <install> <spec.lua> <output folder> [base id] [--paths]"
                .into(),
        );
    };
    let base_id = rest
        .iter()
        .find(|arg| *arg != "--paths")
        .map_or(DEFAULT_BASE, String::as_str);
    let out = PathBuf::from(out);
    std::fs::create_dir_all(&out).map_err(|err| err.to_string())?;
    run(Path::new(install), Path::new(spec), &out, base_id).map_err(|err| err.to_string())
}

fn run(install: &Path, spec: &Path, out: &Path, base_id: &str) -> Result<(), Error> {
    let start = Instant::now();
    let files = GameFiles::open(install)?;
    let index = files.index();
    println!(
        "open + index: {:?}; {} bundles, {} files",
        start.elapsed(),
        index.bundle_count(),
        index.file_count(),
    );
    if let pob_game_files::Source::Ggpk(ggpk) = files.source() {
        println!("GGPK version {}", ggpk.version());
    }
    if std::env::args().any(|arg| arg == "--paths") {
        list_paths(index)?;
    }

    let start = Instant::now();
    let text = std::fs::read_to_string(spec).map_err(|err| Error::Io {
        context: spec.display().to_string(),
        source: err,
    })?;
    let schema = SpecSchema::parse(&text)?;
    println!(
        "spec.lua: {} tables in {:?}",
        schema.table_count(),
        start.elapsed()
    );

    let start = Instant::now();
    let bases = table(&files, &schema, "BaseItemTypes")?;
    let visuals = table(&files, &schema, "ItemVisualIdentity")?;
    println!("BaseItemTypes + ItemVisualIdentity: {:?}", start.elapsed());

    let start = Instant::now();
    let base = bases
        .rows()
        .find(|row| text_of(*row, "Id").as_deref() == Some(base_id))
        .ok_or_else(|| {
            let similar: Vec<String> = bases
                .rows()
                .filter_map(|row| text_of(row, "Id"))
                .filter(|id| id.contains("/Rings/"))
                .take(5)
                .collect();
            Error::NotFound(format!("base {base_id}; ring bases: {similar:?}"))
        })?;
    let art = art_path(base, &visuals)?;
    println!(
        "base {base_id} ({}) -> {art}",
        text_of(base, "Name").unwrap_or_default()
    );
    let dds = files.read(&art)?;
    println!("  DDS head {:?}, {} bytes", head(&dds), dds.len());
    let image = decode_dds(&dds)?;
    let png = out.join("base.png");
    write_png(&png, &image).map_err(Error::Format)?;
    println!(
        "  {}x{} -> {} in {:?}",
        image.width,
        image.height,
        png.display(),
        start.elapsed()
    );

    let layout = unique_art(&files, &schema, &visuals, out)?;
    passive_tables(&files, &schema)?;
    all_item_art(&files, &[&bases, &layout], &visuals, out)?;
    Ok(())
}

fn table(files: &GameFiles, schema: &SpecSchema, name: &str) -> Result<DatTable, Error> {
    let path = format!("Data/{name}.datc64");
    let data = files
        .read(&path)
        .or_else(|_| files.read(&format!("Data/Balance/{name}.datc64")))?;
    let table = DatTable::parse(data, schema.columns(name)?)?;
    println!(
        "  {name}: {} rows, row {} bytes, schema covers {}",
        table.row_count(),
        table.row_len(),
        table.known_len()
    );
    Ok(table)
}

fn text_of(row: DatRow<'_>, column: &str) -> Option<String> {
    row.get(column).ok()?.as_str().map(str::to_owned)
}

fn art_path(row: DatRow<'_>, visuals: &DatTable) -> Result<String, Error> {
    let key = row
        .get("ItemVisualIdentityKey")
        .or_else(|_| row.get("ItemVisualIdentity"))?
        .as_key()
        .ok_or_else(|| Error::NotFound("visual identity key".into()))?;
    let visual = visuals
        .row(key)
        .ok_or_else(|| Error::NotFound(format!("visual identity row {key}")))?;
    text_of(visual, "DDSFile").ok_or_else(|| Error::NotFound("DDSFile".into()))
}

fn head(data: &[u8]) -> String {
    String::from_utf8_lossy(&data[..data.len().min(8)]).into_owned()
}

/// Decodes mip 0 of a `DDS` file. A file that starts with `*` names another file.
fn decode_dds(data: &[u8]) -> Result<RgbaImage, Error> {
    let images = pob_data_gen::assets::dds::decode_dds_array(data).map_err(Error::Format)?;
    images
        .into_iter()
        .next()
        .ok_or_else(|| Error::Format("DDS has no slices".into()))
}

fn unique_art(
    files: &GameFiles,
    schema: &SpecSchema,
    visuals: &DatTable,
    out: &Path,
) -> Result<DatTable, Error> {
    let start = Instant::now();
    let layout = table(files, schema, "UniqueStashLayout")?;
    let words = table(files, schema, "Words")?;
    let row = layout
        .row(0)
        .ok_or_else(|| Error::NotFound("unique row".into()))?;
    let name = row
        .get("WordsKey")?
        .as_key()
        .and_then(|key| words.row(key))
        .and_then(|word| text_of(word, "Text"))
        .unwrap_or_default();
    let art = art_path(row, visuals)?;
    let image = decode_dds(&files.read(&art)?)?;
    let png = out.join("unique.png");
    write_png(&png, &image).map_err(Error::Format)?;
    println!(
        "unique {name} -> {art} -> {} in {:?}",
        png.display(),
        start.elapsed()
    );
    Ok(layout)
}

fn passive_tables(files: &GameFiles, schema: &SpecSchema) -> Result<(), Error> {
    let start = Instant::now();
    let stats = table(files, schema, "Stats")?;
    for name in ["AlternatePassiveSkills", "AlternatePassiveAdditions"] {
        let table = table(files, schema, name)?;
        for row in table.rows().take(3) {
            let stat_ids: Vec<String> = match row.get("StatsKeys")? {
                Value::List(keys) => keys
                    .iter()
                    .filter_map(|key| stats.row(key.as_key()?))
                    .filter_map(|stat| text_of(stat, "Id"))
                    .collect(),
                _ => Vec::new(),
            };
            println!(
                "  {} | {:?} | {:?} | {:?}",
                text_of(row, "Id").unwrap_or_default(),
                row.get("Stat1")?,
                row.get("PassiveType")?,
                stat_ids
            );
        }
    }
    println!("passive tables: {:?}", start.elapsed());
    Ok(())
}

/// Reads and decodes the art of every base item and unique, writes it as `PNG`, and measures the
/// size of lossy `WebP` (quality 75, as the passive tree art export uses).
fn all_item_art(
    files: &GameFiles,
    tables: &[&DatTable],
    visuals: &DatTable,
    out: &Path,
) -> Result<(), Error> {
    let start = Instant::now();
    let paths: BTreeSet<String> = tables
        .iter()
        .flat_map(|table| table.rows())
        .filter_map(|row| art_path(row, visuals).ok())
        .filter(|path| !path.is_empty())
        .collect();
    let art_dir = out.join("art");
    let (mut dds_bytes, mut png_bytes, mut webp_bytes) = (0usize, 0u64, 0usize);
    let mut failed = Vec::new();
    for (number, path) in paths.iter().enumerate() {
        let result = files.read(path).and_then(|data| {
            dds_bytes += data.len();
            decode_dds(&data)
        });
        let image = match result {
            Ok(image) => image,
            Err(err) => {
                failed.push(format!("{path}: {err}"));
                continue;
            }
        };
        let png = art_dir.join(format!("{number}.png"));
        write_png(&png, &image).map_err(Error::Format)?;
        png_bytes += std::fs::metadata(&png).map_or(0, |meta| meta.len());
        webp_bytes += webp::Encoder::from_rgba(&image.pixels, image.width, image.height)
            .encode_simple(false, 75.0)
            .map_or(0, |encoded| encoded.len());
    }
    println!(
        "all item art: {} files, DDS {} MB, PNG {} MB, WebP q75 {} MB, {} failed, {:?}",
        paths.len(),
        dds_bytes / 1_000_000,
        png_bytes / 1_000_000,
        webp_bytes / 1_000_000,
        failed.len(),
        start.elapsed()
    );
    for failure in failed.iter().take(5) {
        println!("  failed: {failure}");
    }
    Ok(())
}

fn list_paths(index: &pob_game_files::BundleIndex) -> Result<(), Error> {
    let start = Instant::now();
    let paths = index.paths()?;
    println!("path list: {} paths in {:?}", paths.len(), start.elapsed());
    let unhashed: Vec<&String> = paths
        .iter()
        .filter(|path| index.find(path).is_none())
        .collect();
    println!("paths without a hash match: {}", unhashed.len());
    for path in unhashed.iter().step_by(unhashed.len() / 4 + 1) {
        println!("  unmatched: {path}");
    }
    let wanted = [
        "baseitemtypes.",
        "itemvisualidentity.",
        "alternatepassiveskills.",
        "alternatepassiveadditions.",
        "uniquestashlayout.",
    ];
    for path in &paths {
        let lower = path.to_ascii_lowercase();
        if lower.starts_with("data/")
            && lower.matches('/').count() <= 2
            && wanted
                .iter()
                .any(|name| lower.contains(&format!("/{name}")))
        {
            println!("  table file: {path}");
        }
    }
    Ok(())
}
