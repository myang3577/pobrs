//! Hand-written rule sources under `data-src/<game>/` for minions, spectres, and boss skills.
//!
//! People edit these files by hand, so the loaders reject unknown fields, duplicate keys and
//! entries, and malformed values, with an error that names the file and the entry.

mod boss_skills;
mod minions;
mod strict;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

pub(super) use self::boss_skills::{
    BossDirective, BossSkillDirective, BossSkillsSource, OldMethodDamage,
    load_poe1_boss_skills_source, load_poe2_boss_skills,
};
#[cfg(test)]
pub(super) use self::boss_skills::{
    OldMethodDamageEntry, parse_poe1_boss_skills, parse_poe2_boss_skills,
};
pub(super) use self::minions::{MinionDirective, MinionSources, load_minion_sources};
#[cfg(test)]
pub(super) use self::minions::{MinionFileKind, MinionSourceFile, parse_minion_file};
#[cfg(test)]
pub(super) use self::strict::parse_bytes;
use crate::constants::SkillStatMapping;

/// Reads `skill_stat_map` from a compiled `constants-<game>.json` file.
pub(super) fn load_skill_stat_map(
    constants_path: &Path,
) -> Result<BTreeMap<String, SkillStatMapping>, String> {
    #[derive(Deserialize)]
    struct SkillStatMapFile {
        skill_stat_map: BTreeMap<String, SkillStatMapping>,
    }
    let parsed: SkillStatMapFile = read_json(constants_path)?;
    Ok(parsed.skill_stat_map)
}

pub(super) fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let bytes =
        fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    serde_json::from_slice(&bytes)
        .map_err(|err| format!("invalid JSON in {}: {err}", path.display()))
}
