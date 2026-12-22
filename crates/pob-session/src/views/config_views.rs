//! Config inputs and custom modifier blocks for the desktop build view.

use crate::SessionError;

use std::collections::BTreeMap;

use pob_build::{ConfigSectionView, ModBrowserEntry};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ConfigInput};

use super::active_by_id;
use crate::BuildSession;

/// The config input named `customMods` stores custom modifier lines in build XML.
const CUSTOM_MODS: &str = "customMods";

/// Value type of a config input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigKind {
    /// A boolean option.
    Bool,
    /// A number option.
    Number,
    /// A text option.
    Text,
}

/// A saved config input of the active config set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigView {
    /// Option name.
    pub name: String,
    /// Value type.
    pub kind: ConfigKind,
    /// Value as text.
    pub value: String,
}

/// A custom modifier block of the active config set.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    let custom_mod_input = set.inputs.iter().find_map(|input| match input {
        ConfigInput::Text { name, value } if name == CUSTOM_MODS && !value.is_empty() => {
            Some(value.as_str())
        }
        _ => None,
    });
    let single_empty = matches!(
        set.custom_modifier_blocks.as_slice(),
        [block] if block.text.is_empty()
    );
    let use_custom_mod_input =
        set.custom_modifier_blocks.is_empty() || (single_empty && custom_mod_input.is_some());
    if !use_custom_mod_input {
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
    custom_mod_input.map_or_else(Vec::new, |text| {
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

impl BuildSession {
    /// Lists the configuration sections and options for a game.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_config_options(&self, game: Game) -> Result<Vec<ConfigSectionView>, SessionError> {
        Ok(self.lock()?.list_config_options(game))
    }

    /// Lists the modifiers available in the configuration mod browser.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_mod_browser_entries(
        &self,
        game: Game,
    ) -> Result<Vec<ModBrowserEntry>, SessionError> {
        Ok(self.lock()?.list_mod_browser_entries(game))
    }

    /// Checks whether each custom modifier line parses for `game` using the loaded game data.
    /// Returns `None` while the game data for `game` is not loaded yet.
    ///
    /// # Errors
    ///
    /// Returns an error if the session lock cannot be acquired.
    pub fn check_custom_mod_lines(
        &self,
        game: Game,
        lines: &[String],
    ) -> Result<Option<Vec<bool>>, SessionError> {
        let parser = self
            .lock()?
            .game_data(game)
            .map(|game_data| game_data.mod_parser.clone());
        Ok(parser.map(|parser| pob_build::check_custom_mod_lines(&parser, lines)))
    }
}
