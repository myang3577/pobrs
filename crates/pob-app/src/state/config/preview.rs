//! The stat change of setting a configuration checkbox or list entry, or of toggling a custom
//! modifier block, without a change to the build.

use pob_core::build_xml::{BuildDocument, ConfigInput, CustomModifierBlock, Unmodelled};
use pob_data_gen::game_data::{ConfigOption, ConfigOptionKind, ConfigOptionValue};

use super::{AppState, CUSTOM_MODS_INPUT, active_config_set_mut, write_input};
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

/// Toggles the custom modifier block at `index` on `doc`, migrating legacy `customMods` if needed.
/// Returns `false` when the toggle has no effect (missing block, empty text, or same state).
fn toggle_custom_mod_block(doc: &mut BuildDocument, index: usize, enabled: bool) -> bool {
    let set = active_config_set_mut(doc);
    let legacy = set.inputs.iter().find_map(|input| match input {
        ConfigInput::Text { name, value } if name == CUSTOM_MODS_INPUT && !value.is_empty() => {
            Some(value.clone())
        }
        _ => None,
    });
    let single_empty = matches!(
        set.custom_modifier_blocks.as_slice(),
        [block] if block.text.is_empty()
    );
    if set.custom_modifier_blocks.is_empty() || (single_empty && legacy.is_some()) {
        let Some(text) = legacy else {
            return false;
        };
        set.custom_modifier_blocks = vec![CustomModifierBlock {
            title: "Default".to_owned(),
            enabled: true,
            text,
            unmodelled: Unmodelled::default(),
        }];
    }
    let Some(block) = set.custom_modifier_blocks.get_mut(index) else {
        return false;
    };
    if block.enabled == enabled || block.text.trim().is_empty() {
        return false;
    }
    block.enabled = enabled;
    set.inputs.retain(|input| input.name() != CUSTOM_MODS_INPUT);
    true
}

impl AppState {
    fn preview_candidate(
        &self,
        mutate: impl FnOnce(&crate::GameBundle, &mut BuildDocument) -> Result<bool, AppError>,
    ) -> Result<Vec<StatDelta>, AppError> {
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let mut candidate = doc.clone();
        if !mutate(bundle, &mut candidate)? {
            return Ok(Vec::new());
        }
        let before = self.evaluate_cached_output(doc, bundle)?;
        let after = evaluate_build(&candidate, bundle)?;
        Ok(stat_deltas(&bundle.display, &before, &after))
    }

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
        self.preview_candidate(|bundle, candidate| {
            let option = bundle
                .data
                .config_options
                .iter()
                .flat_map(|section| &section.options)
                .find(|option| option.id == id)
                .ok_or_else(|| AppError::InvalidInput(format!("no config option '{id}'")))?;
            write_input(candidate, preview_input(option, value)?);
            Ok(true)
        })
    }

    /// Calculates the stat change of toggling the custom modifier block at `index` to `enabled`,
    /// as the tooltip of upstream shows it (`ConfigTab.lua:64-79`).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or the calculation
    /// fails.
    pub fn preview_custom_mod_block(
        &self,
        index: usize,
        enabled: bool,
    ) -> Result<Vec<StatDelta>, AppError> {
        self.preview_candidate(|_bundle, candidate| {
            Ok(toggle_custom_mod_block(candidate, index, enabled))
        })
    }
}
