//! Deterministic synthetic build XML files for targeted parity edge cases.
//!
//! Each build changes one mechanic on top of a bare character, so a parity diff points at the
//! mechanic. Config `customMods` text carries most mechanics, because upstream `ModParser` reads it
//! the same way as item and passive text. Output has no timestamps or random values.

mod poe1;
mod poe2;
mod render;

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;

/// One skill gem in a [`SyntheticSkillGroup`].
#[derive(Debug, Clone, Copy)]
pub struct SyntheticGem {
    /// Display name (`nameSpec`).
    pub name: &'static str,
    /// Gem path (`gemId`).
    pub gem_id: &'static str,
    /// Gem variant (`variantId`).
    pub variant_id: &'static str,
    /// Skill id (`skillId`).
    pub skill_id: &'static str,
    /// Gem level.
    pub level: u32,
}

/// Socket group with a slot and gems.
#[derive(Debug, Clone, Copy)]
pub struct SyntheticSkillGroup {
    /// Item slot that holds the group.
    pub slot: &'static str,
    /// Gems in the group. The first gem is the main skill.
    pub gems: &'static [SyntheticGem],
}

/// Item equipped in a slot.
#[derive(Debug, Clone, Copy)]
pub struct SyntheticItem {
    /// Slot name, such as `Body Armour`.
    pub slot: &'static str,
    /// Rare item name.
    pub name: &'static str,
    /// Base type name.
    pub base: &'static str,
    /// Explicit modifier lines.
    pub lines: &'static [&'static str],
}

/// Value of a config input.
#[derive(Debug, Clone, Copy)]
pub enum SyntheticConfigValue {
    /// `boolean` input.
    Bool(bool),
    /// `number` input.
    Num(u32),
    /// `string` input.
    Text(&'static str),
}

/// Definition of one synthetic build.
#[derive(Debug, Clone, Copy)]
pub struct SyntheticBuild {
    /// File name without extension.
    pub id: &'static str,
    /// Character class name.
    pub class_name: &'static str,
    /// Character level.
    pub level: u32,
    /// Bandit quest choice (`bandit`). Only `PoE 1` has it.
    pub bandit: Option<&'static str>,
    /// Extra XML inside `<Spec>`, such as `PoE 2` attribute overrides.
    pub spec_extra: &'static str,
    /// Equipped items.
    pub items: &'static [SyntheticItem],
    /// Socket groups.
    pub skills: &'static [SyntheticSkillGroup],
    /// Config inputs, written in this order.
    pub config: &'static [(&'static str, SyntheticConfigValue)],
    /// Lines for the `customMods` config input.
    pub custom_mods: &'static [&'static str],
}

impl SyntheticBuild {
    /// Bare level 90 character without items, skills, or config.
    pub const BARE: Self = Self {
        id: "",
        class_name: "",
        level: 90,
        bandit: None,
        spec_extra: "",
        items: &[],
        skills: &[],
        config: &[],
        custom_mods: &[],
    };
}

/// Returns the synthetic builds of a game, in file name order.
#[must_use]
pub fn builds(game: Game) -> &'static [SyntheticBuild] {
    match game {
        Game::Poe1 => poe1::BUILDS,
        Game::Poe2 => poe2::BUILDS,
    }
}

/// Writes the synthetic builds of both games below `out` as `<game>/builds/<id>.xml`.
///
/// Returns the written paths. Existing files with the same names are replaced.
///
/// # Errors
///
/// Returns a message if a directory or file cannot be written.
pub fn write_all(out: &Path) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    for game in [Game::Poe1, Game::Poe2] {
        let dir = out.join(game.as_str()).join("builds");
        fs::create_dir_all(&dir)
            .map_err(|err| format!("failed to create {}: {err}", dir.display()))?;
        for build in builds(game) {
            let path = dir.join(format!("{}.xml", build.id));
            fs::write(&path, render::build_xml(game, build)?)
                .map_err(|err| format!("failed to write {}: {err}", path.display()))?;
            written.push(path);
        }
    }
    Ok(written)
}
