//! The icons of the database categories that have no item to show them. The export reads them from
//! the local game install.

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;

use crate::assets::dds::write_png;
use crate::assets::game_files::{OpenInstall, read_texture};

/// The folder of the icons in the assets of a game.
pub(crate) const SECTION_ICONS_DIR: &str = "ui/sections/";

/// The name and the texture of each icon of `game`.
#[must_use]
pub const fn section_icons(game: Game) -> &'static [(&'static str, &'static str)] {
    match game {
        Game::Poe1 => &[
            ("achievements", "Art/2DItems/Hideout/MarchTrophy3.dds"),
            ("areas", "Art/2DItems/Hideout/Waypoint.dds"),
            ("atlas", "Art/2DItems/Hideout/MapDevice.dds"),
            ("crafting-bench", "Art/2DItems/Hideout/CraftingBench.dds"),
            ("heist", "Art/2DArt/QuestIcons/Heist.dds"),
            ("hideouts", "Art/2DArt/QuestIcons/Hideout.dds"),
            ("monsters", "Art/2DArt/QuestIcons/Brutus.dds"),
            ("quests", "Art/2DArt/QuestIcons/MedicineChest.dds"),
            ("sanctum", "Art/2DArt/QuestIcons/SanctumTutorial.dds"),
            ("shrines", "Art/2DArt/BuffIcons/Shrine_Speed.dds"),
        ],
        Game::Poe2 => &[
            (
                "achievements",
                "Art/Textures/Interface/2D/2DArt/UIImages/InGame/ConsoleNew/Achievements/PlatinumTrophy.dds",
            ),
            ("areas", "Art/2DItems/Hideout/Waypoint.dds"),
            ("atlas", "Art/2DItems/Hideout/MapAffinityStash.dds"),
            ("hideouts", "Art/2DItems/Hideout/WellObjects.dds"),
            (
                "monsters",
                "Art/Textures/Interface/2D/2DArt/UIImages/InGame/ConsoleNew/Achievements/Defeat100Bosses.dds",
            ),
            ("quests", "Art/2DArt/QuestIcons/Four/TreacherousGround.dds"),
            (
                "sanctum",
                "Art/Textures/Interface/2D/2DArt/UIImages/InGame/Sanctum/ScorpionBossIcon.dds",
            ),
            ("shrines", "Art/2DArt/BuffIcons/shrine_massive.dds"),
            (
                "temple",
                "Art/Textures/Interface/2D/2DArt/UIImages/InGame/ConsoleNew/Achievements/LostTemple.dds",
            ),
        ],
    }
}

/// Writes each icon of the game as a `PNG` file into [`SECTION_ICONS_DIR`] and adds its
/// `ui_icons` entry `sections/<name>`.
pub(crate) fn export_section_icons(
    install: &OpenInstall,
    out_dir: &Path,
    ui_icons: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    for (name, texture) in section_icons(install.game) {
        let image = read_texture(&install.files, texture)?.require(texture)?;
        let path = format!("{SECTION_ICONS_DIR}{name}.png");
        write_png(&out_dir.join(&path), &image)?;
        ui_icons.insert(format!("sections/{name}"), path);
    }
    Ok(())
}
