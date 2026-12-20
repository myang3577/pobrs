//! Exports the gems and granted effects of the game files as upstream's `Data/Gems.lua` and
//! `Data/Skills/*.lua`, with the rules of upstream `Export/Scripts/skills.lua`. The skill
//! templates of `data-src/<game>/skills/` (upstream `Export/Skills/*.txt`) are an input: their
//! `#` directives read the game tables, and their other lines (stat maps, skill parts, base
//! modifiers) are copied. The flag and skill type tables that those lines read are written as
//! `Global.lua`. The game data export loads the written files in place of upstream's.

pub(super) mod cli;
pub(in crate::extract) mod dat;
mod gem_list;
mod level;
mod lua;
mod poe1;
mod poe2;
mod rules;
mod shared;
mod template;
#[cfg(test)]
mod tests;

pub(crate) use self::rules::StatMap;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use pob_core::Game;
use serde::Serialize;

use self::dat::Dat;
use self::poe1::Poe1Skills;
use self::poe2::Poe2Skills;
use self::rules::{GlobalTables, templates_dir, validate_directives, validate_references};
use self::template::{Directives, process_template};
use crate::assets::export::replace_file_atomic;
use crate::assets::game_files::{GameInstall, OpenInstall};
use crate::constants::SkillStatMapping;
use crate::extract::tables::decode_utf16_le;

/// Reads and validates `data-src/<game>/skill_stat_map.json` into typed stat mappings.
pub(in crate::extract) fn read_skill_stat_map(
    data_src: &Path,
    game: Game,
) -> Result<BTreeMap<String, SkillStatMapping>, String> {
    StatMap::read(data_src, game)?.mappings()
}

/// The written files of a skill export.
pub(super) struct SkillFiles {
    /// `Skills/<template>.lua` files, by template name.
    pub(super) skills: Vec<(&'static str, String)>,
    /// `Gems.lua`.
    pub(super) gems: String,
    /// `Global.lua`: the flag and skill type tables.
    pub(super) global: String,
}

/// The counts of a skill export.
#[derive(Debug, Serialize)]
pub(super) struct SkillFilesSummary {
    pub(super) game: Game,
    pub(super) client_build: u32,
    pub(super) template_count: usize,
}

/// Exports the skill files of `install` with the skill rules of `data_src` into `out_dir`
/// (`Skills/*.lua`, `Gems.lua`, and `Global.lua`).
pub(super) fn export_skill_files(
    game: Game,
    install: &GameInstall,
    data_src: &Path,
    out_dir: &Path,
) -> Result<SkillFilesSummary, String> {
    let files = skill_files(&install.open(game)?, data_src)?;
    let skills_dir = out_dir.join("Skills");
    fs::create_dir_all(&skills_dir)
        .map_err(|err| format!("failed to create {}: {err}", skills_dir.display()))?;
    for (name, text) in &files.skills {
        replace_file_atomic(&skills_dir.join(format!("{name}.lua")), text)?;
    }
    replace_file_atomic(&out_dir.join("Gems.lua"), &files.gems)?;
    replace_file_atomic(&out_dir.join("Global.lua"), &files.global)?;
    Ok(SkillFilesSummary {
        game,
        client_build: install.client_build,
        template_count: files.skills.len(),
    })
}

/// The skill files of an open install, with the skill rules of `data_src`.
pub(super) fn skill_files(install: &OpenInstall, data_src: &Path) -> Result<SkillFiles, String> {
    let globals = GlobalTables::read(data_src, install.game)?;
    let templates = templates_dir(data_src, install.game);
    let mut skill_ids = BTreeSet::new();
    let read_template = |name: &str, directives: &mut dyn Directives| {
        let path = templates.join(format!("{name}.txt"));
        let text = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        validate_directives(install.game, &path, &text, &globals)?;
        let generated = process_template(install.game, &text, directives)
            .map_err(|err| format!("{}: {err}", path.display()))?;
        validate_references(&path, &generated, &globals, &mut skill_ids)?;
        Ok(generated)
    };
    let global = globals.lua();
    match install.game {
        Game::Poe1 => {
            let dat = Dat::load(install, &poe1::TABLES)?;
            let filters = read_text(
                install,
                "Metadata/StatDescriptions/skillpopup_stat_filters.txt",
            )?;
            let mut directives = Poe1Skills::new(&dat, &filters);
            let skills = export_templates(&poe1::TEMPLATES, read_template, &mut directives)?;
            let gems = directives.gems().write_list(&dat, &poe1::GEM_LIST)?;
            Ok(SkillFiles {
                skills,
                gems,
                global,
            })
        }
        Game::Poe2 => {
            let dat = Dat::load(install, &poe2::TABLES)?;
            let mut directives = Poe2Skills::new(&dat);
            let skills = export_templates(&poe2::TEMPLATES, read_template, &mut directives)?;
            let gems = directives.gems().write_list(&dat, &poe2::GEM_LIST)?;
            Ok(SkillFiles {
                skills,
                gems,
                global,
            })
        }
    }
}

/// The skill files of the templates `names`, in order.
fn export_templates(
    names: &[&'static str],
    mut read_template: impl FnMut(&str, &mut dyn Directives) -> Result<String, String>,
    directives: &mut impl Directives,
) -> Result<Vec<(&'static str, String)>, String> {
    names
        .iter()
        .map(|&name| {
            directives.start_template(name);
            Ok((name, read_template(name, directives)?))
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
