//! [`ModDB`]: modifiers indexed by stat name.

use rustc_hash::FxHashMap;

use super::store::{ModStore, StoreState, impl_store_access};
use super::types::Mod;

/// Modifier database that indexes modifiers by name (`PoB` `ModDB`).
#[derive(Debug, Default)]
pub struct ModDB<'a> {
    /// Conditions, multipliers, stats, actors, and parent.
    pub state: StoreState<'a>,
    mods: FxHashMap<String, Vec<Mod>>,
}

impl<'a> ModDB<'a> {
    /// Creates an empty database without a parent.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty database that also reads `parent`.
    #[must_use]
    pub fn with_parent(parent: &'a dyn ModStore) -> Self {
        Self {
            state: StoreState {
                parent: Some(parent),
                ..StoreState::default()
            },
            mods: FxHashMap::default(),
        }
    }

    /// Adds clones of every modifier in `other`, ignoring its parent and state.
    pub fn add_db(&mut self, other: &ModDB<'_>) {
        for (name, mods) in &other.mods {
            self.mods
                .entry(name.clone())
                .or_default()
                .extend(mods.iter().cloned());
        }
    }

    /// Iterates the modifiers stored in this database.
    pub fn mods(&self) -> impl Iterator<Item = &Mod> {
        self.mods.values().flatten()
    }
}

impl ModStore for ModDB<'_> {
    impl_store_access!();

    fn visit_mods(&self, name: &str, f: &mut dyn FnMut(&Mod)) {
        self.mods.get(name).into_iter().flatten().for_each(f);
    }

    fn add_mod(&mut self, m: Mod) {
        self.mods.entry(m.name.clone()).or_default().push(m);
    }

    fn uses_global_limits(&self) -> bool {
        true
    }
}
