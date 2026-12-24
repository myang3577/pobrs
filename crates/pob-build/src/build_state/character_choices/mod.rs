//! Edit of the `PoE` 1 bandit and pantheon choices.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ConfigInput};
use pob_data_gen::game_data::PantheonDef;

use super::BuildState;

#[cfg(test)]
mod tests;
use crate::{BuildError, BuildSummary};

/// Bandit rewards by their saved value (`bandit` of the build XML). The "Kill all" choice has no
/// value.
const BANDITS: [&str; 3] = ["Alira", "Kraityn", "Oak"];

/// Whether `value` is the saved value of a bandit reward.
#[must_use]
pub fn is_bandit(value: &str) -> bool {
    BANDITS.contains(&value)
}

/// Validates one choice. An empty string and "None" clear the choice.
fn normalize_choice(
    label: &str,
    value: &str,
    allowed: impl Fn(&str) -> bool,
) -> Result<Option<String>, BuildError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed == "None" {
        return Ok(None);
    }
    if allowed(trimmed) {
        return Ok(Some(trimmed.to_owned()));
    }
    Err(BuildError::InvalidInput(format!(
        "unknown {label} '{trimmed}'"
    )))
}

/// Whether `id` is a pantheon god of the game data, of the kind `major`.
fn is_god(pantheons: &[PantheonDef], id: &str, major: bool) -> bool {
    pantheons
        .iter()
        .any(|god| god.id == id && god.major == major)
}

/// Sets a text input of the active config set, if the set has the input.
pub(super) fn sync_text_config(doc: &mut BuildDocument, name: &str, value: Option<&str>) {
    let set_idx = doc
        .config_sets
        .iter()
        .position(|set| set.id == doc.active_config_set)
        .unwrap_or(0);
    if let Some(ConfigInput::Text { value: stored, .. }) = doc
        .config_sets
        .get_mut(set_idx)
        .and_then(|set| set.inputs.iter_mut().find(|i| i.name() == name))
    {
        value.unwrap_or("None").clone_into(stored);
    }
}

impl BuildState {
    /// Updates the bandit, major pantheon god, and/or minor pantheon god of a `PoE` 1 build.
    ///
    /// Omitted fields (`None`) stay unchanged. An empty string or `"None"` clears a choice.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build is not for `PoE` 1, all three fields
    /// are `None`, the `PoE` 1 game data is not loaded, or a value is not a known bandit or a god
    /// of the game data.
    pub fn set_character_choices(
        &mut self,
        bandit: Option<&str>,
        pantheon_major: Option<&str>,
        pantheon_minor: Option<&str>,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let data = state.game_data_shared(Game::Poe1);
            let (doc, summary) = state.open.build.as_mut().ok_or(BuildError::NoActiveBuild)?;
            if doc.game != Game::Poe1 {
                return Err(BuildError::InvalidInput(
                    "bandit and pantheon choices are only for PoE 1 builds".to_owned(),
                ));
            }
            if bandit.is_none() && pantheon_major.is_none() && pantheon_minor.is_none() {
                return Err(BuildError::InvalidInput(
                    "character choices update requires at least one field".to_owned(),
                ));
            }
            let pantheons = &data
                .as_ref()
                .ok_or(BuildError::GameDataNotLoaded(Game::Poe1))?
                .data
                .pantheons;
            let bandit = bandit
                .map(|value| normalize_choice("bandit", value, is_bandit))
                .transpose()?;
            let major = pantheon_major
                .map(|value| normalize_choice("major god", value, |id| is_god(pantheons, id, true)))
                .transpose()?;
            let minor = pantheon_minor
                .map(|value| {
                    normalize_choice("minor god", value, |id| is_god(pantheons, id, false))
                })
                .transpose()?;

            if let Some(bandit) = bandit {
                sync_text_config(doc, "bandit", bandit.as_deref());
                doc.meta.bandit = bandit;
            }
            if let Some(major) = major {
                sync_text_config(doc, "pantheonMajorGod", major.as_deref());
                doc.meta.pantheon_major_god = major;
            }
            if let Some(minor) = minor {
                sync_text_config(doc, "pantheonMinorGod", minor.as_deref());
                doc.meta.pantheon_minor_god = minor;
            }
            *summary = BuildSummary::from_document(doc);
            Ok(())
        })
    }
}
