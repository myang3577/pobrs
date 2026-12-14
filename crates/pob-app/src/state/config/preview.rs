//! The stat change of setting a configuration checkbox or list entry, without a change to the
//! build.

use pob_core::build_xml::ConfigInput;
use pob_data_gen::game_data::{ConfigOption, ConfigOptionKind, ConfigOptionValue};

use super::{AppState, write_input};
use crate::evaluate::stat_deltas;
use crate::{AppError, StatDelta, evaluate_build};

/// The input that sets `option` to `value`. Upstream previews only checkboxes and lists, as the
/// value of a number field applies while the user types.
fn preview_input(option: &ConfigOption, value: ConfigOptionValue) -> Result<ConfigInput, AppError> {
    let name = option.name.clone();
    match (option.kind, value) {
        (ConfigOptionKind::Check | ConfigOptionKind::List, ConfigOptionValue::Bool(value)) => {
            Ok(ConfigInput::Bool { name, value })
        }
        (ConfigOptionKind::List, ConfigOptionValue::Number(value)) => {
            Ok(ConfigInput::Number { name, value })
        }
        (ConfigOptionKind::List, ConfigOptionValue::Text(value)) => {
            Ok(ConfigInput::Text { name, value })
        }
        _ => Err(AppError::InvalidInput(format!(
            "no preview of this value for config option '{}'",
            option.id
        ))),
    }
}

impl AppState {
    /// Calculates the stat change of setting the checkbox or list with the ID `id` to `value`, as
    /// the tooltip of upstream shows it.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the option is not a
    /// checkbox or a list, `value` does not suit the option, or the calculation fails.
    pub fn preview_config_value(
        &self,
        id: &str,
        value: ConfigOptionValue,
    ) -> Result<Vec<StatDelta>, AppError> {
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let option = bundle
            .data
            .config_options
            .iter()
            .flat_map(|section| &section.options)
            .find(|option| option.id == id)
            .ok_or_else(|| AppError::InvalidInput(format!("no config option '{id}'")))?;
        let mut candidate = doc.clone();
        write_input(&mut candidate, preview_input(option, value)?);
        let before = self.evaluate_cached_output(doc, bundle)?;
        let after = evaluate_build(&candidate, bundle)?;
        Ok(stat_deltas(&bundle.display, &before, &after))
    }
}
