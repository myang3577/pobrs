//! The images of upstream `src/Assets/` of each game: the export reads the images that are UI
//! images of the game from the game files, and copies the images that upstream made (the slot
//! icons, the jewel radius rings) or that differ from the game image.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{OpenInstall, UiImages};
use crate::assets::dds::write_png;
use crate::assets::export::{copy_file, sorted_dir_images};

/// The folder of the in-game UI images in `Art/UIImages1.txt`.
const IN_GAME: &str = "Art/2DArt/UIImages/InGame/";

/// The item and passive headers that both games have, by their UI image name.
pub(crate) const SHARED_HEADERS: &[&str] = &[
    "AscendancyPassiveHeader",
    "ItemsHeaderFoil",
    "ItemsHeaderGem",
    "ItemsHeaderMagic",
    "ItemsHeaderRare",
    "ItemsHeaderUnique",
    "ItemsHeaderWhite",
    "JewelPassiveHeader",
    "KeystonePassiveHeader",
    "NormalPassiveHeader",
    "NotablePassiveHeader",
];

/// A UI image of the game that replaces an image of upstream `src/Assets/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiFile {
    /// The file name in upstream `src/Assets/`, such as `itemsheaderrareleft.png`.
    pub file: String,
    /// The UI image, such as `Art/2DArt/UIImages/InGame/ItemsHeaderRareLeft`.
    pub image: String,
}

impl UiFile {
    /// The in-game UI image `name` in the upstream file `<file_stem>.png`.
    pub(crate) fn renamed(file_stem: &str, name: &str) -> Self {
        Self {
            file: format!("{file_stem}.png"),
            image: format!("{IN_GAME}{name}"),
        }
    }

    /// The in-game UI image `name` in the upstream file of its lowercase base name.
    pub(crate) fn in_game(name: &str) -> Self {
        let base = name.rsplit('/').next().unwrap_or(name);
        Self::renamed(&base.to_ascii_lowercase(), name)
    }
}

/// The left, middle, and right image of the header `name`, in the upstream files
/// `<file_prefix>left.png`, `<file_prefix>middle.png`, and `<file_prefix>right.png`.
pub(crate) fn header_parts(file_prefix: &str, name: &str) -> [UiFile; 3] {
    ["Left", "Middle", "Right"].map(|part| {
        UiFile::renamed(
            &format!("{file_prefix}{}", part.to_ascii_lowercase()),
            &format!("{name}{part}"),
        )
    })
}

/// The images of each header of `names`, in the upstream files of their lowercase names.
pub(crate) fn headers(names: &[&str]) -> impl Iterator<Item = UiFile> {
    names
        .iter()
        .flat_map(|name| header_parts(&name.to_ascii_lowercase(), name))
}

/// Writes each UI image of `game_files` as a `PNG` file into `<out_dir>/ui`, copies the other
/// images of `<pob_src>/Assets`, and adds a `ui_icons` entry for each image, keyed by its file
/// stem.
pub(crate) fn export_ui_files(
    install: &OpenInstall,
    ui: &UiImages,
    game_files: &[UiFile],
    pob_src: &Path,
    out_dir: &Path,
    ui_icons: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let ui_dir = out_dir.join("ui");
    for file in game_files {
        let image = ui.read_image(&install.files, &file.image)?;
        write_png(&ui_dir.join(&file.file), &image)?;
    }
    let from_game: BTreeSet<&str> = game_files.iter().map(|file| file.file.as_str()).collect();
    for (src, file_name, _) in sorted_dir_images(&pob_src.join("Assets"))? {
        if !from_game.contains(file_name.as_str()) {
            copy_file(&src, &ui_dir.join(&file_name))?;
        }
    }
    for (_, file_name, stem) in sorted_dir_images(&ui_dir)? {
        ui_icons.insert(stem, format!("ui/{file_name}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{UiFile, header_parts};

    #[test]
    fn ui_files_name_their_upstream_file() {
        assert_eq!(
            UiFile::in_game("SmartHover/GemHoverTitle"),
            UiFile {
                file: "gemhovertitle.png".to_owned(),
                image: "Art/2DArt/UIImages/InGame/SmartHover/GemHoverTitle".to_owned(),
            }
        );
        let [_, middle, _] = header_parts("masteryheaderallocated", "PassiveMastery/Header");
        assert_eq!(middle.file, "masteryheaderallocatedmiddle.png");
        assert_eq!(
            middle.image,
            "Art/2DArt/UIImages/InGame/PassiveMastery/HeaderMiddle"
        );
    }
}
