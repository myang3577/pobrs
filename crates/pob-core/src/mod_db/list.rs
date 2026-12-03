//! [`ModList`]: a flat list of modifiers.

use super::store::{ModStore, StoreState, impl_store_access};
use super::types::Mod;

/// Flat modifier list that scans every modifier per query (`PoB` `ModList`).
#[derive(Debug, Default)]
pub struct ModList<'a> {
    /// Conditions, multipliers, stats, actors, and parent.
    pub state: StoreState<'a>,
    mods: Vec<Mod>,
}

impl<'a> ModList<'a> {
    /// Creates an empty list without a parent.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty list that also reads `parent`.
    #[must_use]
    pub fn with_parent(parent: &'a dyn ModStore) -> Self {
        Self {
            state: StoreState {
                parent: Some(parent),
                ..StoreState::default()
            },
            mods: Vec::new(),
        }
    }

    /// Returns the modifiers in insertion order.
    #[must_use]
    pub fn mods(&self) -> &[Mod] {
        &self.mods
    }
}

impl ModStore for ModList<'_> {
    impl_store_access!();

    fn visit_mods(&self, name: &str, f: &mut dyn FnMut(&Mod)) {
        self.mods.iter().filter(|m| m.name == name).for_each(f);
    }

    fn add_mod(&mut self, m: Mod) {
        self.mods.push(m);
    }
}
