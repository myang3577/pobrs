//! Config inputs and custom modifier blocks for the desktop build view.

use std::collections::BTreeMap;

use pob_app::{ConfigSectionView, ModBrowserEntry, check_custom_mod_lines as check_lines};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ConfigInput};
use serde::Serialize;
use tauri::State;

use super::active_by_id;
use crate::{DesktopState, run_blocking};

/// The legacy config input that holds custom modifier lines.
const CUSTOM_MODS: &str = "customMods";

/// Value type of a config input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfigKind {
    /// A boolean option.
    Bool,
    /// A number option.
    Number,
    /// A text option.
    Text,
}

/// A saved config input of the active config set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConfigView {
    /// Option name.
    pub name: String,
    /// Value type.
    pub kind: ConfigKind,
    /// Value as text.
    pub value: String,
}

/// A custom modifier block of the active config set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CustomModBlockView {
    /// Block title.
    pub title: String,
    /// Whether calculations include this block.
    pub enabled: bool,
    /// Modifier lines separated by newlines.
    pub text: String,
}

fn config_kind(input: &ConfigInput) -> ConfigKind {
    match input {
        ConfigInput::Bool { .. } => ConfigKind::Bool,
        ConfigInput::Number { .. } => ConfigKind::Number,
        ConfigInput::Text { .. } => ConfigKind::Text,
    }
}

fn config_value(input: &ConfigInput) -> String {
    match input {
        ConfigInput::Bool { value, .. } => value.to_string(),
        ConfigInput::Number { value, .. } => value.to_string(),
        ConfigInput::Text { value, .. } => value.clone(),
    }
}

pub(super) fn config_view(doc: &BuildDocument) -> Vec<ConfigView> {
    active_by_id(&doc.config_sets, doc.active_config_set, |set| set.id).map_or_default(|set| {
        set.inputs
            .iter()
            .filter(|input| input.name() != CUSTOM_MODS)
            .map(input_view)
            .collect()
    })
}

/// Numbers that empty fields stand for: the saved ones and, instead of the saved ones of the enemy,
/// `enemy_defaults` of the calculation.
pub(super) fn config_placeholders_view(
    doc: &BuildDocument,
    enemy_defaults: &BTreeMap<String, f64>,
) -> Vec<ConfigView> {
    let saved = active_by_id(&doc.config_sets, doc.active_config_set, |set| set.id);
    let calculated = enemy_defaults.iter().map(|(name, value)| ConfigView {
        name: name.clone(),
        kind: ConfigKind::Number,
        value: value.to_string(),
    });
    saved
        .into_iter()
        .flat_map(|set| &set.placeholders)
        .filter(|input| !enemy_defaults.contains_key(input.name()))
        .map(input_view)
        .chain(calculated)
        .collect()
}

fn input_view(input: &ConfigInput) -> ConfigView {
    ConfigView {
        name: input.name().to_owned(),
        kind: config_kind(input),
        value: config_value(input),
    }
}

pub(super) fn custom_mod_blocks_view(doc: &BuildDocument) -> Vec<CustomModBlockView> {
    let Some(set) = active_by_id(&doc.config_sets, doc.active_config_set, |set| set.id) else {
        return Vec::new();
    };
    let legacy = set.inputs.iter().find_map(|input| match input {
        ConfigInput::Text { name, value } if name == CUSTOM_MODS && !value.is_empty() => {
            Some(value.as_str())
        }
        _ => None,
    });
    let single_empty = matches!(
        set.custom_modifier_blocks.as_slice(),
        [block] if block.text.is_empty()
    );
    let use_legacy = set.custom_modifier_blocks.is_empty() || (single_empty && legacy.is_some());
    if !use_legacy {
        return set
            .custom_modifier_blocks
            .iter()
            .map(|block| CustomModBlockView {
                title: block.title.clone(),
                enabled: block.enabled,
                text: block.text.clone(),
            })
            .collect();
    }
    legacy.map_or_else(Vec::new, |text| {
        vec![CustomModBlockView {
            title: "Default".to_owned(),
            enabled: true,
            text: text.to_owned(),
        }]
    })
}

pub(super) fn active_config_text(doc: &BuildDocument, input_name: &str) -> Option<String> {
    active_by_id(&doc.config_sets, doc.active_config_set, |set| set.id).and_then(|set| {
        set.inputs.iter().find_map(|input| match input {
            ConfigInput::Text { name, value } if name == input_name => Some(value.clone()),
            _ => None,
        })
    })
}

#[tauri::command]
pub(crate) async fn list_config_options(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Vec<ConfigSectionView>, String> {
    run_blocking(state, move |desktop| {
        Ok(desktop.lock()?.list_config_options(game))
    })
    .await
}

#[tauri::command]
pub(crate) async fn list_mod_browser_entries(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Vec<ModBrowserEntry>, String> {
    run_blocking(state, move |desktop| {
        Ok(desktop.lock()?.list_mod_browser_entries(game))
    })
    .await
}

#[tauri::command]
pub(crate) async fn check_custom_mod_lines(
    game: Game,
    lines: Vec<String>,
) -> Result<Vec<bool>, String> {
    tauri::async_runtime::spawn_blocking(move || check_lines(game, &lines))
        .await
        .map_err(|err| format!("background task failed: {err}"))
}
