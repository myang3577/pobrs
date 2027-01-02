//! A synthetic `PoE 1` game install: the UI images that the asset export reads.

use std::path::Path;

use pob_core::Game;
use pob_data_gen::assets::game_files::GameInstall;
use pob_data_gen::assets::{poe1_ui_files, section_icons};
use pob_game_files::SpecSchema;

use super::game_install::{
    UI_TEXTURE, ui_file_images, ui_images_text, ui_texture, write_game_install,
};

/// The pinned client build of the fixture.
const CLIENT_BUILD: u32 = 333_804;

/// Writes a `PoE 1` install into `dir` with every UI image of [`poe1_ui_files`] on
/// [`UI_TEXTURE`] and every texture of [`section_icons`], and returns it.
pub(crate) fn write_poe1_install(dir: &Path) -> Result<GameInstall, String> {
    let mut files = vec![
        (
            "Art/UIImages1.txt".to_owned(),
            ui_images_text(&ui_file_images(&poe1_ui_files())),
        ),
        (UI_TEXTURE.to_owned(), ui_texture()),
    ];
    let icons = section_icons(Game::Poe1).iter();
    files.extend(icons.map(|(_, texture)| ((*texture).to_owned(), ui_texture())));
    write_game_install(
        dir,
        "Path of Exile",
        CLIENT_BUILD,
        SpecSchema::from_tables(&[]),
        &files,
    )
}
