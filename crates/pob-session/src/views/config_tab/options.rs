//! The values of the config options in the build, and the edits that a control makes.

use std::collections::BTreeMap;

use pob_build::{ConfigChoiceView, ConfigOptionView, ConfigSectionView};
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};

use crate::edit::config::ConfigValue;
use crate::{BuildSession, BuildView, SessionError};

/// The option of the boss skill presets. A selected preset locks the enemy damage type.
const BOSS_PRESET: &str = "presetBossSkills";
/// The preset value that selects no boss skill.
const NO_PRESET: &str = "None";

/// The value of a config option in the build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionValue {
    /// The saved value. `None` when the default applies.
    pub saved: Option<String>,
    /// The value that the control shows.
    pub shown: String,
    /// The number that an empty field stands for.
    pub placeholder: String,
    /// Whether the value is not the default.
    pub changed: bool,
}

/// An option of a section with its value in the build.
#[derive(Debug, Clone, PartialEq)]
pub struct OptionRow<'a> {
    /// The option.
    pub option: &'a ConfigOptionView,
    /// Its value in the build.
    pub value: OptionValue,
}

/// An option that the build keeps outside the config set (`PoE` 1 bandit and pantheon gods).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterChoice {
    /// The bandit quest reward.
    Bandit,
    /// The major pantheon god.
    PantheonMajor,
    /// The minor pantheon god.
    PantheonMinor,
}

impl CharacterChoice {
    /// The character choice of the option named `name`, if it is one.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        match name {
            "bandit" => Some(Self::Bandit),
            "pantheonMajorGod" => Some(Self::PantheonMajor),
            "pantheonMinorGod" => Some(Self::PantheonMinor),
            _ => None,
        }
    }

    /// The saved value of the choice in `build`, shown with the label of its entry in the list of
    /// the option in `sections`, or as is when the list has no such entry. `None` when the build
    /// saves no value.
    #[must_use]
    pub fn saved_label(self, sections: &[ConfigSectionView], build: &BuildView) -> Option<String> {
        let saved = self.saved(build).map(str::trim).filter(|v| !v.is_empty())?;
        let label = sections
            .iter()
            .flat_map(|section| &section.options)
            .find(|option| option.name == self.name())
            .and_then(|option| {
                option
                    .choices
                    .iter()
                    .find(|choice| value_text(&choice.value) == saved)
            })
            .map_or(saved, |choice| choice.label.as_str());
        Some(label.to_owned())
    }

    fn saved(self, build: &BuildView) -> Option<&str> {
        match self {
            Self::Bandit => build.bandit.as_deref(),
            Self::PantheonMajor => build.pantheon_major.as_deref(),
            Self::PantheonMinor => build.pantheon_minor.as_deref(),
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Bandit => "bandit",
            Self::PantheonMajor => "pantheonMajorGod",
            Self::PantheonMinor => "pantheonMinorGod",
        }
    }
}

/// The value as text, as the build saves it: `true`, `false`, a number without a zero fraction,
/// or the text.
#[must_use]
pub fn value_text(value: &ConfigOptionValue) -> String {
    match value {
        ConfigOptionValue::Bool(value) => value.to_string(),
        ConfigOptionValue::Number(value) => number_text(*value),
        ConfigOptionValue::Text(value) => value.clone(),
    }
}

fn number_text(value: f64) -> String {
    // Adding zero turns -0 into 0.
    (value + 0.).to_string()
}

/// The default of an option as text. A number or a list without a default is blank.
#[must_use]
pub fn default_text(option: &ConfigOptionView) -> String {
    match (&option.default, option.kind) {
        (Some(value), _) => value_text(value),
        (None, ConfigOptionKind::Check) => false.to_string(),
        (None, _) => String::new(),
    }
}

fn normalize_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

const fn is_number(option: &ConfigOptionView) -> bool {
    !matches!(
        option.kind,
        ConfigOptionKind::Check | ConfigOptionKind::List
    )
}

/// The saved text in the form of the option. XML turns the line breaks of a choice into spaces, and
/// older builds save a number as a boolean.
fn normalize_saved(option: &ConfigOptionView, saved: &str) -> String {
    if option.kind == ConfigOptionKind::List {
        let text = normalize_spaces(saved);
        return option
            .choices
            .iter()
            .map(|choice| value_text(&choice.value))
            .find(|value| normalize_spaces(value) == text)
            .unwrap_or_else(|| saved.to_owned());
    }
    if option.kind != ConfigOptionKind::Check && matches!(saved, "true" | "false") {
        return if saved == "true" { "1" } else { "0" }.to_owned();
    }
    saved.to_owned()
}

fn option_value(
    option: &ConfigOptionView,
    saved: Option<&str>,
    placeholder: String,
) -> OptionValue {
    let fallback = default_text(option);
    let saved = saved.filter(|saved| !(saved.is_empty() && option.kind == ConfigOptionKind::List));
    let Some(saved) = saved else {
        return OptionValue {
            saved: None,
            shown: fallback,
            placeholder,
            changed: false,
        };
    };
    let shown = normalize_saved(option, saved);
    let unchanged = if is_number(option) && fallback.is_empty() {
        if placeholder.is_empty() {
            "0".to_owned()
        } else {
            placeholder.clone()
        }
    } else {
        fallback
    };
    OptionValue {
        changed: shown != unchanged,
        saved: Some(shown.clone()),
        shown,
        placeholder,
    }
}

