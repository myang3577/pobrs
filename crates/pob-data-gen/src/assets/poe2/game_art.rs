//! The `PoE 2` skill and UI art from the game files, as upstream `Export/Scripts/assets.lua` reads
//! it: the gem icons (`ActiveSkills`), the gem hover backgrounds (`SkillGems`), and the monster
//! category icons (`MonsterCategories`). Upstream stacks each art into `.dds.zst` texture arrays,
//! one for each texture size; this export decodes the same textures.

mod ui_files;

use std::collections::{BTreeMap, BTreeSet};

use pob_game_files::DatTable;

use crate::assets::dds::RgbaImage;
use crate::assets::dds_atlas::{DecodedAtlas, RawDdsCoord};
use crate::assets::game_files::{OpenInstall, UiImages, key, keys, read_table, read_texture, text};
use crate::assets::parallel::par_try_map;

pub use self::ui_files::poe2_ui_files;

/// The textures of one size of one art, as a texture array.
pub(crate) struct ArtArray {
    /// The array name: the art and the texture size, such as `gem-icons_64_64`.
    pub(crate) file_name: String,
    /// Sprite name to slice and crop.
    pub(crate) coords: BTreeMap<String, RawDdsCoord>,
    pub(crate) atlas: DecodedAtlas,
}

/// The gem art of the game files.
pub(crate) struct GemArt {
    /// Gem icons by `ActiveSkills.Icon`.
    pub(crate) icons: Vec<ArtArray>,
    /// Gem hover backgrounds by the granted effect id of the gem.
    pub(crate) backgrounds: Vec<ArtArray>,
    /// Lowercased `ActiveSkills.Icon` paths whose rows have unshown display names and are
    /// therefore omitted from `icons`.
    pub(crate) unshown_icons: BTreeSet<String>,
}

/// The textures of one size and the sprites on them.
type SizeGroup = (Vec<RgbaImage>, BTreeMap<String, RawDdsCoord>);

/// A sprite of an art: its name, its texture, and the rectangle of the texture that it shows.
struct ArtSprite {
    name: String,
    texture: String,
    rect: Option<[u32; 4]>,
}

/// Whether upstream shows the skill: it skips test and unused skills.
fn is_shown_skill_name(name: &str) -> bool {
    !(name.is_empty() || name.contains("DNT") || name.contains("UNUSED") || name.contains("???"))
}

/// The `[x, y, w, h]` rectangle of `texture` that its UI images show, if they agree on one.
fn texture_rect(ui: &UiImages, texture: &str) -> Option<[u32; 4]> {
    ui.texture_rect(texture).map(|image| {
        [
            image.left,
            image.top,
            image.right - image.left + 1,
            image.bottom - image.top + 1,
        ]
    })
}

fn sprite(ui: &UiImages, name: String, texture: String) -> ArtSprite {
    let rect = texture_rect(ui, &texture);
    ArtSprite {
        name,
        texture,
        rect,
    }
}

/// The gem icon of each shown skill, keyed by its icon path, and the lowercased icon paths of
/// unshown `ActiveSkills` rows that upstream `Export/Scripts/assets.lua` skips.
fn gem_icon_sprites(
    install: &OpenInstall,
    ui: &UiImages,
) -> Result<(Vec<ArtSprite>, BTreeSet<String>), String> {
    let mut sprites = Vec::new();
    let mut unshown = BTreeSet::new();
    for row in read_table(install, "ActiveSkills")?.rows() {
        let icon = text(row, "Icon")?;
        if icon.is_empty() {
            continue;
        }
        if is_shown_skill_name(&text(row, "DisplayName")?) {
            sprites.push(sprite(ui, icon.clone(), icon));
        } else {
            unshown.insert(icon.to_ascii_lowercase());
        }
    }
    Ok((sprites, unshown))
}

/// The id of the granted effect of the last gem effect of `row`, as upstream names the art.
fn gem_effect_id(
    row: pob_game_files::DatRow<'_>,
    gem_effects: &DatTable,
    granted_effects: &DatTable,
) -> Result<Option<String>, String> {
    let Some(effect) = keys(row, "GemEffects")?
        .last()
        .and_then(|&idx| gem_effects.row(idx))
    else {
        return Ok(None);
    };
    match key(effect, "GrantedEffect")?.and_then(|idx| granted_effects.row(idx)) {
        Some(granted) => text(granted, "Id").map(Some),
        None => Ok(None),
    }
}

