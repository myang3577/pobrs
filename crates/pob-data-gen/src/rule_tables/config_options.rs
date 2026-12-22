//! The options of the configuration tab (`data-src/<game>/config_options/`), from upstream
//! `Modules/ConfigOptions.lua`. Each option keeps the effects of its `apply` function as data:
//! the modifiers that it adds, and for a number the line that gives their value.
//!
//! A section file lists its rows in upstream order, as upstream does: a row with a `name` is an
//! option, and a row without one is a heading. The builder gives each row its upstream position
//! (`id`) and each heading the number of options above it (`before`). For a row with
//! `include_transfigured`, it replaces the base gem names of the `ifSkill` rule with the names of
//! all gems that share their game id, from the `gems` of the bundle. For a row with
//! `pantheon_gods`, it adds the choices of the pantheon gods (`data-src/README.md`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::read_json;
use crate::extract::sanitise_text;
use crate::game_data::{ConfigSection, GemDef, PantheonDef};

/// The keys of a heading row. The other keys belong to options.
const HEADING_KEYS: [&str; 3] = ["label", "show_all", "visibility"];

/// The section files in upstream order: one `<position>_<name>.json` file for each section.
fn section_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries =
        fs::read_dir(dir).map_err(|err| format!("failed to read {}: {err}", dir.display()))?;
    let mut files = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|err| format!("failed to read {}: {err}", dir.display()))?
            .path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// The gem names of upstream `data.gemForBaseName`, in lower case, with the game id that
/// `calcLib.getGameIdFromGemName(name, true)` gives them.
struct GemGameIds(BTreeMap<String, String>);

impl GemGameIds {
    fn new(gems: &[GemDef]) -> Self {
        let mut by_effect = HashMap::new();
        for gem in gems {
            by_effect
                .entry(gem.granted_effect_id.as_str())
                .or_insert(gem);
        }
        let mut ids = BTreeMap::new();
        for gem in gems {
            // A Vaal gem has the game id of the gem of its second skill.
            let base = gem
                .secondary_granted_effect_id
                .as_deref()
                .filter(|_| gem.tags.iter().any(|tag| tag == "vaal"))
                .and_then(|id| by_effect.get(id))
                .map_or(gem, |base| *base);
            let mut name = gem.name.clone();
            if gem.is_support && gem.granted_effect_id != "SupportBarrage" {
                name.push_str(" Support");
            }
            // Upstream keys the sanitised name and the display name (`baseTypeName`). No gem name
            // has a character that the sanitisers of the two games replace differently.
            for key in [sanitise_text(&name), name] {
                ids.insert(key.to_lowercase(), base.game_id.clone());
            }
        }
        Self(ids)
    }

    /// The sorted names of the gems that share the game id of one of `names`.
    fn variants(&self, names: &[Value]) -> Result<Vec<Value>, String> {
        let mut wanted = HashSet::new();
        for name in names {
            let name = name
                .as_str()
                .ok_or_else(|| format!("{name} is not a gem name"))?;
            wanted.extend(self.0.get(&name.to_lowercase()));
        }
        Ok(self
            .0
            .iter()
            .filter(|(_, id)| wanted.contains(id))
            .map(|(name, _)| Value::from(name.as_str()))
            .collect())
    }
}

/// Puts the transfigured gems into the `ifSkill` rule of `row`. Upstream applies
/// `includeTransfigured` only to `ifSkill`.
fn include_transfigured(row: &mut Map<String, Value>, gems: &GemGameIds) -> Result<(), String> {
    let Some(rules) = row.get_mut("visibility").and_then(Value::as_array_mut) else {
        return Ok(());
    };
    for rule in rules {
        if rule.get("kind").and_then(Value::as_str) == Some("ifSkill")
            && let Some(values) = rule.get_mut("values").and_then(Value::as_array_mut)
        {
            *values = gems.variants(values)?;
        }
    }
    Ok(())
}

