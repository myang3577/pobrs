//! The sources of armour, evasion, energy shield, ward, and the converted pools (`breakdown.slot`
//! of `CalcBreakdown.lua`, `breakdown.slots` of `CalcDefence.lua`).

use super::calc::{BreakdownTable, CalcBreakdown};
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
    /// Whether an armour item gives the row (`row.item`).
    pub item: bool,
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
            item: false,
        }
    }

    /// Sets the source and its name.
    #[must_use]
    pub fn with_source(mut self, source: &str, name: &str) -> Self {
        source.clone_into(&mut self.source);
        name.clone_into(&mut self.name);
        self
    }

    /// Sets the slot and the colored name of the armour item that gives the row.
    #[must_use]
    pub fn with_item(mut self, slot: &str, name: &str) -> Self {
        self.item = true;
        self.with_source(slot, name)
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
    table.gear_rows = (0..rows.len())
        .filter(|&index| rows[index].item && rows[index].base > 0.0)
        .collect();
    table.gear_rows_all = (0..rows.len()).filter(|&index| rows[index].item).collect();
    table.row_slots = rows
        .iter()
        .map(|row| row.item.then(|| row.source.clone()))
        .collect();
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

/// The breakdown that a cell of the base from armours shows (`gearOnly`,
/// `CalcBreakdownControl.lua:244-257`): the slots table has only the armour items, and their base,
/// source, and name. `PoE` 1 requires a positive base; `PoE` 2 includes listed armour items
/// regardless of base.
#[must_use]
pub fn gear_only(breakdown: &CalcBreakdown, require_positive_base: bool) -> CalcBreakdown {
    let slots = BreakdownTable::slots();
    let tables = breakdown.tables.iter().filter_map(|table| {
        if table.columns != slots.columns {
            return Some(table.clone());
        }
        let mut gear = BreakdownTable::new(&["Value", "Source", "Name"]);
        gear.right_columns = vec![0];
        let indexes = if require_positive_base {
            &table.gear_rows
        } else {
            &table.gear_rows_all
        };
        for &index in indexes {
            if let Some(row) = table.rows.get(index) {
                gear.rows
                    .push(vec![row[0].clone(), row[4].clone(), row[5].clone()]);
                gear.row_slots
                    .push(table.row_slots.get(index).cloned().flatten());
            }
        }
        (!gear.rows.is_empty()).then_some(gear)
    });
    CalcBreakdown {
        tables: tables.collect(),
        ..breakdown.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{CalcBreakdown, SlotRow, gear_only, slot_table};
    use crate::mod_db::{EvalConfig, ModDB};

    #[test]
    fn the_gear_only_view_has_the_armour_items_alone() {
        let db = ModDB::new();
        let row = |base| SlotRow::new(&db, &EvalConfig::default(), (base, None), &["Armour"]);
        let table = slot_table(vec![
            row(120.0).with_item("Helmet", "^xC8C8C8Iron Hat"),
            row(0.0).with_item("Gloves", "^xC8C8C8Rawhide Gloves"),
            row(2300.0).with_source("Global", ""),
            row(400.0).with_item("Body Armour", "^xFFFF77Plate"),
            row(50.0).with_source("Conversion", "Evasion to Armour"),
        ]);
        let breakdown = CalcBreakdown {
            lines: Vec::new(),
            tables: vec![table],
            radius: None,
            mods: Vec::new(),
        };
        // `PoE` 1 `CalcBreakdownControl.lua:254`: positive-base armour items only.
        let gear_poe1 = gear_only(&breakdown, true);
        assert_eq!(gear_poe1.tables.len(), 1);
        assert_eq!(gear_poe1.tables[0].columns, ["Value", "Source", "Name"]);
        assert_eq!(gear_poe1.tables[0].right_columns, [0]);
        assert_eq!(
            gear_poe1.tables[0].rows,
            [
                ["400", "Body Armour", "^xFFFF77Plate"],
                ["120", "Helmet", "^xC8C8C8Iron Hat"],
            ]
        );
        // `PoE` 2 `CalcBreakdownControl.lua:254`: listed armour items regardless of base.
        let gear_poe2 = gear_only(&breakdown, false);
        assert_eq!(
            gear_poe2.tables[0].rows,
            [
                ["400", "Body Armour", "^xFFFF77Plate"],
                ["120", "Helmet", "^xC8C8C8Iron Hat"],
                ["0", "Gloves", "^xC8C8C8Rawhide Gloves"],
            ]
        );
        // Without an armour item, the cell shows no table.
        let global = CalcBreakdown {
            tables: vec![slot_table(vec![row(10.0).with_source("Global", "")])],
            ..CalcBreakdown::default()
        };
        assert!(gear_only(&global, true).is_empty());
        assert!(gear_only(&global, false).is_empty());
    }
}
