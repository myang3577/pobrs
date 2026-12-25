//! Extract gems and granted effects from the client and apply the rules in data-src.

pub(super) mod cli;
pub(in crate::extract) mod dat;
mod encode;
mod gem_list;
mod level;
mod lua;
mod poe1;
mod poe2;
mod rules;
mod shared;
mod syntax;
mod template;
#[cfg(test)]
mod tests;

pub(crate) use self::rules::StatMap;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use pob_core::Game;

use self::dat::Dat;
use self::encode::EncodedSkills;
use self::gem_list::ExtractedGem;
use self::poe1::Poe1Skills;
use self::poe2::Poe2Skills;
use self::rules::{GlobalTables, WithoutTemplate, templates_dir, validate_directives};
use self::template::{Directives, Template};
use crate::assets::game_files::OpenInstall;
use crate::constants::SkillStatMapping;
use crate::extract::tables::decode_utf16_le;

/// Reads and validates `data-src/<game>/skill_stat_map.json` into typed stat mappings.
pub(in crate::extract) fn read_skill_stat_map(
    data_src: &Path,
    game: Game,
) -> Result<BTreeMap<String, SkillStatMapping>, String> {
    StatMap::read(data_src, game)?.mappings()
}

fn extract_skills(install: &OpenInstall, data_src: &Path) -> Result<EncodedSkills, String> {
    let globals = GlobalTables::read(data_src, install.game)?;
    let without_template = WithoutTemplate::read(data_src, install.game)?;
    let templates = templates_dir(data_src, install.game);
    let mut out = Template::new(&globals);
    let mut read_templates = |names: &[&'static str], directives: &mut dyn Directives| {
        for &name in names {
            let path = templates.join(format!("{name}.txt"));
            let text = fs::read_to_string(&path)
                .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
            validate_directives(install.game, &path, &text, &globals)?;
            directives.start_template(name);
            out.read(&path, &text, directives)?;
        }
        Ok::<(), String>(())
    };
    let (missing, gems) = match install.game {
        Game::Poe1 => {
            let dat = Dat::load(install, &poe1::TABLES)?;
            let path = "Metadata/StatDescriptions/skillpopup_stat_filters.txt";
            let bytes = install
                .files
                .read(path)
                .map_err(|err| format!("failed to read {path}: {err}"))?;
            let filters = decode_utf16_le(&bytes)?;
            let mut directives = Poe1Skills::new(&dat, &filters);
            read_templates(&poe1::TEMPLATES, &mut directives)?;
            let gems = directives.gems();
            (
                gems.without_template(&dat, &poe1::GEM_LIST)?,
                gems.read_list(&dat, &poe1::GEM_LIST)?,
            )
        }
        Game::Poe2 => {
            let dat = Dat::load(install, &poe2::TABLES)?;
            let mut directives = Poe2Skills::new(&dat)?;
            read_templates(&poe2::TEMPLATES, &mut directives)?;
            let gems = directives.gems();
            (
                gems.without_template(&dat, &poe2::GEM_LIST)?,
                gems.read_list(&dat, &poe2::GEM_LIST)?,
            )
        }
    };
    let skills = out.finish();
    let mut missing_skills = BTreeMap::new();
    for ExtractedGem { gem, .. } in gems.values() {
        for id in &gem.additional_granted_effect_ids {
            if !skills.contains_key(id) {
                missing_skills.insert(id.clone(), gem.name.clone());
            }
        }
    }
    without_template.check(&missing, &missing_skills)?;
    encode::encode(install.game, &globals, gems, skills)
}
