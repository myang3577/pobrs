//! Breakdowns of the Calcs tab, as the calculation of upstream writes them (`actor.breakdown`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::BreakdownEntry;

/// The breakdown of one name, such as `Life` or `MainHand.Physical`.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct CalcBreakdown {
    /// Text lines, with the color escapes of upstream, such as `^8`.
    pub lines: Vec<String>,
    /// Tables, in the order that upstream shows them.
    pub tables: Vec<BreakdownTable>,
    /// Radius of an area, in tenths of a metre, for upstream's picture of the area.
    pub radius: Option<f64>,
    /// Modifiers that the breakdown lists (`modList`).
    pub mods: Vec<BreakdownEntry>,
}

/// A table of a breakdown.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct BreakdownTable {
    /// Header.
    pub label: Option<String>,
    /// Text under the table.
    pub footer: Option<String>,
    /// Column headers.
    pub columns: Vec<String>,
    /// Cells of each row. An empty cell has no value.
    pub rows: Vec<Vec<String>>,
    /// Indexes of the rows of a slots table that an armour item with a positive base gives
    /// (`PoE` 1 `gearOnly`).
    pub gear_rows: Vec<usize>,
    /// Indexes of all rows of a slots table that an armour item gives regardless of base
    /// (`PoE` 2 `gearOnly`).
    #[serde(default)]
    pub gear_rows_all: Vec<usize>,
    /// Zero-based column indexes whose numeric cells right-align (`col.right`).
    #[serde(default)]
    pub right_columns: Vec<usize>,
    /// Optional equipment slot name per row for item-backed tooltips.
    #[serde(default)]
    pub row_slots: Vec<Option<String>>,
}

impl CalcBreakdown {
    /// A breakdown of text lines.
    #[must_use]
    pub fn lines(lines: Vec<String>) -> Self {
        Self {
            lines,
            ..Self::default()
        }
    }

    /// Whether it shows nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
            && self.tables.iter().all(|table| table.rows.is_empty())
            && self.mods.is_empty()
    }
}

impl BreakdownTable {
    /// A table with `columns`.
    #[must_use]
    pub fn new(columns: &[&str]) -> Self {
        Self {
            label: None,
            footer: None,
            columns: columns.iter().map(|&column| column.to_owned()).collect(),
            rows: Vec::new(),
            gear_rows: Vec::new(),
            gear_rows_all: Vec::new(),
            right_columns: Vec::new(),
            row_slots: Vec::new(),
        }
    }

    /// The reservations table of upstream (`breakdown.reservations`).
    #[must_use]
    pub fn reservations() -> Self {
        Self::new(&[
            "Skill",
            "Base",
            "MCM",
            "More/less",
            "Inc/red",
            "Efficiency",
            "Efficiency More/less",
            "Reservation",
        ])
    }

    /// The damage types table of upstream `PoE` 1 (`breakdown.damageTypes`).
    #[must_use]
    pub fn damage_types() -> Self {
        let mut table = Self::new(&[
            "From",
            "Base",
            "Inc/red",
            "More/less",
            "Converted Damage",
            "Total",
            "Conversion",
            "Gain",
        ]);
        table.right_columns = vec![0];
        table
    }

    /// The damage types table of upstream `PoE` 2 (`breakdown.damageTypes`, without `Gain`).
    #[must_use]
    pub fn damage_types_poe2() -> Self {
        let mut table = Self::new(&[
            "From",
            "Base",
            "Inc/red",
            "More/less",
            "Converted Damage",
            "Total",
            "Conversion",
        ]);
        table.right_columns = vec![0];
        table
    }

    /// The slots table of upstream (`breakdown.slots`), for the defences of gear.
    #[must_use]
    pub fn slots() -> Self {
        let mut table = Self::new(&["Base", "Inc/red", "More/less", "Total", "Source", "Name"]);
        table.right_columns = vec![0, 3];
        table
    }
}

/// The breakdowns of one calculation, by name.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Breakdowns(BTreeMap<String, CalcBreakdown>);

impl Breakdowns {
    /// The breakdown of `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&CalcBreakdown> {
        self.0.get(name)
    }

    /// The text lines of the breakdown of `name`. Empty without a breakdown.
    #[must_use]
    pub fn lines_of(&self, name: &str) -> &[String] {
        self.get(name).map_or(&[], |breakdown| &breakdown.lines)
    }

    /// The names that have a breakdown.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// Sets the breakdown of `name` to `lines`.
    pub fn set(&mut self, name: impl Into<String>, lines: Vec<String>) {
        self.0.insert(name.into(), CalcBreakdown::lines(lines));
    }

    /// Sets the breakdown of `name`.
    pub fn set_breakdown(&mut self, name: impl Into<String>, breakdown: CalcBreakdown) {
        self.0.insert(name.into(), breakdown);
    }

    /// The breakdown of `name`, which starts empty.
    pub fn entry(&mut self, name: impl Into<String>) -> &mut CalcBreakdown {
        self.0.entry(name.into()).or_default()
    }

    /// Adds a row to the first table of the breakdown `name`, if it has a table.
    pub fn push_row(&mut self, name: &str, row: Vec<String>) {
        if let Some(table) = self.entry(name).tables.first_mut() {
            table.rows.push(row);
        }
    }

    /// Removes the breakdown of `name`.
    pub fn remove(&mut self, name: &str) {
        self.0.remove(name);
    }

    /// Adds the breakdowns of the minion `minion` to `own`, with the prefix of minion stats, when
    /// both calculations make breakdowns.
    pub fn add_minion(own: Option<&mut Self>, minion: Option<&Self>) {
        if let (Some(own), Some(minion)) = (own, minion) {
            own.extend_prefixed(crate::MINION_STAT_PREFIX, minion.clone());
        }
    }

    /// Adds the breakdowns of `other`, with `prefix` before each name.
    pub fn extend_prefixed(&mut self, prefix: &str, other: Self) {
        self.0.extend(
            other
                .0
                .into_iter()
                .map(|(name, breakdown)| (format!("{prefix}{name}"), breakdown)),
        );
    }
}
