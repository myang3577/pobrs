//! Tests of the node sprites, and the art fixtures that the tests of the node draw items share.

mod inputs;
mod poe1;
mod poe2;
mod replacement;

use std::error::Error;

use pob_core::Game;
use serde_json::{Value, json};

use super::{FrameState, NodeArtInput, NodePart};
use crate::art::TreeArt;
use crate::geometry::Size;
use crate::layout::{GraphNode, NodeStyle};
use crate::test_support;

/// The `PoE` 1 icon of the fixtures.
pub(crate) const POE1_ICON: &str = "Art/2DArt/SkillIcons/passives/2handeddamage.png";
/// The `PoE` 2 icon of the fixtures.
pub(crate) const POE2_ICON: &str = "Art/2DArt/SkillIcons/passives/LightningDamagenode.png";
/// The `PoE` 2 icon of the fixture tree before 1.0.
pub(crate) const POE2_ARRAY_ICON: &str = "Art/2DArt/SkillIcons/passives/LightningDamagenode.dds";

/// The sheets of the tests are this many pixels.
const SHEET_SIZE: Size = Size::new(98.0, 98.0);

/// The sprites `keys` of a category, each a square of `side` pixels on `sheet`.
fn squares(sheet: &str, keys: &[&str], side: u32) -> Value {
    keys.iter()
        .map(|&key| (key.to_owned(), json!([sheet, side, side])))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

impl TreeArt {
    /// Sprite keys of upstream `PoE` 1 `3_30/sprites.lua`, one sheet per category, all loaded.
    pub(crate) fn poe1_node_fixture() -> Result<Self, Box<dyn Error>> {
        const ASCENDANCY: &str = "tree/ascendancy-3.webp";
        const AZMERI: &str = "tree/azmeri-bloodline-3.webp";
        const FRAME: &str = "tree/frame-3.png";
        let mut ascendancy = squares(
            ASCENDANCY,
            &[
                "AscendancyFrameSmallAllocated",
                "AscendancyFrameSmallCanAllocate",
                "AscendancyFrameSmallNormal",
            ],
            39,
        );
        ascendancy["AscendancyFrameLargeAllocated"] = json!([ASCENDANCY, 61, 61]);
        ascendancy["AscendancyMiddle"] = json!([ASCENDANCY, 31, 31]);
        ascendancy["ClassesSlayer"] = json!([ASCENDANCY, 498, 498]);
        let mut azmeri = squares(
            AZMERI,
            &[
                "CharmFrameAllocated",
                "CharmFrameCanAllocate",
                "CharmFrameNormal",
                "CharmSocketActiveDex",
                "CharmSocketActiveInt",
                "CharmSocketActiveStr",
            ],
            58,
        );
        azmeri["AscendancyFrameSmallAllocated"] = json!([AZMERI, 39, 39]);
        for class in ["ClassesPrimalist", "ClassesWarden", "ClassesWarlock"] {
            azmeri[class] = json!([AZMERI, 567, 537]);
        }
        let mut frame = squares(
            FRAME,
            &[
                "AzmeriJewelFrameAllocated",
                "AzmeriJewelFrameCanAllocate",
                "AzmeriJewelFrameUnallocated",
                "BlightedNotableFrameAllocated",
                "JewelFrameAllocated",
                "JewelFrameCanAllocate",
                "JewelFrameUnallocated",
                "JewelSocketAltActive",
                "NotableFrameAllocated",
                "NotableFrameUnallocated",
            ],
            58,
        );
        for key in [
            "PSSkillFrame",
            "PSSkillFrameActive",
            "PSSkillFrameHighlighted",
        ] {
            frame[key] = json!([FRAME, 39, 39]);
        }
        frame["KeystoneFrameCanAllocate"] = json!([FRAME, 83, 85]);
        let sprites = json!({
            "ascendancy": ascendancy,
            "azmeriBloodline": azmeri,
            "frame": frame,
            "jewel": squares(
                "tree/jewel-3.png",
                &[
                    "JewelSocketActiveBlightcore",
                    "JewelSocketActiveBlue",
                    "JewelSocketActiveRedAlt",
                ],
                58,
            ),
            "keystoneInactive": {POE1_ICON: ["tree/skills-disabled-3.jpg", 53, 53]},
            "mastery": {
                "Art/2DArt/SkillIcons/passives/MasteryBlank.png": ["tree/mastery-3.png", 50, 50],
            },
            "masteryActiveEffect": {"Art/Effect.png": ["tree/mastery-active-effect-3.png", 400, 400]},
            "masteryActiveSelected": {
                "Art/Active.png": ["tree/mastery-active-selected-3.png", 50, 50],
            },
            "masteryConnected": {"Art/Inactive.png": ["tree/mastery-connected-3.png", 50, 50]},
            "masteryInactive": {"Art/Inactive.png": ["tree/mastery-disabled-3.png", 50, 50]},
            "normalActive": {POE1_ICON: ["tree/skills-3.jpg", 26, 26]},
            "normalInactive": {POE1_ICON: ["tree/skills-disabled-3.jpg", 26, 26]},
            "notableActive": {POE1_ICON: ["tree/skills-3.jpg", 38, 38]},
            "notableInactive": {POE1_ICON: ["tree/skills-disabled-3.jpg", 38, 38]},
            "startNode": {
                "PSStartNodeBackgroundInactive": ["tree/group-background-3.png", 202, 202],
                "centermarauder": ["tree/group-background-3.png", 241, 222],
            },
            "trialmasterBloodline": {
                "AscendancyFrameSmallAllocated": ["tree/bloodline-3.webp", 39, 39],
                "ClassesTrialmaster": ["tree/bloodline-3.webp", 498, 498],
            },
        });
        test_support::art(Game::Poe1, &sprites, &json!({}), SHEET_SIZE)
    }

    /// Sprite keys of upstream `PoE` 2 `1_0/tree.lua` `spriteCoords`, as the export names them.
    pub(crate) fn poe2_node_fixture() -> Result<Self, Box<dyn Error>> {
        let mut frame = squares(
            "tree/frame.webp",
            &[
                "AscendancyFrameNormalAllocated",
                "JewelSocketAltCanAllocate",
                "NotableFrameUnallocated",
            ],
            80,
        );
        frame["AscendancyMiddle"] = json!(["tree/frame.webp", 50, 50]);
        frame["JewelFrameAllocated"] = json!(["tree/frame.webp", 76, 76]);
        frame["OracleFrameCanAllocate"] = json!(["tree/frame.webp", 51, 51]);
        frame["PSSkillFrameActive"] = json!(["tree/frame.webp", 51, 51]);
        let sprites = json!({
            "frame": frame,
            "frameDisabled": {
                "AscendancyMiddle": ["tree/frame-disabled.png", 50, 50],
                "JewelSocketAltCanAllocate": ["tree/frame-disabled.png", 80, 80],
            },
            "masteryActiveEffect": {"Art/MasteryLightningPattern.png": ["tree/mastery.webp", 244, 244]},
            "skills": {POE2_ICON: ["tree/skills.webp", 64, 64]},
            "skillsDisabled": {POE2_ICON: ["tree/skills-disabled.png", 64, 64]},
        });
        test_support::art(Game::Poe2, &sprites, &json!({}), SHEET_SIZE)
    }

    /// Sprite keys of an upstream `PoE` 2 `0_5/tree.lua` (`ddsCoords`), as the export sorts them
    /// into the categories of the 1.0 sheets.
    pub(crate) fn poe2_array_node_fixture() -> Result<Self, Box<dyn Error>> {
        let sprites = json!({
            "frame": {
                "Abyssal LichFrameSmallAllocated": ["tree/arrays/group-background_168_172.png", 168, 168],
                "AscendancyMiddle": ["tree/arrays/group-background_100_100.png", 100, 100],
                "GoldenNumber2": ["tree/arrays/group-background_108_108.png", 100, 100],
                "JewelFrameAllocated": ["tree/arrays/group-background_160_164.png", 160, 160],
                "LichFrameSmallAllocated": ["tree/arrays/group-background_168_172.png", 168, 168],
                "NotableFrameUnallocated": ["tree/arrays/group-background_160_164.png", 160, 160],
                "PSSkillFrameActive": ["tree/arrays/group-background_112_112.png", 102, 102],
                "art/bonusbg_active.dds": ["tree/arrays/group-background_188_188.png", 180, 180],
            },
            "jewelSockets": squares(
                "tree/arrays/jewel-sockets_160_164.png",
                &["Ruby", "Time-Lost Ruby", "Undying Hate"],
                160,
            ),
            "skills": {POE2_ARRAY_ICON: ["tree/arrays/skills_64_64.png", 64, 64]},
            "skillsDisabled": {POE2_ARRAY_ICON: ["tree/arrays/skills_64_64-disabled.png", 64, 64]},
        });
        test_support::art(Game::Poe2, &sprites, &json!({}), SHEET_SIZE)
    }

    /// Marks the image at `path` as not loaded, as while it still loads.
    pub(crate) fn unload(&mut self, path: &str) {
        if let Some(entry) = self.images.iter_mut().find(|entry| entry.path == path) {
            entry.size = None;
        }
    }
}

/// The category and the key of `part` in `art`.
fn name_of<'a>(art: &'a TreeArt, part: Option<NodePart<'_>>) -> Option<(&'a str, &'a str)> {
    let (sprite, _) = part?;
    art.sprites.iter().find_map(|(category, sprites)| {
        sprites
            .iter()
            .find(|(_, other)| std::ptr::eq(*other, sprite))
            .map(|(key, _)| (category.as_str(), key.as_str()))
    })
}

