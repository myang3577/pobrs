//! Reads the `DDS` art of the items from the game files and writes it as lossy `WebP` files.

use std::collections::BTreeMap;
use std::path::Path;

use pob_game_files::GameFiles;

use super::manifest::ITEM_ART_DIR;
use super::map_art::MapBackground;
use crate::assets::game_files::{Texture, read_texture};
use crate::assets::parallel::par_try_map;
use crate::assets::poe2::tree::write_lossy_webp;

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
    /// The art paths whose bundle is not downloaded on disk.
    pub(super) not_downloaded: Vec<String>,
}

enum ArtWrite {
    Written(String),
    Missing,
    NotDownloaded,
}

/// Decodes the art of each path on several threads, and writes it under `items_dir` (the
/// `assets/{game}/items` folder). Skips paths that are absent or in a bundle not yet downloaded.
pub(super) fn write_art(
    files: &GameFiles,
    dds_paths: &[&str],
    map: &MapBackground,
    items_dir: &Path,
) -> Result<WrittenArt, String> {
    let mut by_file: BTreeMap<String, &str> = BTreeMap::new();
    for path in dds_paths {
        by_file.entry(file_key(path)).or_insert(path);
    }
    let unique_paths: Vec<(String, &str)> = by_file.into_iter().collect();
    let results = par_try_map(&unique_paths, |_, (_, path)| {
        let image = match read_texture(files, path)? {
            Texture::Image(image) => image,
            Texture::Missing => return Ok(ArtWrite::Missing),
            Texture::NotDownloaded { .. } => return Ok(ArtWrite::NotDownloaded),
        };
        let file = art_file(path);
        let rel = file
            .strip_prefix(&format!("{ITEM_ART_DIR}/"))
            .unwrap_or(&file);
        write_lossy_webp(&items_dir.join(rel), &*map.complete(path, &image)?)?;
        Ok(ArtWrite::Written(file))
    })?;
    let mut written = WrittenArt {
        files: BTreeMap::new(),
        missing: Vec::new(),
        not_downloaded: Vec::new(),
    };
    for ((key, path), outcome) in unique_paths.into_iter().zip(results) {
        match outcome {
            ArtWrite::Written(file) => {
                written.files.insert(key, file);
            }
            ArtWrite::Missing => written.missing.push(path.to_owned()),
            ArtWrite::NotDownloaded => written.not_downloaded.push(path.to_owned()),
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::art_file;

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
}
