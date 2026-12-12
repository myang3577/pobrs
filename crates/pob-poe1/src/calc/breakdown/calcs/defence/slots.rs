//! Armour, evasion, energy shield, and ward of each source (`breakdown.slot`,
//! `CalcDefence.lua:861-1080`).

use pob_core::breakdown::lua_format::{f, ne, num};
use pob_core::breakdown::{BreakdownTable, Breakdowns, CalcBreakdown};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

/// One source of a defence.
#[derive(Debug, Clone)]
pub(in crate::calc) struct SlotRow {
    pub base: f64,
    pub inc: Option<f64>,
    pub more: Option<f64>,
    pub total: f64,
    /// Slot, `Global`, or `Conversion`.
    pub source: String,
    /// Colored name of the item, or the name of the conversion.
    pub name: String,
}

impl SlotRow {
    /// `breakdown.slot`: the base and the increased and more modifiers of `names`. Without
    /// `total`, the total is the base with the modifiers.
    pub(in crate::calc) fn new(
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
    pub(in crate::calc) fn with_source(mut self, source: &str, name: &str) -> Self {
        source.clone_into(&mut self.source);
        name.clone_into(&mut self.name);
        self
    }
}

/// The sources of the four primary defences.
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct SlotTables {
    pub ward: Vec<SlotRow>,
    pub energy_shield: Vec<SlotRow>,
    pub armour: Vec<SlotRow>,
    pub evasion: Vec<SlotRow>,
}

impl SlotTables {
    /// Sets `breakdown.Ward`, `EnergyShield`, `Armour`, and `Evasion`. The Calcs tab shows the
    /// highest base first.
    pub(in crate::calc) fn finish(self, b: &mut Breakdowns) {
        for (name, mut rows) in [
            ("Ward", self.ward),
            ("EnergyShield", self.energy_shield),
            ("Armour", self.armour),
            ("Evasion", self.evasion),
        ] {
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
            b.set_breakdown(
                name,
                CalcBreakdown {
                    lines: Vec::new(),
                    tables: vec![table],
                    radius: None,
                },
            );
        }
    }
}
