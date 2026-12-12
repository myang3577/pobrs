//! The sources of armour, evasion, energy shield, ward, and the converted pools (`breakdown.slot`
//! of `CalcBreakdown.lua`, `breakdown.slots` of `CalcDefence.lua`).

use super::calc::BreakdownTable;
use super::lua_format::{f, ne, num};
use crate::mod_db::{EvalConfig, ModStore, ModType};

/// One source of a defence or a pool.
#[derive(Debug, Clone)]
pub struct SlotRow {
    /// Base value of the source.
    pub base: f64,
    /// Sum of the increased modifiers, in percent. `None` when the sum is 0.
    pub inc: Option<f64>,
    /// Product of the more modifiers. `None` when it is 1.
    pub more: Option<f64>,
    /// Base with the modifiers.
    pub total: f64,
    /// Slot, `Global`, or `Conversion`.
    pub source: String,
    /// Colored name of the item, or the name of the conversion.
    pub name: String,
}

impl SlotRow {
    /// `breakdown.slot`: the base and the increased and more modifiers of `names`. Without
    /// `total`, the total is the base with the modifiers.
    pub fn new(
        db: &dyn ModStore,
        cfg: &EvalConfig,
        (base, total): (f64, Option<f64>),
        names: &[&str],
    ) -> Self {
        let inc = db.sum(ModType::Inc, names, cfg);
        let more = db.more(names, cfg);
        Self {
            base,
            inc: (inc != 0.0).then_some(inc),
            more: ne(more, 1.0).then_some(more),
            total: total.unwrap_or(base * (1.0 + inc / 100.0) * more),
            source: String::new(),
            name: String::new(),
        }
    }

    /// Sets the source and its name.
    #[must_use]
    pub fn with_source(mut self, source: &str, name: &str) -> Self {
        source.clone_into(&mut self.source);
        name.clone_into(&mut self.name);
        self
    }

    /// Uses the increased modifiers of `names` instead, and recalculates the total.
    #[must_use]
    pub fn with_inc(mut self, db: &dyn ModStore, cfg: &EvalConfig, names: &[&str]) -> Self {
        let inc = db.sum(ModType::Inc, names, cfg);
        self.inc = (inc != 0.0).then_some(inc);
        self.total = self.base * (1.0 + inc / 100.0) * self.more.unwrap_or(1.0);
        self
    }

    /// Removes the increased modifiers, and recalculates the total.
    #[must_use]
    pub fn without_inc(mut self) -> Self {
        self.inc = None;
        self.total = self.base * self.more.unwrap_or(1.0);
        self
    }
}

/// The table of `breakdown.slots`. The Calcs tab shows the highest base first
/// (`CalcBreakdownControl.lua`).
#[must_use]
pub fn slot_table(mut rows: Vec<SlotRow>) -> BreakdownTable {
    rows.sort_by(|a, b| b.base.total_cmp(&a.base));
    let mut table = BreakdownTable::slots();
    table.rows = rows
        .into_iter()
        .map(|row| {
            vec![
                num(row.base),
                row.inc
                    .map_or_default(|inc| format!(" x {}", f(1.0 + inc / 100.0, 2))),
                row.more.map_or_default(|more| format!(" x {}", f(more, 2))),
                f(row.total, 2),
                row.source,
                row.name,
            ]
        })
        .collect();
    table
}
