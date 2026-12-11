//! The last config set that a calculation used.

use std::sync::{Arc, Mutex, PoisonError};

use pob_core::build_xml::ConfigSet;

use super::{ConfigMods, config_with_defaults};
use crate::game_data::GameDataBundle;

/// A config set with the defaults of the options, and the modifiers that the options add.
#[derive(Debug)]
pub struct ResolvedConfig {
    saved: Option<ConfigSet>,
    /// The config set with the defaults. `None` when the build has no config set and the game has
    /// no options.
    pub set: Option<ConfigSet>,
    /// Modifiers of the options.
    pub mods: ConfigMods,
}

/// Keeps the last [`ResolvedConfig`]. Most calculations in succession, such as the node power
/// calculations, have the same config set.
#[derive(Debug, Default)]
pub struct ConfigCache(Mutex<Option<Arc<ResolvedConfig>>>);

impl Clone for ConfigCache {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for ConfigCache {
    /// The kept value does not change a result, so all caches are equal.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl GameDataBundle {
    /// Returns the config set `saved` with its defaults and modifiers. `mods` makes the modifiers
    /// when the config set differs from the one of the last call.
    pub fn resolved_config(
        &self,
        saved: Option<&ConfigSet>,
        mods: impl FnOnce(&ConfigSet) -> ConfigMods,
    ) -> Arc<ResolvedConfig> {
        let cache = &self.config_cache.0;
        let last = cache.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some(last) = last.filter(|last| last.saved.as_ref() == saved) {
            return last;
        }
        let set =
            config_with_defaults(saved, &self.config_options).map(std::borrow::Cow::into_owned);
        let resolved = Arc::new(ResolvedConfig {
            saved: saved.cloned(),
            mods: set.as_ref().map_or_default(mods),
            set,
        });
        *cache.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&resolved));
        resolved
    }
}
