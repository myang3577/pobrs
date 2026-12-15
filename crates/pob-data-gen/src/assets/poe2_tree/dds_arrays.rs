//! The art of `PoE 2` trees before 1.0: the `.dds.zst` texture arrays of upstream `ddsCoords`.
//!
//! Upstream looks sprites up by name across all arrays (`GetAssetByName`), and the arrays group
//! sprites by texture size. The export sorts the sprites into the categories of the 1.0 sheets,
//! so that the UI reads every tree version the same way.

use crate::assets::dds_atlas::SheetFormat;

/// What the tree view draws from a texture array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ArrayArt {
    /// Node icons.
    Skills,
    /// Frames and group backgrounds (`group-background_*`).
    GroupBackground,
    /// Class and ascendancy art, and the tree wheel (`ascendancy-background_*`).
    AscendancyBackground,
    /// The art behind notables and groups.
    MasteryActiveEffect,
    /// The art of socketed jewels.
    JewelSockets,
    /// The art of Distilled Emotions.
    Oils,
    /// Timeless jewel art.
    Legion,
}

impl ArrayArt {
    /// The format of the sheets. Upstream draws the arrays at full resolution; the large painted
    /// art is lossy, as the 1.0 sheets are, and the rest is lossless.
    pub(in crate::assets) const fn sheet_format(self) -> SheetFormat {
        match self {
            Self::AscendancyBackground | Self::MasteryActiveEffect => SheetFormat::LossyWebp,
            Self::Skills
            | Self::GroupBackground
            | Self::JewelSockets
            | Self::Oils
            | Self::Legion => SheetFormat::Png,
        }
    }
}

/// What the tree view draws from the texture array `file_name`. `None` for an array that it does
/// not draw.
pub(super) fn array_art(file_name: &str) -> Result<Option<ArrayArt>, String> {
    let prefix = file_name
        .split_once('_')
        .map_or(file_name, |(prefix, _)| prefix);
    let art = match prefix {
        "skills" => ArrayArt::Skills,
        // Upstream draws icons from whichever of `skills` and `skills-disabled` loads last; the
        // export draws them from `skills` as 1.0 does. Upstream never draws `lines` (`Curves*`)
        // and loads the monster icons from `Assets.lua`.
        "skills-disabled" | "lines" | "monster-categories" => return Ok(None),
        "group-background" => ArrayArt::GroupBackground,
        "ascendancy-background" => ArrayArt::AscendancyBackground,
        "mastery-active-effect" => ArrayArt::MasteryActiveEffect,
        "jewel-sockets" => ArrayArt::JewelSockets,
        "oils" => ArrayArt::Oils,
        "legion" => ArrayArt::Legion,
        _ => {
            return Err(format!(
                "unrecognized PoE 2 tree texture array '{file_name}'"
            ));
        }
    };
    Ok(Some(art))
}

/// The manifest category of the sprite `name`, as the 1.0 sheets have it: the frames in `frame`,
/// and the group backgrounds and the tree wheel in `groupBackground`.
pub(super) fn sprite_category(art: ArrayArt, name: &str) -> &'static str {
    match art {
        ArrayArt::Skills => "skills",
        ArrayArt::GroupBackground
            if name.starts_with("PSGroupBackground") || name.starts_with("PSStartNode") =>
        {
            "groupBackground"
        }
        ArrayArt::GroupBackground => "frame",
        ArrayArt::AscendancyBackground if name.starts_with("BGTree") => "groupBackground",
        ArrayArt::AscendancyBackground => "ascendancyBackground",
        ArrayArt::MasteryActiveEffect => "masteryActiveEffect",
        ArrayArt::JewelSockets => "jewelSockets",
        ArrayArt::Oils => "oils",
        ArrayArt::Legion => "legion",
    }
}

#[cfg(test)]
mod tests {
    use super::{ArrayArt, array_art, sprite_category};

    #[test]
    fn arrays_map_to_what_the_tree_view_draws() -> Result<(), String> {
        assert_eq!(
            array_art("skills_128_128_BC1.dds.zst")?,
            Some(ArrayArt::Skills)
        );
        assert_eq!(array_art("skills-disabled_128_128_BC1.dds.zst")?, None);
        assert_eq!(array_art("lines_1436_1436_BC7.dds.zst")?, None);
        assert_eq!(
            array_art("oils_108_108_RGBA.dds.zst")?,
            Some(ArrayArt::Oils)
        );
        let err = array_art("portraits_64_64_BC7.dds.zst")
            .err()
            .ok_or("expected an error")?;
        assert!(err.contains("portraits_64_64"), "{err}");
        Ok(())
    }

    #[test]
    fn sprites_take_the_categories_of_the_sheets() {
        let frames = ArrayArt::GroupBackground;
        assert_eq!(sprite_category(frames, "PSSkillFrame"), "frame");
        assert_eq!(
            sprite_category(frames, "Abyssal LichFrameSmallAllocated"),
            "frame"
        );
        assert_eq!(
            sprite_category(frames, "PSGroupBackground1"),
            "groupBackground"
        );
        let classes = ArrayArt::AscendancyBackground;
        assert_eq!(sprite_category(classes, "BGTreeActive"), "groupBackground");
        assert_eq!(
            sprite_category(classes, "ClassesDeadeye"),
            "ascendancyBackground"
        );
    }
}
