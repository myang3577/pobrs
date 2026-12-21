//! Exports `PoE 2` passive tree sprite sheets directly from the local game install
//! (`Art/UIImages1.txt`, `.datc64` tables, `Metadata/PassiveSkillGraph.psg`, and `DDS` textures),
//! matching upstream `Export/Scripts/passivetree.lua`.

mod collect;
mod passives;
mod tables;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use self::collect::collect_tree_sprites;
use super::half_gray::add_half_gray_copy;
use crate::assets::dds::RgbaImage;
use crate::assets::dds_atlas::{
    AtlasSpec, DecodedAtlas, RawDdsCoord, SheetFormat, insert_unique_sprites, pack_atlas_specs,
    write_sheet_batch,
};
use crate::assets::game_files::{OpenInstall, UiImages, read_texture};
use crate::assets::manifest::TreeSprites;
use crate::assets::parallel::par_try_map;

/// Logical sheet group of a `PoE 2` game-file passive tree export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum TreeSheetKind {
    Skills,
    GroupBackground,
    AscendancyBackground,
    MasteryActiveEffect,
    JewelSockets,
    Oils,
    Legion,
}

impl TreeSheetKind {
    const fn prefix(self) -> &'static str {
        match self {
            Self::Skills => "skills",
            Self::GroupBackground => "group-background",
            Self::AscendancyBackground => "ascendancy-background",
            Self::MasteryActiveEffect => "mastery-active-effect",
            Self::JewelSockets => "jewel-sockets",
            Self::Oils => "oils",
            Self::Legion => "legion",
        }
    }

    const fn format(self) -> SheetFormat {
        match self {
            Self::AscendancyBackground | Self::MasteryActiveEffect => SheetFormat::LossyWebp,
            Self::Skills
            | Self::GroupBackground
            | Self::JewelSockets
            | Self::Oils
            | Self::Legion => SheetFormat::Png,
        }
    }

    fn sprite_category(self, name: &str) -> &'static str {
        match self {
            Self::Skills => "skills",
            Self::GroupBackground
                if name.starts_with("PSGroupBackground") || name.starts_with("PSStartNode") =>
            {
                "groupBackground"
            }
            Self::GroupBackground => "frame",
            Self::AscendancyBackground if name.starts_with("BGTree") => "groupBackground",
            Self::AscendancyBackground => "ascendancyBackground",
            Self::MasteryActiveEffect => "masteryActiveEffect",
            Self::JewelSockets => "jewelSockets",
            Self::Oils => "oils",
            Self::Legion => "legion",
        }
    }
}

/// One sprite to pack into a `PoE 2` tree sheet.
pub(super) struct TreeSpriteEntry {
    pub(super) name: String,
    pub(super) texture: String,
    pub(super) rect: Option<[u32; 4]>,
}

struct PackedTreeArray {
    kind: TreeSheetKind,
    file_name: String,
    coords: BTreeMap<String, RawDdsCoord>,
    atlas: DecodedAtlas,
}

type SizeGroup = (Vec<RgbaImage>, BTreeMap<String, RawDdsCoord>);

/// Decodes every unique texture referenced across all sheet groups once in parallel.
fn decode_all_textures(
    install: &OpenInstall,
    collected: &BTreeMap<TreeSheetKind, Vec<TreeSpriteEntry>>,
) -> Result<BTreeMap<String, RgbaImage>, String> {
    let unique_paths: Vec<String> = collected
        .values()
        .flatten()
        .map(|entry| entry.texture.to_ascii_lowercase())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let decoded = par_try_map(&unique_paths, |_, path| {
        read_texture(&install.files, path)?.require(path)
    })?;
    Ok(unique_paths.into_iter().zip(decoded).collect())
}

