//! Numeric modifier contributors to calculated stats.

use serde::{Deserialize, Serialize};

use crate::mod_db::{EvalConfig, ModStore, ModType};

/// Modifier contributors and the calculated value of one output stat.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct StatBreakdown {
    /// Key of the calculated output stat.
    pub stat_key: String,
    /// Value reported by the calculation, including conversions, rounding, and limits.
    pub final_value: f64,
    /// Sum of the primary flat and inherent base values, in the main hand for weapon passes.
    pub base_total: f64,
    /// Sum of the primary additive percentage modifiers, in the main hand for weapon passes.
    pub inc_total: f64,
    /// Product of the primary more factors, with the calculation's query rounding.
    pub more_mult: f64,
    /// Flat amount added after applying the primary scaling.
    pub post_scaling_total: f64,
    /// Numeric override selected for the primary value, if any.
    pub override_value: Option<f64>,
    /// Primary modifiers and inputs to separate calculation steps, such as caps.
    pub entries: Vec<BreakdownEntry>,
}

/// One evaluated numeric modifier or inherent base value.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct BreakdownEntry {
    /// Name used by the calculator, such as `ElementalResist`.
    pub mod_name: String,
    /// Kind of numeric modifier.
    pub mod_type: ModType,
    /// Value in modifier units, after evaluating its tags.
    pub value: f64,
    /// Modifier source label, such as `Tree:Heart of the Warrior`.
    pub source: String,
    /// Whether this row contributes to the primary totals or override.
    pub primary: bool,
}

impl StatBreakdown {
    /// Starts an empty breakdown for `stat_key`.
    #[must_use]
    pub fn new(stat_key: &str) -> Self {
        Self {
            stat_key: stat_key.to_owned(),
            final_value: 0.0,
            base_total: 0.0,
            inc_total: 0.0,
            more_mult: 1.0,
            post_scaling_total: 0.0,
            override_value: None,
            entries: Vec::new(),
        }
    }

    /// Adds the base, increased, and more queries of a scaled value.
    pub fn add_scaled(&mut self, db: &dyn ModStore, names: &[&str], cfg: &EvalConfig) {
        self.add_query(db, ModType::Base, names, cfg);
        self.add_scale(db, names, cfg, true);
    }

    /// Adds scaling queries and includes their totals when this is the primary calculation.
    pub fn add_scale(
        &mut self,
        db: &dyn ModStore,
        names: &[&str],
        cfg: &EvalConfig,
        primary: bool,
    ) {
        if primary {
            self.add_query(db, ModType::Inc, names, cfg);
            self.add_query(db, ModType::More, names, cfg);
        } else {
            self.add_scaling_entries(db, names, cfg);
        }
    }

    /// Includes increased and more modifiers from a separate calculation step.
    pub fn add_scaling_entries(&mut self, db: &dyn ModStore, names: &[&str], cfg: &EvalConfig) {
        self.add_entries(db, ModType::Inc, names, cfg);
        self.add_entries(db, ModType::More, names, cfg);
    }

    /// Adds a primary query's total and its evaluated modifiers.
    pub fn add_query(
        &mut self,
        db: &dyn ModStore,
        kind: ModType,
        names: &[&str],
        cfg: &EvalConfig,
    ) {
        match kind {
            ModType::Base => self.base_total += db.sum(kind, names, cfg),
            ModType::Inc => self.inc_total += db.sum(kind, names, cfg),
            ModType::More => self.more_mult *= db.more(names, cfg),
            ModType::Override => {
                self.override_value = db.override_val(names, cfg).and_then(|v| v.as_number());
            }
            _ => {}
        }
        let primary = matches!(
            kind,
            ModType::Base | ModType::Inc | ModType::More | ModType::Override
        );
        self.record_query(db, kind, names, cfg, primary);
    }

    /// Adds the evaluated modifiers of another query without changing the primary totals.
    pub fn add_entries(
        &mut self,
        db: &dyn ModStore,
        kind: ModType,
        names: &[&str],
        cfg: &EvalConfig,
    ) {
        self.record_query(db, kind, names, cfg, false);
    }

    fn record_query(
        &mut self,
        db: &dyn ModStore,
        kind: ModType,
        names: &[&str],
        cfg: &EvalConfig,
        primary: bool,
    ) {
        let previous = self.entries.len();
        let mut next = Vec::new();
        for entry in db.tabulate_numeric(kind, names, cfg) {
            let Some(value) = entry.value.as_number() else {
                continue;
            };
            let row = BreakdownEntry {
                mod_name: entry.source_mod.name,
                mod_type: kind,
                value,
                source: entry
                    .source_mod
                    .source
                    .unwrap_or_else(|| "Unknown".to_owned()),
                primary,
            };
            next.push(row);
        }
        for (index, row) in next.iter().enumerate() {
            let seen = self.entries[..previous]
                .iter()
                .filter(|e| *e == row)
                .count();
            let repeats = next[..index].iter().filter(|e| *e == row).count();
            if seen <= repeats {
                self.entries.push(row.clone());
            }
        }
    }

    /// Adds a flat value supplied outside the modifier database, such as an item defence.
    pub fn add_base(&mut self, name: &str, value: f64, source: &str) {
        self.base_total += value;
        if value != 0.0 {
            self.record_value(name, ModType::Base, value, source, true);
        }
    }

    /// Appends a flat value from a separate step or weapon pass.
    pub fn add_base_entry(&mut self, name: &str, value: f64, source: &str) {
        if value != 0.0 {
            self.record_value(name, ModType::Base, value, source, false);
        }
    }

    /// Adds an amount from a separate calculation step after primary scaling.
    pub fn add_post_scaling(&mut self, name: &str, value: f64, source: &str) {
        self.post_scaling_total += value;
        self.add_base_entry(name, value, source);
    }

    /// Records a rule that replaces the primary value.
    pub fn set_override(&mut self, name: &str, value: f64, source: &str) {
        self.override_value = Some(value);
        self.record_value(name, ModType::Override, value, source, true);
    }

    fn record_value(
        &mut self,
        name: &str,
        mod_type: ModType,
        value: f64,
        source: &str,
        primary: bool,
    ) {
        self.entries.push(BreakdownEntry {
            mod_name: name.to_owned(),
            mod_type,
            value,
            source: source.to_owned(),
            primary,
        });
    }
}