/// The hover background of each gem, keyed by the granted effect id of the gem. Since 0.5.5 a
/// `HoverImage` names a UI image, not a texture.
fn gem_background_sprites(install: &OpenInstall, ui: &UiImages) -> Result<Vec<ArtSprite>, String> {
    let gem_effects = read_table(install, "GemEffects")?;
    let granted_effects = read_table(install, "GrantedEffects")?;
    let mut sprites = Vec::new();
    for row in read_table(install, "SkillGems")?.rows() {
        let hover = text(row, "HoverImage")?;
        if hover.is_empty() {
            continue;
        }
        let texture = if hover.to_ascii_lowercase().ends_with(".dds") {
            hover
        } else {
            match ui.get(&hover) {
                Some(image) => image.texture.clone(),
                None => continue,
            }
        };
        let name =
            gem_effect_id(row, &gem_effects, &granted_effects)?.unwrap_or_else(|| texture.clone());
        sprites.push(sprite(ui, name, texture));
    }
    Ok(sprites)
}

/// Decodes the textures of `sprites` and stacks them into one array for each texture size, named
/// `<art>_<width>_<height>`. A name that two sprites have keeps the first.
fn art_arrays(
    install: &OpenInstall,
    art: &str,
    sprites: Vec<ArtSprite>,
) -> Result<Vec<ArtArray>, String> {
    let mut by_texture: BTreeMap<String, Vec<ArtSprite>> = BTreeMap::new();
    for sprite in sprites {
        by_texture
            .entry(sprite.texture.to_ascii_lowercase())
            .or_default()
            .push(sprite);
    }
    let textures: Vec<(String, Vec<ArtSprite>)> = by_texture.into_iter().collect();
    let decoded = par_try_map(&textures, |_, (path, _)| {
        read_texture(&install.files, path)?.require(path)
    })?;
    let mut by_size: BTreeMap<(u32, u32), SizeGroup> = BTreeMap::new();
    for ((_, texture_sprites), image) in textures.into_iter().zip(decoded) {
        let (images, coords) = by_size.entry((image.width, image.height)).or_default();
        images.push(image);
        let slice = u32::try_from(images.len()).map_err(|err| err.to_string())?;
        for sprite in texture_sprites {
            coords.entry(sprite.name).or_insert(RawDdsCoord {
                slice,
                rect: sprite.rect,
            });
        }
    }
    by_size
        .into_iter()
        .map(|((width, height), (images, coords))| {
            let file_name = format!("{art}_{width}_{height}");
            let atlas = DecodedAtlas::from_textures(&file_name, images)?;
            Ok(ArtArray {
                file_name,
                coords,
                atlas,
            })
        })
        .collect()
}

/// Reads the gem icons and the gem hover backgrounds.
pub(crate) fn read_gem_art(install: &OpenInstall, ui: &UiImages) -> Result<GemArt, String> {
    let (icon_sprites, unshown_icons) = gem_icon_sprites(install, ui)?;
    Ok(GemArt {
        icons: art_arrays(install, "gem-icons", icon_sprites)?,
        backgrounds: art_arrays(
            install,
            "gem-backgrounds",
            gem_background_sprites(install, ui)?,
        )?,
        unshown_icons,
    })
}

/// Reads the HUD icon of each monster category, by its `Type` (for example `Beast`). Upstream
/// skips the test categories.
pub(crate) fn read_monster_categories(
    install: &OpenInstall,
    ui: &UiImages,
) -> Result<Vec<(String, RgbaImage)>, String> {
    let mut icons = Vec::new();
    for row in read_table(install, "MonsterCategories")?.rows() {
        let category = text(row, "Type")?;
        if category.starts_with("[DNT") {
            continue;
        }
        let hud = text(row, "HudImage")?;
        let image = ui
            .get(&hud)
            .ok_or_else(|| format!("monster category {category}: no UI image '{hud}'"))?;
        let texture = read_texture(&install.files, &image.texture)?.require(&image.texture)?;
        let icon = match ui.texture_rect(&image.texture) {
            Some(rect) => rect.crop(&texture)?,
            None => texture,
        };
        icons.push((category, icon));
    }
    Ok(icons)
}

#[cfg(test)]
mod tests {
    use super::is_shown_skill_name;

    #[test]
    fn test_and_unused_skills_are_not_shown() {
        assert!(is_shown_skill_name("Fireball"));
        for name in ["", "[DNT] Test", "UNUSED Bolt", "???"] {
            assert!(!is_shown_skill_name(name), "{name}");
        }
    }
}
