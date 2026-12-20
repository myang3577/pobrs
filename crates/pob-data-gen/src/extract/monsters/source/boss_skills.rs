//! `data-src/<game>/boss_skills.json`: `PoE` 1 boss directives and `PoE` 2 boss skills.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use super::minions::non_empty;
use super::strict::{entry_error, insert_unique, parse_entry, read_file};
use crate::constants::StatModTemplate;
use crate::extract::monsters::boss_damage::DAMAGE_TYPES;
use crate::game_data::BossSkillDef;

/// Contents of `data-src/poe1/boss_skills.json`.
#[derive(Debug, Clone)]
pub(in crate::extract::monsters) struct BossSkillsSource {
    /// Path of the file, for errors.
    pub(in crate::extract::monsters) path: PathBuf,
    pub(in crate::extract::monsters) bosses: Vec<BossDirective>,
}

impl BossSkillsSource {
    /// Formats an error of the boss `boss`.
    pub(in crate::extract::monsters) fn boss_error(
        &self,
        boss: &BossDirective,
        message: &str,
    ) -> String {
        entry_error(&self.path, &format!("boss '{}'", boss.name), &message)
    }

    /// Formats an error of the skill `skill` of the boss `boss`.
    pub(in crate::extract::monsters) fn skill_error(
        &self,
        boss: &BossDirective,
        skill: &str,
        message: &str,
    ) -> String {
        let entry = format!("boss '{}' skill '{skill}'", boss.name);
        entry_error(&self.path, &entry, &message)
    }
}

/// One `#boss` section from `data-src/poe1/boss_skills.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::extract::monsters) struct BossDirective {
    /// Name of the boss, for example `Shaper`.
    pub(in crate::extract::monsters) name: String,
    pub(in crate::extract::monsters) monster_id: String,
    pub(in crate::extract::monsters) earlier_uber: bool,
    pub(in crate::extract::monsters) map_boss: bool,
    pub(in crate::extract::monsters) skills: Vec<BossSkillDirective>,
}

/// One `#skill` entry from `data-src/poe1/boss_skills.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::extract::monsters) struct BossSkillDirective {
    pub(in crate::extract::monsters) name: String,
    pub(in crate::extract::monsters) granted_id: String,
    #[serde(default)]
    pub(in crate::extract::monsters) granted_id2: Option<String>,
    #[serde(default)]
    pub(in crate::extract::monsters) granted_id_uber: Option<String>,
    /// 1-based level row of the normal version.
    #[serde(default = "default_skill_index")]
    pub(in crate::extract::monsters) skill_index: usize,
    /// 1-based level row of the Uber version.
    #[serde(default)]
    pub(in crate::extract::monsters) skill_index_uber: Option<usize>,
    #[serde(default = "default_extra_damage_mult")]
    pub(in crate::extract::monsters) extra_damage_mult: f64,
    #[serde(default)]
    pub(in crate::extract::monsters) stages: Option<u32>,
    /// Use time multiplier in units of 1/10000.
    #[serde(default)]
    pub(in crate::extract::monsters) speed_mult: Option<u32>,
    #[serde(default)]
    pub(in crate::extract::monsters) old_method: Option<OldMethodDamage>,
    #[serde(default)]
    pub(in crate::extract::monsters) uber_enemy_mods: Vec<StatModTemplate>,
}

const fn default_skill_index() -> usize {
    1
}

const fn default_extra_damage_mult() -> f64 {
    1.0
}

impl BossSkillDirective {
    fn validate(&self) -> Result<(), String> {
        non_empty("name", &self.name)?;
        non_empty("granted_id", &self.granted_id)?;
        for (field, id) in [
            ("granted_id2", &self.granted_id2),
            ("granted_id_uber", &self.granted_id_uber),
        ] {
            if let Some(id) = id {
                non_empty(field, id)?;
            }
        }
        if self.skill_index == 0 || self.skill_index_uber == Some(0) {
            return Err("`skill_index` and `skill_index_uber` are 1-based".to_owned());
        }
        positive("extra_damage_mult", self.extra_damage_mult)?;
        if self.stages == Some(0) || self.speed_mult == Some(0) {
            return Err("`stages` and `speed_mult` must be greater than 0".to_owned());
        }
        self.old_method
            .as_ref()
            .map_or(Ok(()), OldMethodDamage::validate)
    }
}

/// Legacy hardcoded base damage values from upstream `Export/Scripts/bossData.lua` (`oldMethod`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::extract::monsters) struct OldMethodDamage {
    /// Base damage by damage type: `Physical`, `Lightning`, `Cold`, `Fire`, or `Chaos`.
    pub(in crate::extract::monsters) damage: BTreeMap<String, OldMethodDamageEntry>,
    #[serde(default)]
    pub(in crate::extract::monsters) uber_damage_mult_percent: Option<f64>,
}

