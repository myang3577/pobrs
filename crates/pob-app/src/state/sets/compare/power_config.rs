//! The config rows of the compare power report (`CompareTab.lua`, "Config Options").

use std::collections::HashSet;

use pob_core::build_xml::{BuildDocument, ConfigInput};
use pob_data_gen::game_data::{ConfigOption, ConfigOptionValue, ConfigSection};

use super::power_rows::{config_value_text, normalized};

/// A config value of the compared build that the active build can take.
#[derive(Debug, Clone)]
pub(super) struct ConfigChange {
    /// Label with the two values, as upstream shows it.
    pub(super) name: String,
    /// Input name of the option.
    pub(super) input_name: String,
    /// Value of the compared build. `None` removes the input of the active build.
    pub(super) input: Option<ConfigInput>,
}

/// The inputs of the active config set of `doc`.
fn active_inputs(doc: &BuildDocument) -> Vec<ConfigInput> {
    doc.config_sets
        .iter()
        .find(|set| set.id == doc.active_config_set)
        .or_else(|| doc.config_sets.first())
        .map_or_else(Vec::new, |set| set.inputs.clone())
}

/// The value of `option` in `inputs`, else its default, as upstream's `configTab.input` holds it.
fn value_or_default(option: &ConfigOption, inputs: &[ConfigInput]) -> Option<ConfigInput> {
    let saved = inputs.iter().find(|input| input.name() == option.name);
    if let Some(saved) = saved {
        return Some(saved.clone());
    }
    let name = option.name.clone();
    Some(match option.default.clone()? {
        ConfigOptionValue::Bool(value) => ConfigInput::Bool { name, value },
        ConfigOptionValue::Number(value) => ConfigInput::Number { name, value },
        ConfigOptionValue::Text(value) => ConfigInput::Text { name, value },
    })
}

/// The options with an upstream `apply` whose values differ between the two builds. Upstream
/// leaves out the options without `apply`, such as the bandit and the pantheon.
pub(super) fn config_changes(
    sections: &[ConfigSection],
    primary: &BuildDocument,
    compared: &BuildDocument,
) -> Vec<ConfigChange> {
    let (own, other) = (active_inputs(primary), active_inputs(compared));
    let mut seen = HashSet::new();
    let options = sections.iter().flat_map(|section| section.options.iter());
    let mut changes = Vec::new();
    for option in options.filter(|option| option.has_apply) {
        if !seen.insert(option.name.as_str()) {
            continue;
        }
        let mine = value_or_default(option, &own);
        let theirs = value_or_default(option, &other);
        if normalized(option, mine.as_ref()) == normalized(option, theirs.as_ref()) {
            continue;
        }
        let label = option.label.trim_end_matches(':');
        let from = config_value_text(option, mine.as_ref());
        let to = config_value_text(option, theirs.as_ref());
        changes.push(ConfigChange {
            name: format!("{label}  ({from} -> {to})"),
            input_name: option.name.clone(),
            input: theirs,
        });
    }
    changes
}
