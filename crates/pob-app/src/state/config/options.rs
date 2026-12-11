//! Config options of a game, for the controls of the Config tab.

use pob_core::Game;
use pob_data_gen::game_data::{
    ConfigChoice, ConfigOption, ConfigOptionKind, ConfigOptionValue, ConfigSection,
};
use serde::Serialize;

use crate::AppState;

/// A section of the Config tab, in upstream order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConfigSectionView {
    /// Section heading.
    pub name: String,
    /// Options in display order.
    pub options: Vec<ConfigOptionView>,
}

/// A control of the Config tab.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConfigOptionView {
    /// Id of the option. Several options can have the same name.
    pub id: String,
    /// Name of the config input.
    pub name: String,
    /// Display label.
    pub label: String,
    /// Heading above the option, for example the name of its skill.
    pub heading: Option<String>,
    /// Control type.
    pub kind: ConfigOptionKind,
    /// Entries of a list.
    pub choices: Vec<ConfigChoiceView>,
    /// Value without an input.
    pub default: Option<ConfigOptionValue>,
    /// Number that an empty field stands for.
    pub placeholder: Option<f64>,
    /// Help text.
    pub tooltip: Option<String>,
    /// Whether the option stays hidden when the build does not use it.
    pub hide_if_invalid: bool,
}

/// An entry of a list control.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConfigChoiceView {
    /// Display label.
    pub label: String,
    /// Value of the config input.
    pub value: ConfigOptionValue,
    /// Help text.
    pub tooltip: Option<String>,
}

impl From<&ConfigSection> for ConfigSectionView {
    fn from(section: &ConfigSection) -> Self {
        Self {
            name: section.name.clone(),
            options: section.options.iter().map(Into::into).collect(),
        }
    }
}

impl From<&ConfigOption> for ConfigOptionView {
    fn from(option: &ConfigOption) -> Self {
        Self {
            id: option.id.clone(),
            name: option.name.clone(),
            label: option.label.clone(),
            heading: option.heading.clone(),
            kind: option.kind,
            choices: option.choices.iter().map(Into::into).collect(),
            default: option.default.clone(),
            placeholder: option.placeholder,
            tooltip: option.tooltip.clone(),
            hide_if_invalid: option.hide_if_invalid,
        }
    }
}

impl From<&ConfigChoice> for ConfigChoiceView {
    fn from(choice: &ConfigChoice) -> Self {
        Self {
            label: choice.label.clone(),
            value: choice.value.clone(),
            tooltip: choice.tooltip.clone(),
        }
    }
}

impl AppState {
    /// Lists the config options of a game. The list is empty when no data of the game is loaded.
    #[must_use]
    pub fn list_config_options(&self, game: Game) -> Vec<ConfigSectionView> {
        self.bundle(game).map_or_default(|bundle| {
            let sections = bundle.data.config_options.iter();
            sections.map(Into::into).collect()
        })
    }
}
