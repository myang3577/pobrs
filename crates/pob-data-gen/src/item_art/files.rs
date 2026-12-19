//! Reads the `DDS` art of the items from the game files and writes it as lossy `WebP` files.

use std::collections::BTreeMap;
use std::path::Path;

use pob_game_files::GameFiles;

use super::dds_image::decode_dds_image;
use super::manifest::ITEM_ART_DIR;
use crate::assets::dds::RgbaImage;
use crate::assets::parallel::par_try_map;
use crate::assets::poe2_tree::write_lossy_webp;

/// A file that names another file holds `*` and the path. Follow at most this many links.
const MAX_LINKS: usize = 4;
const ART_ROOT: &str = "art/2ditems/";

/// The file of each art path under `assets/{game}/` (for example
/// `items/Rings/Basetypes/IronRing.webp`). It drops the `Art/2DItems/` folder.
fn art_file(dds_path: &str) -> String {
    let rest = if dds_path.to_ascii_lowercase().starts_with(ART_ROOT) {
        &dds_path[ART_ROOT.len()..]
    } else {
        dds_path
    };
    let stem = rest
        .strip_suffix(".dds")
        .or_else(|| rest.strip_suffix(".DDS"))
        .unwrap_or(rest);
    format!("{ITEM_ART_DIR}/{stem}.webp")
}

/// The game paths are case-insensitive, so art paths that differ in case share one file.
pub(super) fn file_key(dds_path: &str) -> String {
    art_file(dds_path).to_ascii_lowercase()
}

/// The art files that [`write_art`] wrote.
pub(super) struct WrittenArt {
    /// [`file_key`] of each art path to its file under `assets/{game}/`.
    pub(super) files: BTreeMap<String, String>,
    /// The art paths that the game files do not hold.
    pub(super) missing: Vec<String>,
}

/// Decodes the art of each path on several threads, and writes it under `items_dir` (the
/// `assets/{game}/items` folder).
pub(super) fn write_art(
    files: &GameFiles,
    dds_paths: &[&str],
    items_dir: &Path,
) -> Result<WrittenArt, String> {
    let mut by_file: BTreeMap<String, &str> = BTreeMap::new();
    for path in dds_paths {
        by_file.entry(file_key(path)).or_insert(path);
    }
    let unique_paths: Vec<(String, &str)> = by_file.into_iter().collect();
    let results = par_try_map(&unique_paths, |_, (_, path)| {
        let Some(image) = read_art(files, path)? else {
            return Ok(None);
        };
        let file = art_file(path);
        let rel = file
            .strip_prefix(&format!("{ITEM_ART_DIR}/"))
            .unwrap_or(&file);
        write_lossy_webp(&items_dir.join(rel), &image)?;
        Ok(Some(file))
    })?;
    let mut written = WrittenArt {
        files: BTreeMap::new(),
        missing: Vec::new(),
    };
    for ((key, path), file) in unique_paths.into_iter().zip(results) {
        match file {
            Some(file) => {
                written.files.insert(key, file);
            }
            None => written.missing.push(path.to_owned()),
        }
    }
    Ok(written)
}

/// Reads and decodes one art file, or `None` if the game files do not hold it.
fn read_art(files: &GameFiles, dds_path: &str) -> Result<Option<RgbaImage>, String> {
    let mut path = dds_path.to_owned();
    for _ in 0..=MAX_LINKS {
        if !files.contains(&path) {
            return Ok(None);
        }
        let data = files
            .read(&path)
            .map_err(|err| format!("failed to read {path}: {err}"))?;
        match link_target(&data) {
            Some(target) => path = target,
            None => {
                return decode_dds_image(&data)
                    .map(Some)
                    .map_err(|err| format!("failed to decode {path}: {err}"));
            }
        }
    }
    Err(format!("{dds_path} links more than {MAX_LINKS} times"))
}

/// The path that a link file (`*` and the path, in `UTF-8` or `UTF-16LE`) names.
fn link_target(data: &[u8]) -> Option<String> {
    let rest = data.strip_prefix(b"*")?;
    let text = if rest.first() == Some(&0) {
        let units: Vec<u16> = rest[1..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|unit| u16::from_le_bytes(*unit))
            .collect();
        String::from_utf16(&units).ok()?
    } else {
        String::from_utf8(rest.to_vec()).ok()?
    };
    Some(text.trim_end_matches('\0').trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::{art_file, link_target};

    #[test]
    fn art_files_drop_the_item_art_folder() {
        assert_eq!(
            art_file("Art/2DItems/Rings/Basetypes/IronRing.dds"),
            "items/Rings/Basetypes/IronRing.webp"
        );
        assert_eq!(
            art_file("Art/Other/Thing.dds"),
            "items/Art/Other/Thing.webp"
        );
    }

    #[test]
    fn link_files_name_their_target() {
        assert_eq!(
            link_target(b"*Art/2DItems/Rings/IronRing.dds").as_deref(),
            Some("Art/2DItems/Rings/IronRing.dds")
        );
        let utf16: Vec<u8> = "*Art/A.dds\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(link_target(&utf16).as_deref(), Some("Art/A.dds"));
        assert_eq!(link_target(b"DDS "), None);
    }
}
