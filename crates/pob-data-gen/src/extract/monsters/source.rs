//! Hand-written rule sources under `data-src/<game>/` for minions, spectres, and boss skills.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;

use crate::constants::{SkillStatMapping, StatModTemplate};
use crate::game_data::{BossSkillDef, MinionDef};

/// One `#monster` / `#spectre` directive entry from
/// `data-src/<game>/minions/{minions,spectres}.json`.
#[derive(Debug, Clone, Deserialize)]
pub(super) struct MinionDirective {
    /// Output key in `minions`. Defaults to `variety_id`.
    #[serde(default)]
    pub(super) id: Option<String>,
    /// `MonsterVarieties.Id` to read from the game install.
    pub(super) variety_id: String,
    /// Optional limit stat name (`#limit`).
    #[serde(default)]
    pub(super) limit: Option<String>,
    /// True for minions that fight for the enemy (`#hostile true`).
    #[serde(default)]
    pub(super) hostile: bool,
    /// True when tagged with `#flags recommendedSpectre`.
    #[serde(default)]
    pub(super) recommended_spectre: bool,
    /// True when tagged with `#flags recommendedBeast`.
    #[serde(default)]
    pub(super) recommended_beast: bool,
    /// Extra granted effect IDs appended to `skill_list` (`#skill` or trailing `#monster` args).
    #[serde(default)]
    pub(super) extra_skills: Vec<String>,
    /// Extra modifiers appended to `mod_list` (`#mod`).
    #[serde(default)]
    pub(super) extra_mods: Vec<StatModTemplate>,
}

impl MinionDirective {
    /// Output key in the `minions` map.
    pub(super) fn output_id(&self) -> &str {
        self.id.as_deref().unwrap_or(&self.variety_id)
    }
}

/// Contents of `data-src/<game>/minions/minions.json` or `spectres.json`.
#[derive(Debug, Clone, Deserialize)]
pub(super) struct MinionSourceFile {
    /// Hand-written directives that read from the game install.
    pub(super) entries: Vec<MinionDirective>,
    /// Synthetic minions defined without a `MonsterVarieties` row (for example `GuardianRelicAll`).
    #[serde(default)]
    pub(super) custom: BTreeMap<String, MinionDef>,
}

/// Combined minion and spectre directive sources for one game.
#[derive(Debug, Clone)]
pub(super) struct MinionSources {
    pub(super) minions: MinionSourceFile,
    pub(super) spectres: MinionSourceFile,
}

/// Contents of `data-src/poe1/boss_skills.json`.
#[derive(Debug, Clone, Deserialize)]
pub(super) struct BossSkillsSource {
    pub(super) bosses: Vec<BossDirective>,
}

/// One `#boss` section from `data-src/poe1/boss_skills.json`.
#[derive(Debug, Clone, Deserialize)]
pub(super) struct BossDirective {
    pub(super) monster_id: String,
    pub(super) earlier_uber: bool,
    pub(super) map_boss: bool,
    pub(super) skills: Vec<BossSkillDirective>,
}

/// One `#skill` entry from `data-src/poe1/boss_skills.json`.
#[derive(Debug, Clone, Deserialize)]
pub(super) struct BossSkillDirective {
    pub(super) name: String,
    pub(super) granted_id: String,
    #[serde(default)]
    pub(super) granted_id2: Option<String>,
    #[serde(default)]
    pub(super) granted_id_uber: Option<String>,
    #[serde(default = "default_skill_index")]
    pub(super) skill_index: usize,
    #[serde(default)]
    pub(super) skill_index_uber: Option<usize>,
    #[serde(default = "default_extra_damage_mult")]
    pub(super) extra_damage_mult: f64,
    #[serde(default)]
    pub(super) stages: Option<u32>,
    #[serde(default)]
    pub(super) speed_mult: Option<u32>,
    #[serde(default)]
    pub(super) old_method: Option<OldMethodDamage>,
    #[serde(default)]
    pub(super) uber_enemy_mods: Vec<StatModTemplate>,
}

const fn default_skill_index() -> usize {
    1
}

const fn default_extra_damage_mult() -> f64 {
    1.0
}

/// Legacy hardcoded base damage values from upstream `Export/Scripts/bossData.lua` (`oldMethod`).
#[derive(Debug, Clone, Deserialize)]
pub(super) struct OldMethodDamage {
    pub(super) damage: BTreeMap<String, OldMethodDamageEntry>,
    #[serde(default)]
    pub(super) uber_damage_mult_percent: Option<f64>,
}

/// One damage type entry of [`OldMethodDamage`].
#[derive(Debug, Clone, Copy, Deserialize)]
pub(super) struct OldMethodDamageEntry {
    pub(super) base: f64,
    pub(super) range_percent: f64,
}

/// Reads `data-src/<game>/minions/{minions,spectres}.json`.
pub(super) fn load_minion_sources(data_src: &Path, game: Game) -> Result<MinionSources, String> {
    let dir = data_src.join(game.as_str()).join("minions");
    let minions = read_json(&dir.join("minions.json"))?;
    let spectres = read_json(&dir.join("spectres.json"))?;
    Ok(MinionSources { minions, spectres })
}

/// Reads `data-src/poe1/boss_skills.json`.
pub(super) fn load_poe1_boss_skills_source(data_src: &Path) -> Result<BossSkillsSource, String> {
    read_json(&data_src.join("poe1").join("boss_skills.json"))
}

/// Reads `data-src/poe2/boss_skills.json` directly into the bundle shape.
pub(super) fn load_poe2_boss_skills(
    data_src: &Path,
) -> Result<BTreeMap<String, BossSkillDef>, String> {
    read_json(&data_src.join("poe2").join("boss_skills.json"))
}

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