/// The saved values by option name, with the character choices of the build.
fn saved_values(build: &BuildView) -> BTreeMap<&str, &str> {
    let mut values: BTreeMap<&str, &str> = build
        .config
        .iter()
        .map(|input| (input.name.as_str(), input.value.as_str()))
        .collect();
    for choice in [
        CharacterChoice::Bandit,
        CharacterChoice::PantheonMajor,
        CharacterChoice::PantheonMinor,
    ] {
        if let Some(value) = choice.saved(build) {
            values.insert(choice.name(), value);
        }
    }
    values
}

/// The rows of the options of a section, with their values in the build.
#[must_use]
pub fn option_rows<'a>(section: &'a ConfigSectionView, build: &BuildView) -> Vec<OptionRow<'a>> {
    let saved = saved_values(build);
    let hints: BTreeMap<&str, &str> = build
        .config_placeholders
        .iter()
        .map(|input| (input.name.as_str(), input.value.as_str()))
        .collect();
    section
        .options
        .iter()
        .map(|option| {
            let placeholder = hints.get(option.name.as_str()).map_or_else(
                || option.placeholder.map_or_else(String::new, number_text),
                |hint| (*hint).to_owned(),
            );
            let value = option_value(
                option,
                saved.get(option.name.as_str()).copied(),
                placeholder,
            );
            OptionRow { option, value }
        })
        .collect()
}

/// The selected boss skill preset. Upstream locks the enemy damage type while one is selected.
#[must_use]
pub fn selected_boss_preset<'a>(
    sections: &'a [ConfigSectionView],
    build: &BuildView,
) -> Option<&'a ConfigChoiceView> {
    let value = build
        .config
        .iter()
        .find(|input| input.name == BOSS_PRESET)
        .map(|input| input.value.as_str())
        .filter(|value| *value != NO_PRESET)?;
    sections
        .iter()
        .flat_map(|section| &section.options)
        .find(|option| option.name == BOSS_PRESET)?
        .choices
        .iter()
        .find(|choice| value_text(&choice.value) == value)
}

/// The entry of a list without a default that applies no choice.
pub const NOT_SET: &str = "Not set";

fn plain_choice(label: &str, value: &str) -> ConfigChoiceView {
    ConfigChoiceView {
        label: label.to_owned(),
        value: ConfigOptionValue::Text(value.to_owned()),
        // An empty help hides the help of the option while the pointer is on the entry.
        tooltip: Some(String::new()),
        boss_damage_type: None,
    }
}

/// An entry of the drop-down list of an option.
pub type ListChoice = ConfigChoiceView;

/// The entries of a list. A list without a default has an entry that applies no choice, and a
/// shown value that is not a choice gets its own entry.
#[must_use]
pub fn list_choices(option: &ConfigOptionView, shown: &str) -> Vec<ListChoice> {
    let mut choices = Vec::with_capacity(option.choices.len() + 2);
    if option.default.is_none() {
        choices.push(plain_choice(NOT_SET, ""));
    }
    choices.extend(option.choices.iter().cloned());
    if !choices
        .iter()
        .any(|choice| value_text(&choice.value) == shown)
    {
        choices.push(plain_choice(shown, shown));
    }
    choices
}

/// An edit of the build that a control of an option makes.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigEdit {
    /// Sets the value of a config input.
    Set {
        /// Name of the input.
        name: String,
        /// New value.
        value: ConfigValue,
    },
    /// Removes a config input, so that the default applies.
    Remove {
        /// Name of the input.
        name: String,
    },
    /// Sets a character choice of the build.
    Character {
        /// The choice.
        choice: CharacterChoice,
        /// Its new value.
        value: String,
    },
}

fn config_value(value: &ConfigOptionValue) -> ConfigValue {
    match value {
        ConfigOptionValue::Bool(value) => ConfigValue::Bool { value: *value },
        ConfigOptionValue::Number(value) => ConfigValue::Number { value: *value },
        ConfigOptionValue::Text(value) => ConfigValue::Text {
            value: value.clone(),
        },
    }
}

/// The edit that sets `value` for `row`, or clears it for `None`. `None` when there is nothing to
/// do: a clear of an option without a saved value. A value equal to the default clears the input.
#[must_use]
pub fn config_edit(row: &OptionRow<'_>, value: Option<&ConfigOptionValue>) -> Option<ConfigEdit> {
    let option = row.option;
    let clear = || {
        row.value.saved.as_ref().map(|_| ConfigEdit::Remove {
            name: option.name.clone(),
        })
    };
    let Some(value) = value else {
        return clear();
    };
    if let Some(choice) = CharacterChoice::of(&option.name) {
        return Some(ConfigEdit::Character {
            choice,
            value: value_text(value),
        });
    }
    if value_text(value) == default_text(option) {
        return clear();
    }
    Some(ConfigEdit::Set {
        name: option.name.clone(),
        value: config_value(value),
    })
}

impl BuildSession {
    /// Applies an edit of a config option to the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn apply_config_edit(&self, edit: ConfigEdit) -> Result<BuildView, SessionError> {
        match edit {
            ConfigEdit::Set { name, value } => self.set_config_input(name, value),
            ConfigEdit::Remove { name } => self.remove_config_input(&name),
            ConfigEdit::Character { choice, value } => {
                let value = Some(value.as_str());
                match choice {
                    CharacterChoice::Bandit => self.set_character_choices(value, None, None),
                    CharacterChoice::PantheonMajor => self.set_character_choices(None, value, None),
                    CharacterChoice::PantheonMinor => self.set_character_choices(None, None, value),
                }
            }
        }
    }
}
