//! The [`ModStore`] trait and the state shared by [`ModDB`](super::ModDB) and
//! [`ModList`](super::ModList).

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use super::config::{EvalConfig, ItemInfo};
use super::eval::{self, GlobalLimits};
use super::query::{self, Tabulated};
use super::scale::scale_mod;
use super::types::{Mod, ModType, ModValue};

/// Conditions, multipliers, stats, actors, and parent shared by every store.
#[derive(Debug, Default)]
pub struct StoreState<'a> {
    /// Parent store. Queries also read the parent chain.
    pub parent: Option<&'a dyn ModStore>,
    /// Condition values by name.
    pub conditions: HashMap<String, bool>,
    /// Multiplier values by name.
    pub multipliers: HashMap<String, f64>,
    /// Stat values by name (`PoB` actor `output`).
    pub stats: HashMap<String, f64>,
    /// Other actors' stores by name, for tags that name an actor.
    pub actors: HashMap<String, &'a dyn ModStore>,
    /// Equipped items by slot name (`PoB` actor `itemList`), for `ItemCondition` tags.
    pub items: HashMap<String, ItemInfo>,
    /// Lowercase gem name to game ID, with Vaal gems mapped to their base gem
    /// (`calcLib.getGameIdFromGemName(name, true)`), for `SkillName` tags that include
    /// transfigured gems.
    pub gem_game_ids: Arc<HashMap<String, String>>,
    /// Decimal places by stat name and modifier type (`data.highPrecisionMods`). Queries read
    /// the table of the queried store and its parents. A stat without an entry uses the default
    /// rounding.
    pub high_precision: HashMap<String, HashMap<ModType, i32>>,
}

impl<'a> StoreState<'a> {
    /// Creates empty state that reads `parent`.
    #[must_use]
    pub fn with_parent(parent: &'a dyn ModStore) -> Self {
        Self {
            parent: Some(parent),
            ..Self::default()
        }
    }

    /// Sets a condition.
    pub fn set_condition(&mut self, name: &str, value: bool) {
        self.conditions.insert(name.to_owned(), value);
    }

    /// Sets a multiplier.
    pub fn set_multiplier(&mut self, name: &str, value: f64) {
        self.multipliers.insert(name.to_owned(), value);
    }

    /// Sets a stat.
    pub fn set_stat(&mut self, name: &str, value: f64) {
        self.stats.insert(name.to_owned(), value);
    }

    /// Sets the decimal places kept for `mod_type` modifiers named `name`
    /// (`data.highPrecisionMods`).
    ///
    /// `More` queries round to this many places instead of 2, and `scale_add_list` keeps this
    /// many places instead of rounding to whole numbers.
    pub fn set_high_precision_mod(&mut self, name: &str, mod_type: ModType, places: i32) {
        self.high_precision
            .entry(name.to_owned())
            .or_default()
            .insert(mod_type, places);
    }
}

/// Result of [`ModStore::combine_by_type`].
#[derive(Debug, Clone, PartialEq)]
pub enum Combined {
    /// Sum, or product for `More`.
    Number(f64),
    /// Result of a `Flag` query.
    Flag(bool),
    /// Result of an `Override` query.
    Override(Option<ModValue>),
    /// Result of a `List` query.
    List(Vec<ModValue>),
    /// Result of a `Max` query.
    Max(Option<f64>),
}

/// A store of modifiers with `PoB` `ModStore` query semantics.
///
/// Query methods read this store first, then the parent chain. Tagged modifiers evaluate
/// against the store that was queried, not the store that holds them.
pub trait ModStore: fmt::Debug {
    /// Returns this store as a trait object.
    fn as_dyn(&self) -> &dyn ModStore;

    /// Returns the shared state.
    fn state(&self) -> &StoreState<'_>;

    /// Calls `f` for each modifier named `name` in this store only, in insertion order.
    fn visit_mods(&self, name: &str, f: &mut dyn FnMut(&Mod));

    /// Adds a modifier.
    fn add_mod(&mut self, m: Mod);

    /// Returns `true` when queries of this store track `GlobalLimit` tags (`PoB` `ModDB`).
    fn uses_global_limits(&self) -> bool {
        false
    }

    /// Adds clones of all modifiers.
    fn add_list(&mut self, mods: &[Mod]) {
        for m in mods {
            self.add_mod(m.clone());
        }
    }

    /// Adds clones of all modifiers with numeric values scaled by `scale`.
    ///
    /// Modifiers with an [`Unscalable`](super::ModTag::Unscalable) tag are added unchanged.
    fn scale_add_list(&mut self, mods: &[Mod], scale: f64) {
        for m in mods {
            let places = query::high_precision(self.as_dyn(), &m.name, m.mod_type);
            self.add_mod(scale_mod(m, scale, places));
        }
    }

    /// Sums the values of `mod_type` modifiers named in `names`.
    fn sum(&self, mod_type: ModType, names: &[&str], cfg: &EvalConfig) -> f64 {
        query::sum(self.as_dyn(), mod_type, names, cfg)
    }

    /// Multiplies `1 + value / 100` of `More` modifiers, rounded to 2 decimals per name, or
    /// truncated to the places of a [high-precision](StoreState::set_high_precision_mod) name.
    fn more(&self, names: &[&str], cfg: &EvalConfig) -> f64 {
        query::more(self.as_dyn(), names, cfg)
    }