/// Groups sprites of `kind` by texture dimensions into unscaled texture arrays.
fn build_kind_arrays(
    kind: TreeSheetKind,
    entries: Vec<TreeSpriteEntry>,
    textures: &BTreeMap<String, RgbaImage>,
) -> Result<Vec<PackedTreeArray>, String> {
    let mut by_texture: BTreeMap<String, Vec<TreeSpriteEntry>> = BTreeMap::new();
    for entry in entries {
        by_texture
            .entry(entry.texture.to_ascii_lowercase())
            .or_default()
            .push(entry);
    }
    let mut by_size: BTreeMap<(u32, u32), SizeGroup> = BTreeMap::new();
    for (tex_key, tex_entries) in by_texture {
        let image = textures
            .get(&tex_key)
            .ok_or_else(|| format!("missing decoded texture '{tex_key}'"))?;
        let (images, coords) = by_size.entry((image.width, image.height)).or_default();
        images.push(image.clone());
        let slice = u32::try_from(images.len()).map_err(|err| err.to_string())?;
        for entry in tex_entries {
            coords.entry(entry.name).or_insert(RawDdsCoord {
                slice,
                rect: entry.rect,
            });
        }
    }
    by_size
        .into_iter()
        .map(|((width, height), (images, coords))| {
            let file_name = format!("{}_{width}_{height}", kind.prefix());
            let atlas = DecodedAtlas::from_textures_unscaled(&file_name, images)?;
            Ok(PackedTreeArray {
                kind,
                file_name,
                coords,
                atlas,
            })
        })
        .collect()
}

/// Exports the sprite sheets of `version` from `install` into `out_dir/tree/<version>/` and
/// generates the half-gray `skillsDisabled` and `frameDisabled` copies.
pub(super) fn export_game_tree_sprites(
    version: &str,
    install: &OpenInstall,
    ui: &UiImages,
    out_dir: &Path,
) -> Result<TreeSprites, String> {
    let collected = collect_tree_sprites(install, ui)?;
    let textures = decode_all_textures(install, &collected)?;
    let mut arrays = Vec::new();
    for (kind, entries) in collected {
        arrays.extend(build_kind_arrays(kind, entries, &textures)?);
    }
    let rel_subdir = format!("tree/{version}");
    let specs: Vec<AtlasSpec<'_, TreeSheetKind>> = arrays
        .iter()
        .map(|array| AtlasSpec {
            file_name: &array.file_name,
            coords: &array.coords,
            rel_subdir: rel_subdir.clone(),
            format: array.kind.format(),
            target: array.kind,
        })
        .collect();
    let atlases: Vec<&DecodedAtlas> = arrays.iter().map(|array| &array.atlas).collect();
    let (sheet_jobs, packed_sprites) = pack_atlas_specs(&specs, &atlases, out_dir)?;
    let mut tree_sprites = TreeSprites::new();
    for (idx, sprites) in packed_sprites {
        let spec = &specs[idx];
        for (name, rect) in sprites {
            let category = spec.target.sprite_category(&name);
            let target = tree_sprites.entry(category.to_owned()).or_default();
            insert_unique_sprites(spec.file_name, std::iter::once((name, rect)), target)?;
        }
    }
    write_sheet_batch(&sheet_jobs)?;
    drop(sheet_jobs);

    add_half_gray_copy(&mut tree_sprites, "skills", "skillsDisabled", out_dir)?;
    add_half_gray_copy(&mut tree_sprites, "frame", "frameDisabled", out_dir)?;
    Ok(tree_sprites)
}

#[cfg(test)]
mod tests {
    use super::TreeSheetKind;

    #[test]
    fn sprites_map_to_expected_manifest_categories() {
        assert_eq!(
            TreeSheetKind::GroupBackground.sprite_category("PSSkillFrame"),
            "frame"
        );
        assert_eq!(
            TreeSheetKind::GroupBackground.sprite_category("PathfinderFrameSmallAllocated"),
            "frame"
        );
        assert_eq!(
            TreeSheetKind::GroupBackground.sprite_category("GoldenNumber1"),
            "frame"
        );
        assert_eq!(
            TreeSheetKind::GroupBackground.sprite_category("PSGroupBackground1"),
            "groupBackground"
        );
        assert_eq!(
            TreeSheetKind::GroupBackground.sprite_category("PSStartNodeBackgroundInactive"),
            "groupBackground"
        );
        assert_eq!(
            TreeSheetKind::AscendancyBackground.sprite_category("BGTreeActive"),
            "groupBackground"
        );
        assert_eq!(
            TreeSheetKind::AscendancyBackground.sprite_category("ClassesPathfinder"),
            "ascendancyBackground"
        );
    }
}