impl OldMethodDamage {
    fn validate(&self) -> Result<(), String> {
        if self.damage.is_empty() {
            return Err("`old_method.damage` is empty".to_owned());
        }
        for (kind, entry) in &self.damage {
            if !DAMAGE_TYPES.contains(&kind.as_str()) {
                return Err(format!(
                    "unknown damage type '{kind}' in `old_method.damage`, expected one of {}",
                    DAMAGE_TYPES.join(", ")
                ));
            }
            positive("base", entry.base)?;
            if !(0.0..100.0).contains(&entry.range_percent) {
                return Err(format!(
                    "`range_percent` of {kind} is {}, expected at least 0 and less than 100",
                    entry.range_percent
                ));
            }
        }
        self.uber_damage_mult_percent
            .map_or(Ok(()), |pct| positive("uber_damage_mult_percent", pct))
    }
}

/// One damage type entry of [`OldMethodDamage`].
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::extract::monsters) struct OldMethodDamageEntry {
    pub(in crate::extract::monsters) base: f64,
    /// Damage spread in percent. `0` uses the spread of the monster type.
    pub(in crate::extract::monsters) range_percent: f64,
}

/// Reads and validates `data-src/poe1/boss_skills.json`.
pub(in crate::extract::monsters) fn load_poe1_boss_skills_source(
    data_src: &Path,
) -> Result<BossSkillsSource, String> {
    let path = data_src.join("poe1").join("boss_skills.json");
    parse_poe1_boss_skills(&path, read_file(&path)?)
}

/// Parses and validates the `PoE` 1 boss skill source file `path`.
pub(in crate::extract::monsters) fn parse_poe1_boss_skills(
    path: &Path,
    value: Value,
) -> Result<BossSkillsSource, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct RawFile {
        bosses: Vec<Value>,
    }
    let raw: RawFile = parse_entry(path, "top level", value)?;
    let mut bosses = Vec::with_capacity(raw.bosses.len());
    for (index, value) in raw.bosses.into_iter().enumerate() {
        let label = match value.get("name").and_then(Value::as_str) {
            Some(name) => format!("bosses[{index}] '{name}'"),
            None => format!("bosses[{index}]"),
        };
        let boss: BossDirective = parse_entry(path, &label, value)?;
        validate_boss(&boss).map_err(|msg| entry_error(path, &label, &msg))?;
        bosses.push(boss);
    }

    let mut boss_names = HashSet::new();
    let mut monsters = HashSet::new();
    let mut skill_names = HashSet::new();
    for boss in &bosses {
        let label = format!("boss '{}'", boss.name);
        insert_unique(&mut boss_names, &boss.name, path, &label)?;
        insert_unique(&mut monsters, &boss.monster_id, path, &label)?;
        for skill in &boss.skills {
            let label = format!("boss '{}' skill '{}'", boss.name, skill.name);
            insert_unique(&mut skill_names, &skill.name, path, &label)?;
        }
    }
    Ok(BossSkillsSource {
        path: path.to_owned(),
        bosses,
    })
}

fn validate_boss(boss: &BossDirective) -> Result<(), String> {
    non_empty("name", &boss.name)?;
    non_empty("monster_id", &boss.monster_id)?;
    if boss.skills.is_empty() {
        return Err("`skills` is empty".to_owned());
    }
    for skill in &boss.skills {
        skill
            .validate()
            .map_err(|msg| format!("skill '{}': {msg}", skill.name))?;
    }
    Ok(())
}

/// Reads `data-src/poe2/boss_skills.json` directly into the bundle shape.
pub(in crate::extract::monsters) fn load_poe2_boss_skills(
    data_src: &Path,
) -> Result<BTreeMap<String, BossSkillDef>, String> {
    let path = data_src.join("poe2").join("boss_skills.json");
    parse_poe2_boss_skills(&path, read_file(&path)?)
}

/// Parses and validates the `PoE` 2 boss skill file `path`.
pub(in crate::extract::monsters) fn parse_poe2_boss_skills(
    path: &Path,
    value: Value,
) -> Result<BTreeMap<String, BossSkillDef>, String> {
    let raw: serde_json::Map<String, Value> = parse_entry(path, "top level", value)?;
    let mut skills = BTreeMap::new();
    for (name, value) in raw {
        let label = format!("skill '{name}'");
        non_empty("name", &name).map_err(|msg| entry_error(path, &label, &msg))?;
        let skill: BossSkillDef = parse_entry(path, &label, value)?;
        skill
            .validate()
            .map_err(|msg| entry_error(path, &label, &msg))?;
        skills.insert(name, skill);
    }
    Ok(skills)
}

fn positive(field: &str, value: f64) -> Result<(), String> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(format!(
            "`{field}` is {value}, expected a number greater than 0"
        ))
    }
}
