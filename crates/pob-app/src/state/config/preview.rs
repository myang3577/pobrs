//! The stat change of toggling a configuration checkbox, without a change to the build.

use pob_core::build_xml::ConfigInput;
use pob_data_gen::game_data::ConfigOptionKind;

use super::{AppState, write_input};
use crate::evaluate::stat_deltas;
use crate::{AppError, StatDelta, evaluate_build};

impl AppState {
    /// Calculates the stat change of setting the checkbox with the ID `id` to `value`, as the
    /// tooltip of upstream shows it.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the option is not a
    /// checkbox, or the calculation fails.
    pub fn preview_config_check(&self, id: &str, value: bool) -> Result<Vec<StatDelta>, AppError> {
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let option = bundle
            .data
            .config_options
            .iter()
            .flat_map(|section| &section.options)
            .find(|option| option.id == id && option.kind == ConfigOptionKind::Check)
            .ok_or_else(|| AppError::InvalidInput(format!("no config checkbox '{id}'")))?;
        let mut candidate = doc.clone();
        let name = option.name.clone();
        write_input(&mut candidate, ConfigInput::Bool { name, value });
        let before = self.evaluate_cached_output(doc, bundle)?;
        let after = evaluate_build(&candidate, bundle)?;
        Ok(stat_deltas(&bundle.display, &before, &after))
    }
}
