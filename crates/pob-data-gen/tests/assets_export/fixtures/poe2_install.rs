//! A synthetic `PoE 2` game install: the tables, textures, and UI images that the asset export
//! reads.

use std::path::Path;

use pob_core::Game;
use pob_data_gen::assets::game_files::GameInstall;
use pob_data_gen::assets::{poe2_ui_files, section_icons};
use pob_game_files::testing::datc64;
use pob_game_files::{ColumnType, DatColumn, SpecSchema, Value};

use super::game_install::{
    InstallFile, UI_TEXTURE, UiImage, ui_file_images, ui_images_text, ui_texture,
    write_game_install,
};
use super::poe2_tree_install::{tree_schema_and_files, tree_textures, tree_ui_images};
use crate::support::build_dx10_dds;

/// The pinned client build of the fixture.
const CLIENT_BUILD: u32 = 334_416;
/// The color of the gem icon, the gem background, and the monster category textures.
pub(crate) const GEM_COLOR: [u8; 4] = [20, 200, 40, 255];

/// The game files of a `PoE 2` install.
#[derive(Clone)]
pub(crate) struct Poe2GameFiles {
    /// `ActiveSkills`: display name and icon texture.
    pub(crate) active_skills: Vec<(String, String)>,
    /// `SkillGems`: the granted effect id of the gem effect, and the hover image.
    pub(crate) skill_gems: Vec<(String, String)>,
    /// `MonsterCategories`: type and HUD image.
    pub(crate) monster_categories: Vec<(String, String)>,
    /// `Art/UIImages1.txt`.
    pub(crate) ui_images: Vec<UiImage>,
    /// Texture path and `DDS` bytes.
    pub(crate) textures: Vec<(String, Vec<u8>)>,
}

/// A `width` by `height` `RGBA8` `DDS` texture of one color.
pub(crate) fn solid_dds(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
    let pixels = rgba.repeat((width * height) as usize);
    build_dx10_dds(width, height, 1, 28, 1, &pixels)
}

fn owned(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

impl Poe2GameFiles {
    /// One shown skill with the icon `Art/gem.dds` and one test skill; the gem of `ArcPlayer`
    /// with a UI image as its hover image and a gem without one; the `Beast` category and a test
    /// category; every UI image of [`poe2_ui_files`] on [`UI_TEXTURE`]; and the [`section_icons`].
    pub(crate) fn sample() -> Self {
        let mut ui_images = vec![
            (
                "Art/UI/GemHoverArc".to_owned(),
                "Art/hover.dds".to_owned(),
                [0, 0, 3, 3],
            ),
            (
                "Art/UI/MonsterBeast".to_owned(),
                "Art/monsters.dds".to_owned(),
                [0, 0, 1, 1],
            ),
        ];
        ui_images.extend(ui_file_images(&poe2_ui_files()));
        ui_images.extend(tree_ui_images());
        let mut textures = vec![
            ("Art/gem.dds".to_owned(), solid_dds(4, 4, GEM_COLOR)),
            ("Art/hover.dds".to_owned(), solid_dds(4, 4, GEM_COLOR)),
            ("Art/monsters.dds".to_owned(), solid_dds(4, 4, GEM_COLOR)),
            (UI_TEXTURE.to_owned(), ui_texture()),
        ];
        textures.extend(tree_textures());
        let icons = section_icons(Game::Poe2).iter();
        textures.extend(icons.map(|(_, texture)| ((*texture).to_owned(), ui_texture())));
        Self {
            active_skills: owned(&[("Fireball", "Art/gem.dds"), ("[DNT] Test", "Art/test.dds")]),
            skill_gems: owned(&[("ArcPlayer", "Art/UI/GemHoverArc"), ("NoHover", "")]),
            monster_categories: owned(&[
                ("Beast", "Art/UI/MonsterBeast"),
                ("[DNT] Test", "Art/UI/None"),
            ]),
            ui_images,
            textures,
        }
    }
}

fn column(name: &str, ty: ColumnType, list: bool) -> DatColumn {
    DatColumn {
        name: name.to_owned(),
        ty,
        list,
    }
}

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

/// The schema and the tables of `game`.
fn tables(game: &Poe2GameFiles) -> Result<(SpecSchema, Vec<InstallFile>), String> {
    let active = [
        column("Id", ColumnType::String, false),
        column("DisplayName", ColumnType::String, false),
        column("Icon", ColumnType::String, false),
    ];
    let granted = [column("Id", ColumnType::String, false)];
    let effects = [
        column("Id", ColumnType::String, false),
        column("GrantedEffect", ColumnType::Key, false),
    ];
    let gems = [
        column("GemEffects", ColumnType::Key, true),
        column("HoverImage", ColumnType::String, false),
    ];
    let monsters = [
        column("Type", ColumnType::String, false),
        column("HudImage", ColumnType::String, false),
    ];
    let active_rows: Vec<Vec<Value>> = game
        .active_skills
        .iter()
        .map(|(name, icon)| vec![text(name), text(name), text(icon)])
        .collect();
    let granted_rows: Vec<Vec<Value>> = game
        .skill_gems
        .iter()
        .map(|(id, _)| vec![text(id)])
        .collect();
    let effect_rows: Vec<Vec<Value>> = (0..game.skill_gems.len())
        .map(|idx| vec![text(&format!("Effect{idx}")), Value::Key(Some(idx))])
        .collect();
    let gem_rows: Vec<Vec<Value>> = game
        .skill_gems
        .iter()
        .enumerate()
        .map(|(idx, (_, hover))| vec![Value::List(vec![Value::Key(Some(idx))]), text(hover)])
        .collect();
    let monster_rows: Vec<Vec<Value>> = game
        .monster_categories
        .iter()
        .map(|(category, hud)| vec![text(category), text(hud)])
        .collect();
    let (tree_schema_tables, tree_files) = tree_schema_and_files()?;
    let mut schema_refs: Vec<(&str, &[DatColumn])> = vec![
        ("ActiveSkills", &active),
        ("GrantedEffects", &granted),
        ("GemEffects", &effects),
        ("SkillGems", &gems),
        ("MonsterCategories", &monsters),
    ];
    for (name, cols) in &tree_schema_tables {
        schema_refs.push((name, cols.as_slice()));
    }
    let schema = SpecSchema::from_tables(&schema_refs);
    let table = |name: &str, columns: &[DatColumn], rows: &[Vec<Value>]| {
        datc64(columns, rows).map(|bytes| (format!("Data/Balance/{name}.datc64"), bytes))
    };
    let mut all_files = vec![
        table("ActiveSkills", &active, &active_rows)?,
        table("GrantedEffects", &granted, &granted_rows)?,
        table("GemEffects", &effects, &effect_rows)?,
        table("SkillGems", &gems, &gem_rows)?,
        table("MonsterCategories", &monsters, &monster_rows)?,
    ];
    all_files.extend(tree_files);
    Ok((schema, all_files))
}

/// Writes the install of `game` into `dir` with its client app, and returns it.
pub(crate) fn write_poe2_install(dir: &Path, game: &Poe2GameFiles) -> Result<GameInstall, String> {
    let (schema, mut files) = tables(game)?;
    files.push((
        "Art/UIImages1.txt".to_owned(),
        ui_images_text(&game.ui_images),
    ));
    files.extend(game.textures.iter().cloned());
    write_game_install(dir, "Path of Exile 2", CLIENT_BUILD, schema, &files)
}
