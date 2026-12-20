//! A synthetic `PoE 2` game install: the tables, textures, and UI images that the asset export
//! reads.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use pob_data_gen::assets::POE2_UI_FILES;
use pob_data_gen::assets::game_files::GameInstall;
use pob_game_files::testing::{Layout, datc64, spec_lua, write_install};
use pob_game_files::{ColumnType, DatColumn, Value};

use super::write_file;
use crate::support::build_dx10_dds;

/// The pinned client build of the fixture.
const CLIENT_BUILD: u32 = 334_416;
/// The color of the gem icon, the gem background, and the monster category textures.
pub(crate) const GEM_COLOR: [u8; 4] = [20, 200, 40, 255];
/// The texture of every UI image of [`POE2_UI_FILES`].
const UI_TEXTURE: &str = "Art/Textures/ui.dds";

/// The game files of a `PoE 2` install.
#[derive(Clone)]
pub(crate) struct Poe2GameFiles {
    /// `ActiveSkills`: display name and icon texture.
    pub(crate) active_skills: Vec<(String, String)>,
    /// `SkillGems`: the granted effect id of the gem effect, and the hover image.
    pub(crate) skill_gems: Vec<(String, String)>,
    /// `MonsterCategories`: type and HUD image.
    pub(crate) monster_categories: Vec<(String, String)>,
    /// `Art/UIImages1.txt`: name, texture, and inclusive rectangle.
    pub(crate) ui_images: Vec<(String, String, [u32; 4])>,
    /// Texture path and `DDS` bytes.
    pub(crate) textures: Vec<(String, Vec<u8>)>,
}

/// A `width` by `height` `RGBA8` `DDS` texture of one color.
pub(crate) fn solid_dds(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
    let pixels = rgba.repeat((width * height) as usize);
    build_dx10_dds(width, height, 1, 28, 1, &pixels)
}

/// A `4x4` `RGBA8` `DDS` texture whose pixel `i` is `[i, 2 * i, 3 * i, 255]`.
pub(crate) fn ui_texture() -> Vec<u8> {
    let pixels: Vec<u8> = (0..16u8).flat_map(|i| [i, 2 * i, 3 * i, 255]).collect();
    build_dx10_dds(4, 4, 1, 28, 1, &pixels)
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
    /// category; and every UI image of [`POE2_UI_FILES`] on [`UI_TEXTURE`].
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
        ui_images.extend(
            POE2_UI_FILES
                .iter()
                .map(|(_, name)| ((*name).to_owned(), UI_TEXTURE.to_owned(), [1, 1, 2, 2])),
        );
        Self {
            active_skills: owned(&[("Fireball", "Art/gem.dds"), ("[DNT] Test", "Art/test.dds")]),
            skill_gems: owned(&[("ArcPlayer", "Art/UI/GemHoverArc"), ("NoHover", "")]),
            monster_categories: owned(&[
                ("Beast", "Art/UI/MonsterBeast"),
                ("[DNT] Test", "Art/UI/None"),
            ]),
            ui_images,
            textures: vec![
                ("Art/gem.dds".to_owned(), solid_dds(4, 4, GEM_COLOR)),
                ("Art/hover.dds".to_owned(), solid_dds(4, 4, GEM_COLOR)),
                ("Art/monsters.dds".to_owned(), solid_dds(4, 4, GEM_COLOR)),
                (UI_TEXTURE.to_owned(), ui_texture()),
            ],
        }
    }

    fn ui_images_text(&self) -> Vec<u8> {
        let mut text = String::new();
        for (name, texture, [left, top, right, bottom]) in &self.ui_images {
            let _ = write!(
                text,
                "\"{name}\" \"{texture}\" {left} {top} {right} {bottom}\r\n"
            );
        }
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        bytes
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

/// A file of the install: its path and bytes.
type InstallFile = (String, Vec<u8>);

/// The `spec.lua` text and the tables of `game`.
fn tables(game: &Poe2GameFiles) -> Result<(String, Vec<InstallFile>), String> {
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
    let spec = spec_lua(&[
        ("ActiveSkills", &active),
        ("GrantedEffects", &granted),
        ("GemEffects", &effects),
        ("SkillGems", &gems),
        ("MonsterCategories", &monsters),
    ]);
    let table = |name: &str, columns: &[DatColumn], rows: &[Vec<Value>]| {
        datc64(columns, rows).map(|bytes| (format!("Data/Balance/{name}.datc64"), bytes))
    };
    Ok((
        spec,
        vec![
            table("ActiveSkills", &active, &active_rows)?,
            table("GrantedEffects", &granted, &granted_rows)?,
            table("GemEffects", &effects, &effect_rows)?,
            table("SkillGems", &gems, &gem_rows)?,
            table("MonsterCategories", &monsters, &monster_rows)?,
        ],
    ))
}

/// Writes the install of `game` into `dir` with its client app, and returns it.
pub(crate) fn write_poe2_install(dir: &Path, game: &Poe2GameFiles) -> Result<GameInstall, String> {
    let (spec, tables) = tables(game)?;
    let mut files: Vec<InstallFile> = tables;
    files.push(("Art/UIImages1.txt".to_owned(), game.ui_images_text()));
    files.extend(game.textures.iter().cloned());
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    write_install(dir, Layout::GgpkV4, &files).map_err(|err| err.to_string())?;
    let plist = format!("<dict><key>CFBundleVersion</key><string>{CLIENT_BUILD}</string></dict>");
    write_file(
        &dir.join("Path of Exile 2.app/Contents/Info.plist"),
        plist.as_bytes(),
    )?;
    let spec_path = dir.join("spec.lua");
    write_file(&spec_path, spec.as_bytes())?;
    Ok(GameInstall {
        install: dir.join("Content.ggpk"),
        spec: spec_path,
        client_build: CLIENT_BUILD,
    })
}