/// The half width of `part` in tree units: its upstream `PoE` 2 target size.
fn radius_of(part: Option<NodePart<'_>>) -> Option<f64> {
    part.map(|(_, size)| size.width / 2.0)
}

/// A node of `kind` named `n{id}` at the tree origin, with `icon`.
fn icon_node(id: u32, kind: NodeStyle, icon: &str) -> GraphNode {
    GraphNode {
        icon: Some(icon.to_owned()),
        ..test_support::node(id, kind, 0.0, 0.0)
    }
}

/// The art input of `node` in `state`. A node is allocated, and its icon full, in the allocated
/// state.
fn input(node: &GraphNode, state: FrameState) -> NodeArtInput<'_> {
    let allocated = state == FrameState::Alloc;
    NodeArtInput {
        node,
        allocated,
        state,
        full_icon: allocated,
        connected: false,
        anointed: false,
        cluster_socket: false,
        jewel: None,
        icon_override: None,
        ascendancy_override: None,
        frame_tint: None,
        icon_tint: None,
    }
}

#[test]
fn sizes_sprites_at_their_own_size_or_at_a_target_size() -> Result<(), Box<dyn Error>> {
    let art = TreeArt::poe1_node_fixture()?;
    let (_, size) = art
        .natural_part("normalActive", Some(POE1_ICON))
        .ok_or("the fixture has the icon")?;
    // 26 sprite pixels are 26 * 2.66 tree units.
    assert!((size.width - 26.0 * 2.66).abs() < 1e-9);
    let (_, sized) = art
        .sized_part("normalActive", Some(POE1_ICON), 37.0)
        .ok_or("the fixture has the icon")?;
    assert_eq!(sized, Size::new(74.0, 74.0));
    assert!(art.natural_part("normalActive", None).is_none());
    assert!(
        art.natural_part("normalActive", Some("Art/Missing.png"))
            .is_none()
    );
    Ok(())
}
