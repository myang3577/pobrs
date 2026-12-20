//! Exports the gems and granted effects of the game files as upstream's `Data/Gems.lua` and
//! `Data/Skills/*.lua`, with the rules of upstream `Export/Scripts/skills.lua`. The skill
//! templates (`Export/Skills/*.txt`) are an input: their `#` directives read the game tables, and
//! their other lines (stat maps, skill parts, base modifiers) are copied. The game data export
//! loads the written files in place of upstream's.

pub(super) mod cli;
pub(in crate::extract) mod dat;
mod gem_list;
mod level;
mod lua;
mod poe1;
mod poe2;
mod shared;
mod template;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::Path;

use pob_core::Game;
use serde::Serialize;

use self::dat::Dat;
use self::poe1::Poe1Skills;
use self::poe2::Poe2Skills;
use self::template::{Directives, process_template};
use crate::assets::export::replace_file_atomic;
use crate::assets::game_files::{GameInstall, OpenInstall};
use crate::extract::tables::decode_utf16_le;

/// The written files of a skill export.
pub(super) struct SkillFiles {
    /// `Skills/<template>.lua` files, by template name.
    pub(super) skills: Vec<(&'static str, String)>,
    /// `Gems.lua`.
    pub(super) gems: String,
}

/// The counts of a skill export.
#[derive(Debug, Serialize)]
pub(super) struct SkillFilesSummary {
    pub(super) game: Game,
    pub(super) client_build: u32,
    pub(super) template_count: usize,
}

/// Exports the skill files of `install` with the templates of `templates` (upstream
/// `src/Export/Skills`) into `out_dir` (`Skills/*.lua` and `Gems.lua`).
pub(super) fn export_skill_files(
    game: Game,
    install: &GameInstall,
    templates: &Path,
    out_dir: &Path,
) -> Result<SkillFilesSummary, String> {
    let files = skill_files(&install.open(game)?, templates)?;
    let skills_dir = out_dir.join("Skills");
    fs::create_dir_all(&skills_dir)
        .map_err(|err| format!("failed to create {}: {err}", skills_dir.display()))?;
    for (name, text) in &files.skills {
        replace_file_atomic(&skills_dir.join(format!("{name}.lua")), text)?;
    }
    replace_file_atomic(&out_dir.join("Gems.lua"), &files.gems)?;
    Ok(SkillFilesSummary {
        game,
        client_build: install.client_build,
        template_count: files.skills.len(),
    })
}

/// The skill files of an open install.
pub(super) fn skill_files(install: &OpenInstall, templates: &Path) -> Result<SkillFiles, String> {
    let read_template = |name: &str| {
        let path = templates.join(format!("{name}.txt"));
        fs::read_to_string(&path).map_err(|err| format!("failed to read {}: {err}", path.display()))
    };
    match install.game {
        Game::Poe1 => {
            let dat = Dat::load(install, &poe1::TABLES)?;
            let filters = read_text(
                install,
                "Metadata/StatDescriptions/skillpopup_stat_filters.txt",
            )?;
            let mut directives = Poe1Skills::new(&dat, &filters);
            let skills =
                export_templates(Game::Poe1, &poe1::TEMPLATES, read_template, &mut directives)?;
            let gems = directives.gems().write_list(&dat, &poe1::GEM_LIST)?;
            Ok(SkillFiles { skills, gems })
        }
        Game::Poe2 => {
            let dat = Dat::load(install, &poe2::TABLES)?;
            let mut directives = Poe2Skills::new(&dat);
            let skills =
                export_templates(Game::Poe2, &poe2::TEMPLATES, read_template, &mut directives)?;
            let gems = directives.gems().write_list(&dat, &poe2::GEM_LIST)?;
            Ok(SkillFiles { skills, gems })
        }
    }
}

/// The skill files of the templates `names`, in order.
fn export_templates(
    game: Game,
    names: &[&'static str],
    read_template: impl Fn(&str) -> Result<String, String>,
    directives: &mut impl Directives,
) -> Result<Vec<(&'static str, String)>, String> {
    names
        .iter()
        .map(|&name| {
            directives.start_template(name);
            Ok((
                name,
                process_template(game, &read_template(name)?, directives)?,
            ))
        })
        .collect()
}

fn read_text(install: &OpenInstall, path: &str) -> Result<String, String> {
    let bytes = install
        .files
        .read(path)
        .map_err(|err| format!("failed to read {path}: {err}"))?;
    decode_utf16_le(&bytes)
}
