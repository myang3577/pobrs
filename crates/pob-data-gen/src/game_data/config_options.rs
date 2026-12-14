//! Configuration controls exported from upstream `ConfigOptions.lua`.

mod cache;
mod condition_sources;
mod effects;
mod visibility;

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};

use pob_core::build_xml::{ConfigInput, ConfigSet, Unmodelled};
use serde::{Deserialize, Serialize};

pub use cache::{ConfigCache, ResolvedConfig};
pub use condition_sources::config_condition_sources;
pub use effects::{ConfigAmount, ConfigEffect, ConfigMods, RequiredChoice, config_mods};
pub use visibility::{ConfigSkill, ConfigVisibility};

/// How a build uses the options of the configuration tab.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ConfigUsage {
    /// Ids of the options that the build uses.
    pub visible_options: Vec<String>,
    /// Numbers that apply while the number options of the enemy are empty, by input name.
    pub enemy_defaults: BTreeMap<String, f64>,
    /// Sources outside the option that already grant all conditions of a checkbox, by option ID.
    pub condition_sources: BTreeMap<String, Vec<String>>,
}

/// A section of the configuration tab, in upstream order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigSection {
    /// Section heading.
    pub name: String,
    /// Preferred column, numbered from one.
    pub column: Option<u8>,
    /// Label-only rows with independent visibility rules.
    pub headings: Vec<ConfigHeading>,
    /// Options in display order.
    pub options: Vec<ConfigOption>,
}

/// A label-only configuration row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigHeading {
    /// Position in the upstream list.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Number of options that precede this heading in its section.
    pub before: usize,
    /// Each rule must match at least one of its values.
    pub visibility: Vec<ConfigVisibilityRule>,
    /// The tabs where Show All exposes the heading while the build does not use it.
    pub show_all: ConfigShowAll,
}

/// The tabs where "Show All Configurations" exposes a row that the build does not use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConfigShowAll {
    /// The Configuration and Compare tabs.
    Everywhere,
    /// Only the Configuration tab.
    ConfigurationTab,
    /// No tab.
    Nowhere,
}

impl ConfigShowAll {
    /// Whether Show All exposes the row in the Configuration tab.
    #[must_use]
    pub const fn in_configuration_tab(self) -> bool {
        !matches!(self, Self::Nowhere)
    }

    /// Whether Show All exposes the row in the Compare tab.
    #[must_use]
    pub const fn in_compare_tab(self) -> bool {
        matches!(self, Self::Everywhere)
    }
}

/// An option of the active configuration set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigOption {
    /// Position in the upstream list. Multiple controls can share an input name.
    pub id: String,
    /// XML input name.
    pub name: String,
    /// Display label.
    pub label: String,
    /// Input type.
    pub kind: ConfigOptionKind,
    /// List entries in display order.
    pub choices: Vec<ConfigChoice>,
    /// Explicit upstream input default.
    pub default: Option<ConfigOptionValue>,
    /// Default placeholder when the user has cleared a number field.
    pub placeholder: Option<f64>,
    /// Help text. Life thresholds use tokens resolved from calculation output.
    pub tooltip: Option<String>,
    /// Each rule must match at least one of its values.
    pub visibility: Vec<ConfigVisibilityRule>,
    /// Conditions that can satisfy usage rules when the option is enabled.
    pub implies: Vec<ConfigVisibilityRule>,
    /// Whether to hide an ineligible saved value.
    pub hide_if_invalid: bool,
    /// The tabs where Show All exposes the option while the build does not use it.
    pub show_all: ConfigShowAll,
    /// Whether the option applies the number zero. Otherwise zero stands for the placeholder.
    pub zero_applies: bool,
    /// Whether upstream gives the option an `apply` function. Options without one, such as the
    /// bandit and the pantheon, change the build in other ways.
    pub has_apply: bool,
    /// Modifiers of a checkbox or a number.
    pub effects: Vec<ConfigEffect>,
}

/// Input types of the upstream configuration controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConfigOptionKind {
    /// Boolean checkbox.
    Check,
    /// Nonnegative integer.
    Count,
    /// Signed integer.
    Integer,
    /// Signed integer that applies an explicit zero.
    CountAllowZero,
    /// Nonnegative decimal.
    Float,
    /// One of the listed choices.
    List,
}

/// A choice of a list option.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigChoice {
    /// Display label.
    pub label: String,
    /// Value stored in the XML.
    pub value: ConfigOptionValue,
    /// Help text for this choice.
    pub tooltip: Option<String>,
    /// Modifiers that the choice adds.
    pub effects: Vec<ConfigEffect>,
}

/// Scalar values supported by the upstream XML input format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ConfigOptionValue {
    /// Boolean XML value.
    Bool(bool),
    /// Numeric XML value.
    Number(f64),
    /// String XML value.
    Text(String),
}

/// One upstream `if*` predicate with one or more acceptable values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigVisibilityRule {
    /// Predicate name from upstream.
    pub kind: String,
    /// Accepted names or ids. Skill types use their symbolic names.
    pub values: Vec<String>,
}

impl ConfigOptionValue {
    fn input(&self, name: &str) -> ConfigInput {
        let name = name.to_owned();
        match self {
            Self::Bool(value) => ConfigInput::Bool {
                name,
                value: *value,
            },
            Self::Number(value) => ConfigInput::Number {
                name,
                value: *value,
            },
            Self::Text(value) => ConfigInput::Text {
                name,
                value: value.clone(),
            },
        }
    }
}

/// Options that the `Build` element holds when the config set has no input.
const BUILD_ATTRIBUTES: [&str; 3] = ["bandit", "pantheonMajorGod", "pantheonMinorGod"];

/// Supplies exported input and placeholder defaults to the calculation without changing saved XML.
#[must_use]
pub fn config_with_defaults<'a>(
    set: Option<&'a ConfigSet>,
    sections: &[ConfigSection],
) -> Option<Cow<'a, ConfigSet>> {
    if sections.is_empty() {
        return set.map(Cow::Borrowed);
    }
    let mut effective = set.cloned().unwrap_or_else(|| ConfigSet {
        id: 1,
        title: None,
        inputs: Vec::new(),
        placeholders: Vec::new(),
        custom_modifier_blocks: Vec::new(),
        unmodelled: Unmodelled::default(),
    });
    let saved: HashSet<&str> = set
        .into_iter()
        .flat_map(|set| &set.inputs)
        .map(ConfigInput::name)
        .collect();
    let placeholders: HashSet<&str> = set
        .into_iter()
        .flat_map(|set| &set.placeholders)
        .map(ConfigInput::name)
        .collect();
    for option in sections.iter().flat_map(|section| &section.options) {
        if !saved.contains(option.name.as_str())
            && !BUILD_ATTRIBUTES.contains(&option.name.as_str())
            && let Some(default) = &option.default
        {
            effective.inputs.push(default.input(&option.name));
        }
        if !placeholders.contains(option.name.as_str())
            && let Some(value) = option.placeholder
        {
            effective.placeholders.push(ConfigInput::Number {
                name: option.name.clone(),
                value,
            });
        }
    }
    Some(Cow::Owned(effective))
}
