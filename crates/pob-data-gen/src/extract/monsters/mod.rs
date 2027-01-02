//! Game-file extraction and `data-src` builders for `minions` and `boss_skills`.

mod boss_damage;
mod boss_skills;
pub(super) mod cli;
mod minions;
mod object_template;
mod source;
mod spawn;
mod spirit;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use pob_core::Game;

use self::boss_skills::extract_poe1_boss_skills_from_install;
use self::minions::extract_minions_from_install;
use self::source::{load_minion_sources, load_poe1_boss_skills_source, load_poe2_boss_skills};
pub(super) use self::spawn::SpawnIndex;
use crate::assets::game_files::GameInstall;
use crate::extract::skills::read_skill_stat_map;
use crate::game_data::{BossSkillDef, MinionDef};

/// Extracts the `minions` table for `game` from `install`, `data-src/<game>/minions/`, and
/// `data-src/<game>/skill_stat_map.json`. A hand-written skill id must be a `GrantedEffects` row
/// or one of `known_skills`.
pub(super) fn extract_minions(
    game: Game,
    install: &GameInstall,
    data_src: &Path,
    known_skills: &HashSet<String>,
) -> Result<BTreeMap<String, MinionDef>, String> {
    let open = install.open(game)?;
    let sources = load_minion_sources(data_src, game)?;
    let skill_stat_map = read_skill_stat_map(data_src, game)?;
    extract_minions_from_install(&open, &sources, &skill_stat_map, known_skills)
}

/// Extracts `PoE` 1 `boss_skills` from `install` and `data-src/poe1/boss_skills.json`.
pub(super) fn extract_poe1_boss_skills(
    install: &GameInstall,
    data_src: &Path,
) -> Result<BTreeMap<String, BossSkillDef>, String> {
    let open = install.open(Game::Poe1)?;
    let source = load_poe1_boss_skills_source(data_src)?;
    extract_poe1_boss_skills_from_install(&open, &source)
}

/// Loads `PoE` 2 `boss_skills` from `data-src/poe2/boss_skills.json`.
pub(super) fn build_poe2_boss_skills(
    data_src: &Path,
) -> Result<BTreeMap<String, BossSkillDef>, String> {
    load_poe2_boss_skills(data_src)
}