/// Adds a choice for each pantheon god of `kind` to `row`. The label is the name of the soul of
/// the god, and the tooltip gives each soul with its lines.
fn add_pantheon_choices(
    row: &mut Map<String, Value>,
    kind: &str,
    pantheons: &[PantheonDef],
) -> Result<(), String> {
    let major = match kind {
        "major" => true,
        "minor" => false,
        other => return Err(format!("pantheon_gods is {other}, not major or minor")),
    };
    let Some(Value::Array(choices)) = row.get_mut("choices") else {
        return Err("a pantheon_gods row has no choices list".to_owned());
    };
    let count = choices.len();
    for god in pantheons.iter().filter(|god| god.major == major) {
        let tooltip: Vec<String> = god
            .souls
            .iter()
            .map(|soul| format!("{}\n{}\n", soul.name, soul.lines.join("\n")))
            .collect();
        choices.push(serde_json::json!({
            "label": god.name(),
            "value": god.id,
            "tooltip": tooltip.join("\n"),
            "effects": [],
        }));
    }
    if choices.len() == count {
        return Err(format!("no {kind} pantheon god"));
    }
    Ok(())
}

/// Builds a section of the output from a section file. `position` is the upstream position of
/// the row before the section; upstream counts the section row and every row of the section.
fn build_section(
    mut section: Map<String, Value>,
    position: &mut usize,
    (gems, pantheons): (&GemGameIds, &[PantheonDef]),
) -> Result<Value, String> {
    *position += 1;
    let Some(Value::Array(rows)) = section.remove("options") else {
        return Err("the section has no options list".to_owned());
    };
    let mut options = Vec::new();
    let mut headings = Vec::new();
    for row in rows {
        let Value::Object(mut row) = row else {
            return Err(format!("{row} is not an object"));
        };
        *position += 1;
        match row.remove("include_transfigured") {
            None => {}
            Some(Value::Bool(true)) => include_transfigured(&mut row, gems)?,
            Some(value) => return Err(format!("include_transfigured is {value}, not true")),
        }
        match row.remove("pantheon_gods") {
            None => {}
            Some(Value::String(kind)) => add_pantheon_choices(&mut row, &kind, pantheons)?,
            Some(value) => return Err(format!("pantheon_gods is {value}, not text")),
        }
        let is_option = row.contains_key("name");
        if !is_option
            && let Some(key) = row.keys().find(|key| !HEADING_KEYS.contains(&key.as_str()))
        {
            let label = row.get("label").unwrap_or(&Value::Null);
            return Err(format!("the heading {label} has no name but {key}"));
        }
        row.insert("id".to_owned(), Value::from(position.to_string()));
        if is_option {
            options.push(Value::Object(row));
        } else {
            row.insert("before".to_owned(), Value::from(options.len()));
            headings.push(Value::Object(row));
        }
    }
    section.insert("options".to_owned(), Value::Array(options));
    section.insert("headings".to_owned(), Value::Array(headings));
    Ok(Value::Object(section))
}

/// The sections of the configuration tab, after a check that the app can read them. `gems` are
/// the gems of the bundle, and `pantheons` the pantheon gods of the game.
pub(super) fn read(
    game_dir: &Path,
    gems: &[GemDef],
    pantheons: &[PantheonDef],
) -> Result<Vec<Value>, String> {
    let dir = game_dir.join("config_options");
    let gems = GemGameIds::new(gems);
    let mut position = 0;
    let mut sections = Vec::new();
    for path in section_files(&dir)? {
        let section = build_section(read_json(&path)?, &mut position, (&gems, pantheons))
            .map_err(|err| format!("invalid {}: {err}", path.display()))?;
        sections.push(section);
    }
    if sections.is_empty() {
        return Err(format!("{} has no configuration section", dir.display()));
    }
    serde_json::from_value::<Vec<ConfigSection>>(Value::Array(sections.clone()))
        .map_err(|err| format!("invalid configuration options in {}: {err}", dir.display()))?;
    Ok(sections)
}
