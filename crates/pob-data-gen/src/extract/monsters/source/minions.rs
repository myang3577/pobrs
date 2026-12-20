//! `data-src/<game>/minions/{minions,spectres}.json`: minion and spectre directives.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::Deserialize;
use serde_json::Value;

use super::strict::{entry_error, insert_unique, parse_entry, read_file};
use crate::constants::StatModTemplate;
use crate::game_data::MinionDef;

/// One `#monster` / `#spectre` directive entry from
/// `data-src/<game>/minions/{minions,spectres}.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::extract::monsters) struct MinionDirective {
    /// Output key in `minions`. Defaults to `variety_id`.
    #[serde(default)]
    pub(in crate::extract::monsters) id: Option<String>,
    /// `MonsterVarieties.Id` to read from the game install.
    pub(in crate::extract::monsters) variety_id: String,
    /// Optional limit stat name (`#limit`).
    #[serde(default)]
    pub(in crate::extract::monsters) limit: Option<String>,
    /// True for minions that fight for the enemy (`#hostile true`).
    #[serde(default)]
    pub(in crate::extract::monsters) hostile: bool,
    /// True when tagged with `#flags recommendedSpectre`.
    #[serde(default)]
    pub(in crate::extract::monsters) recommended_spectre: bool,
    /// True when tagged with `#flags recommendedBeast`.
    #[serde(default)]
    pub(in crate::extract::monsters) recommended_beast: bool,
    /// Extra granted effect IDs appended to `skill_list` (`#skill` or trailing `#monster` args).
    #[serde(default)]
    pub(in crate::extract::monsters) extra_skills: Vec<String>,
    /// Extra modifiers appended to `mod_list` (`#mod`).
    #[serde(default)]
    pub(in crate::extract::monsters) extra_mods: Vec<StatModTemplate>,
}

impl MinionDirective {
    /// Output key in the `minions` map.
    pub(in crate::extract::monsters) fn output_id(&self) -> &str {
        self.id.as_deref().unwrap_or(&self.variety_id)
    }

    fn validate(&self, kind: MinionFileKind) -> Result<(), String> {
        non_empty("variety_id", &self.variety_id)?;
        if let Some(id) = &self.id {
            non_empty("id", id)?;
        }
        if let Some(limit) = &self.limit {
            non_empty("limit", limit)?;
        }
        validate_skill_names("extra_skills", &self.extra_skills)?;
        match kind {
            MinionFileKind::Minions if self.recommended_spectre || self.recommended_beast => Err(
                "`recommended_spectre` and `recommended_beast` apply only to spectres.json"
                    .to_owned(),
            ),
            MinionFileKind::Spectres if self.limit.is_some() => {
                Err("`limit` is not allowed: every spectre uses ActiveSpectreLimit".to_owned())
            }
            _ => Ok(()),
        }
    }
}

/// Contents of `data-src/<game>/minions/minions.json` or `spectres.json`.
#[derive(Debug, Clone)]
pub(in crate::extract::monsters) struct MinionSourceFile {
    /// Path of the file, for errors.
    pub(in crate::extract::monsters) path: PathBuf,
    /// Hand-written directives that read from the game install.
    pub(in crate::extract::monsters) entries: Vec<MinionDirective>,
    /// Synthetic minions defined without a `MonsterVarieties` row (for example `GuardianRelicAll`).
    pub(in crate::extract::monsters) custom: BTreeMap<String, MinionDef>,
}

impl MinionSourceFile {
    /// Formats an error of the entry with output key `id`.
    pub(in crate::extract::monsters) fn entry_error(&self, id: &str, message: &str) -> String {
        entry_error(&self.path, &format!("entry '{id}'"), &message)
    }
}

/// Combined minion and spectre directive sources for one game.
#[derive(Debug, Clone)]
pub(in crate::extract::monsters) struct MinionSources {
    pub(in crate::extract::monsters) minions: MinionSourceFile,
    pub(in crate::extract::monsters) spectres: MinionSourceFile,
}

/// The file that a [`MinionSourceFile`] comes from. Some fields apply to one file only.
#[derive(Debug, Clone, Copy)]
pub(in crate::extract::monsters) enum MinionFileKind {
    Minions,
    Spectres,
}

/// Reads `data-src/<game>/minions/{minions,spectres}.json`.
pub(in crate::extract::monsters) fn load_minion_sources(
    data_src: &Path,
    game: Game,
) -> Result<MinionSources, String> {
    let dir = data_src.join(game.as_str()).join("minions");
    let load = |name: &str, kind| {
        let path = dir.join(name);
        parse_minion_file(&path, read_file(&path)?, kind)
    };
    Ok(MinionSources {
        minions: load("minions.json", MinionFileKind::Minions)?,
        spectres: load("spectres.json", MinionFileKind::Spectres)?,
    })
}

/// Parses and validates the minion source file `path`.
pub(in crate::extract::monsters) fn parse_minion_file(
    path: &Path,
    value: Value,
    kind: MinionFileKind,
) -> Result<MinionSourceFile, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct RawFile {
        entries: Vec<Value>,
        #[serde(default)]
        custom: serde_json::Map<String, Value>,
    }
    let raw: RawFile = parse_entry(path, "top level", value)?;

    let mut custom = BTreeMap::new();
    for (id, value) in raw.custom {
        let entry = format!("custom '{id}'");
        let def: MinionDef = parse_entry(path, &entry, value)?;
        validate_custom(&def, kind).map_err(|msg| entry_error(path, &entry, &msg))?;
        custom.insert(id, def);
    }
    let mut entries = Vec::with_capacity(raw.entries.len());
    for (index, value) in raw.entries.into_iter().enumerate() {
        let entry = entry_label(index, &value);
        let directive: MinionDirective = parse_entry(path, &entry, value)?;
        directive
            .validate(kind)
            .map_err(|msg| entry_error(path, &entry, &msg))?;
        entries.push(directive);
    }

    let mut seen = HashSet::new();
    for id in custom.keys() {
        insert_unique(&mut seen, id, path, &format!("custom '{id}'"))?;
    }
    for (index, directive) in entries.iter().enumerate() {
        let id = directive.output_id();
        insert_unique(&mut seen, id, path, &format!("entries[{index}]"))?;
    }
    Ok(MinionSourceFile {
        path: path.to_owned(),
        entries,
        custom,
    })
}

fn entry_label(index: usize, value: &Value) -> String {
    let id = ["id", "variety_id"]
        .into_iter()
        .find_map(|key| value.get(key).and_then(Value::as_str));
    match id {
        Some(id) => format!("entries[{index}] '{id}'"),
        None => format!("entries[{index}]"),
    }
}

fn validate_custom(def: &MinionDef, kind: MinionFileKind) -> Result<(), String> {
    non_empty("name", &def.name)?;
    validate_skill_names("skill_list", &def.skill_list)?;
    if matches!(kind, MinionFileKind::Spectres) && def.limit.is_some() {
        return Err("`limit` is not allowed: every spectre uses ActiveSpectreLimit".to_owned());
    }
    Ok(())
}

fn validate_skill_names(field: &str, names: &[String]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for name in names {
        non_empty(field, name)?;
        if !seen.insert(name.as_str()) {
            return Err(format!("`{field}` lists '{name}' twice"));
        }
    }
    Ok(())
}

pub(super) fn non_empty(field: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        Err(format!("`{field}` is empty"))
    } else {
        Ok(())
    }
}
