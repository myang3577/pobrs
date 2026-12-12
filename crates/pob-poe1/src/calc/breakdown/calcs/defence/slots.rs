//! Armour, evasion, energy shield, and ward of each source (`breakdown.slot`,
//! `CalcDefence.lua:861-1080`).

use pob_core::breakdown::{Breakdowns, CalcBreakdown, slot_table};

pub(in crate::calc) use pob_core::breakdown::SlotRow;

/// The sources of the four primary defences.
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct SlotTables {
    pub ward: Vec<SlotRow>,
    pub energy_shield: Vec<SlotRow>,
    pub armour: Vec<SlotRow>,
    pub evasion: Vec<SlotRow>,
}

impl SlotTables {
    /// Sets `breakdown.Ward`, `EnergyShield`, `Armour`, and `Evasion`.
    pub(in crate::calc) fn finish(self, b: &mut Breakdowns) {
        for (name, rows) in [
            ("Ward", self.ward),
            ("EnergyShield", self.energy_shield),
            ("Armour", self.armour),
            ("Evasion", self.evasion),
        ] {
            b.set_breakdown(
                name,
                CalcBreakdown {
                    lines: Vec::new(),
                    tables: vec![slot_table(rows)],
                    radius: None,
                    mods: Vec::new(),
                },
            );
        }
    }
}
