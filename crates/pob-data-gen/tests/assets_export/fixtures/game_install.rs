//! A synthetic game install of either game: its files, `Art/UIImages1.txt`, the client app with
//! its build, and `spec.lua`.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use pob_data_gen::assets::game_files::{GameInstall, UiFile};
use pob_game_files::testing::{Layout, write_install};

use super::write_file;
use crate::support::build_dx10_dds;

/// The texture of the UI images of upstream `src/Assets/` in the fixtures.
pub(crate) const UI_TEXTURE: &str = "Art/Textures/ui.dds";

/// A UI image: name, texture, and inclusive rectangle.
pub(crate) type UiImage = (String, String, [u32; 4]);

/// A file of the install: its path and bytes.
pub(crate) type InstallFile = (String, Vec<u8>);

/// A `4x4` `RGBA8` `DDS` texture whose pixel `i` is `[i, 2 * i, 3 * i, 255]`.
pub(crate) fn ui_texture() -> Vec<u8> {
    let pixels: Vec<u8> = (0..16u8).flat_map(|i| [i, 2 * i, 3 * i, 255]).collect();
    build_dx10_dds(4, 4, 1, 28, 1, &pixels)
}

/// Each UI image of `files` on the `2x2` rectangle at `(1, 1)` of [`UI_TEXTURE`].
pub(crate) fn ui_file_images(files: &[UiFile]) -> Vec<UiImage> {
    files
        .iter()
        .map(|file| (file.image.clone(), UI_TEXTURE.to_owned(), [1, 1, 2, 2]))
        .collect()
}

/// `Art/UIImages1.txt` of `images`, in `UTF-16LE` with a byte order mark.
pub(crate) fn ui_images_text(images: &[UiImage]) -> Vec<u8> {
    let mut text = String::new();
    for (name, texture, [left, top, right, bottom]) in images {
        let _ = write!(
            text,
            "\"{name}\" \"{texture}\" {left} {top} {right} {bottom}\r\n"
        );
    }
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}

/// Writes a pack of `files` into `dir`, with the client app `<app>.app` of `client_build` and
/// `spec`, and returns the install.
pub(crate) fn write_game_install(
    dir: &Path,
    app: &str,
    client_build: u32,
    spec: &str,
    files: &[InstallFile],
) -> Result<GameInstall, String> {
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    write_install(dir, Layout::GgpkV4, &files).map_err(|err| err.to_string())?;
    let plist = format!("<dict><key>CFBundleVersion</key><string>{client_build}</string></dict>");
    write_file(
        &dir.join(format!("{app}.app/Contents/Info.plist")),
        plist.as_bytes(),
    )?;
    let spec_path = dir.join("spec.lua");
    write_file(&spec_path, spec.as_bytes())?;
    Ok(GameInstall {
        install: dir.join("Content.ggpk"),
        spec: spec_path,
        client_build,
    })
}
