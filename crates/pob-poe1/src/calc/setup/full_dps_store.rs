//! Player modifier view for the Full DPS (`CALCULATOR`) pass (`Calcs.lua:176-182, 411`,
//! `CalcSetup.lua:602-706`).
//!
//! Splits the setup-cached base/bandit/pantheon/config modifiers into a separate parent layer so
//! `ModStore::more` rounds each store independently (`ModDB.lua:164-196`), while keeping the
//! resolved player state on the child layer so multipliers are not double-counted.

use std::sync::Arc;

use pob_core::mod_db::{Mod, ModDB, ModStore, StoreState};

/// Two-layer view over the player's modifiers: runtime tree/item/buff mods with `cached` as parent.
#[derive(Debug)]
pub(in crate::calc) struct FullDpsPlayerStore<'a> {
    db: &'a ModDB<'a>,
    cached: &'a ModDB<'static>,
    state: StoreState<'a>,
}

impl<'a> FullDpsPlayerStore<'a> {
    /// Builds the split view from the full player store `db` and its pre-cache prefix `cached`.
    pub(super) fn new(db: &'a ModDB<'a>, cached: &'a ModDB<'static>) -> Self {
        let state = StoreState {
            parent: Some(cached),
            conditions: db.state.conditions.clone(),
            multipliers: db.state.multipliers.clone(),
            stats: db.state.stats.clone(),
            actors: db.state.actors.clone(),
            items: db.state.items.clone(),
            gem_game_ids: Arc::clone(&db.state.gem_game_ids),
            high_precision: db.state.high_precision.clone(),
        };
        Self { db, cached, state }
    }
}

impl ModStore for FullDpsPlayerStore<'_> {
    fn as_dyn(&self) -> &dyn ModStore {
        self
    }

    fn state(&self) -> &StoreState<'_> {
        &self.state
    }

    fn visit_mods(&self, name: &str, f: &mut dyn FnMut(&Mod)) {
        let mut skip = 0usize;
        self.cached.visit_mods(name, &mut |_| skip += 1);
        let mut seen = 0usize;
        self.db.visit_mods(name, &mut |m| {
            if seen >= skip {
                f(m);
            }
            seen += 1;
        });
    }

    fn add_mod(&mut self, _m: Mod) {}

    fn uses_global_limits(&self) -> bool {
        true
    }
}