    /// Returns `true` when any `Flag` modifier named in `names` is set.
    fn flag(&self, names: &[&str], cfg: &EvalConfig) -> bool {
        query::flag(self.as_dyn(), names, cfg)
    }

    /// Returns the first truthy `Override` value.
    fn override_val(&self, names: &[&str], cfg: &EvalConfig) -> Option<ModValue> {
        query::override_val(self.as_dyn(), names, cfg)
    }

    /// Returns the largest positive `Max` value.
    fn max_val(&self, names: &[&str], cfg: &EvalConfig) -> Option<f64> {
        query::max_val(self.as_dyn(), names, cfg)
    }

    /// Returns the smallest `Min` value.
    fn min_val(&self, names: &[&str], cfg: &EvalConfig) -> Option<f64> {
        query::min_val(self.as_dyn(), names, cfg)
    }

    /// Returns all `List` values.
    fn list(&self, names: &[&str], cfg: &EvalConfig) -> Vec<ModValue> {
        query::list(self.as_dyn(), names, cfg)
    }

    /// Returns the entries of the `List` values of `name` whose `key` field is `key`.
    fn list_entries(&self, name: &str, key: &str, cfg: &EvalConfig) -> Vec<ModValue> {
        query::list_entries(self.as_dyn(), name, key, cfg)
    }

    /// Returns matching values with their modifiers. `None` matches every type. Zero
    /// values are skipped, except for `Override`.
    fn tabulate(
        &self,
        mod_type: Option<ModType>,
        names: &[&str],
        cfg: &EvalConfig,
    ) -> Vec<Tabulated> {
        query::tabulate(self.as_dyn(), mod_type, names, cfg)
    }

    /// Returns evaluated numeric contributors of one type, in query order.
    ///
    /// Each type has its own global limits. `Override` returns only the selected value,
    /// including zero. `Min` and `Max` use the values compared by their respective queries.
    fn tabulate_numeric(
        &self,
        mod_type: ModType,
        names: &[&str],
        cfg: &EvalConfig,
    ) -> Vec<Tabulated> {
        query::tabulate_numeric(self.as_dyn(), mod_type, names, cfg)
    }

    /// Returns `true` when a modifier of `mod_type` matches, ignoring tags.
    fn has_mod(&self, mod_type: ModType, names: &[&str], cfg: &EvalConfig) -> bool {
        query::has_mod(self.as_dyn(), mod_type, names, cfg)
    }

    /// Returns the override value if it is a number. Otherwise returns
    /// `base * (1 + inc / 100) * more`.
    ///
    /// This is not upstream `ModStore:Combine`, which dispatches on a modifier type. Use
    /// [`ModStore::combine_by_type`] for that.
    fn combine(&self, names: &[&str], cfg: &EvalConfig) -> f64 {
        if let Some(ModValue::Number(n)) = self.override_val(names, cfg) {
            return n;
        }
        let base = self.sum(ModType::Base, names, cfg);
        let inc = self.sum(ModType::Inc, names, cfg);
        base * (1.0 + inc / 100.0) * self.more(names, cfg)
    }

    /// Runs the query for `mod_type` (`PoB` `ModStore:Combine`): `More`, `Flag`, `Override`,
    /// `List`, and `Max` use their own query, and every other type is summed.
    fn combine_by_type(&self, mod_type: ModType, names: &[&str], cfg: &EvalConfig) -> Combined {
        match mod_type {
            ModType::More => Combined::Number(self.more(names, cfg)),
            ModType::Flag => Combined::Flag(self.flag(names, cfg)),
            ModType::Override => Combined::Override(self.override_val(names, cfg)),
            ModType::List => Combined::List(self.list(names, cfg)),
            ModType::Max => Combined::Max(self.max_val(names, cfg)),
            ModType::Base | ModType::Inc | ModType::Min => {
                Combined::Number(self.sum(mod_type, names, cfg))
            }
        }
    }

    /// Returns a condition, including `Condition:<name>` flag modifiers.
    fn get_condition(&self, var: &str, cfg: &EvalConfig) -> bool {
        query::get_condition(self.as_dyn(), var, cfg, false)
    }

    /// Returns a multiplier, including `Multiplier:<name>` modifiers.
    fn get_multiplier(&self, var: &str, cfg: &EvalConfig) -> f64 {
        query::get_multiplier(self.as_dyn(), var, cfg, false)
    }

    /// Returns a stat from this chain, or from `cfg.stats`, or 0.
    fn get_stat(&self, stat: &str, cfg: &EvalConfig) -> f64 {
        query::get_stat(self.as_dyn(), stat, cfg)
    }

    /// Evaluates the tags of `m` and returns the resulting value, or `None` if a tag
    /// rejects the modifier.
    fn eval_mod(&self, m: &Mod, cfg: &EvalConfig) -> Option<ModValue> {
        eval::eval_mod(self.as_dyn(), m, cfg, None::<&mut GlobalLimits>)
    }
}

/// Implements the `as_dyn` and `state` methods for a type with a `state` field.
macro_rules! impl_store_access {
    () => {
        fn as_dyn(&self) -> &dyn ModStore {
            self
        }

        fn state(&self) -> &StoreState<'_> {
            &self.state
        }
    };
}

pub(crate) use impl_store_access;
