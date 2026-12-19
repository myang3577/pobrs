//! Life, mana, and spirit reservation of skills (`doActorLifeManaSpiritReservation`,
//! `CalcDefence.lua:192-324`).

use pob_core::breakdown::lua_format::{ne, num};
use pob_core::breakdown::{BreakdownTable, Breakdowns, CalcBreakdown};

/// The reservation of one pool by one skill, with the modifiers that change it.
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct PoolReservation {
    /// Name of the granted effect.
    pub skill: String,
    pub base_flat: f64,
    pub base_percent: f64,
    /// `ReservationMultiplier`, rounded down to 4 decimals.
    pub mult: f64,
    pub more: f64,
    pub inc: f64,
    pub efficiency: f64,
    pub efficiency_more: f64,
    /// Number of the skills, for a skill that reserves for each of them.
    pub count: Option<f64>,
    pub flat: f64,
    pub percent: f64,
}

/// `"x "..value` for a modifier that the table shows.
fn times(value: Option<f64>) -> String {
    value.map_or_default(|value| format!("x {}", num(value)))
}

impl PoolReservation {
    /// The cells of a row, from the skill to the efficiency multipliers.
    fn cells(&self, base: String) -> Vec<String> {
        // Lua `round(100 / (100 + efficiency), 4)`.
        let efficiency = ((100.0 / (100.0 + self.efficiency)) * 1e4 + 0.5).floor() / 1e4;
        vec![
            self.skill.clone(),
            base,
            times(ne(self.mult, 1.0).then_some(self.mult)),
            times(ne(self.more, 1.0).then_some(self.more)),
            times((self.inc != 0.0).then_some(1.0 + self.inc / 100.0)),
            times((self.efficiency != 0.0).then_some(efficiency)),
            times(ne(self.efficiency_more, 1.0).then_some(self.efficiency_more)),
        ]
    }
}

/// Sets `breakdown.<pool>Reserved` of each pool: a row for the flat and a row for the percent
/// reservation of each skill.
pub(in crate::calc) fn reservations(b: &mut Breakdowns, pools: [(&str, Vec<&PoolReservation>); 3]) {
    for (pool, skills) in pools {
        let mut table = BreakdownTable::new(&[
            "Skill",
            "Base",
            "MCM",
            "More/less",
            "Inc/red",
            "Efficiency",
            "Efficiency More/less",
            "Count",
            "Reservation",
        ]);
        for skill in skills {
            if skill.flat != 0.0 {
                let mut row = skill.cells(num(skill.base_flat));
                row.extend([times(skill.count), num(skill.flat)]);
                table.rows.push(row);
            }
            if skill.percent != 0.0 {
                let mut row = skill.cells(format!("{}%", num(skill.base_percent)));
                row.extend([String::new(), format!("{}%", num(skill.percent))]);
                table.rows.push(row);
            }
        }
        let breakdown = CalcBreakdown {
            tables: vec![table],
            ..CalcBreakdown::default()
        };
        b.set_breakdown(format!("{pool}Reserved"), breakdown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reservation_rows_show_the_modifiers_that_change_the_reservation() {
        let mut b = Breakdowns::default();
        let archmage = PoolReservation {
            skill: "Archmage".to_owned(),
            base_flat: 100.0,
            mult: 1.0,
            more: 1.0,
            efficiency_more: 1.0,
            flat: 100.0,
            ..PoolReservation::default()
        };
        let aura = PoolReservation {
            skill: "Aura".to_owned(),
            base_percent: 30.0,
            mult: 1.2,
            more: 1.0,
            inc: -10.0,
            efficiency: 20.0,
            efficiency_more: 1.0,
            percent: 27.0,
            ..PoolReservation::default()
        };
        reservations(
            &mut b,
            [
                ("Life", Vec::new()),
                ("Mana", vec![&aura]),
                ("Spirit", vec![&archmage]),
            ],
        );
        let rows = |name: &str| {
            b.get(name)
                .and_then(|b| b.tables.first())
                .map(|t| t.rows.clone())
        };
        let cells = |cells: &[&str]| cells.iter().map(|&c| c.to_owned()).collect::<Vec<_>>();
        assert_eq!(
            rows("SpiritReserved"),
            Some(vec![cells(&[
                "Archmage", "100", "", "", "", "", "", "", "100"
            ])])
        );
        assert_eq!(
            rows("ManaReserved"),
            Some(vec![cells(&[
                "Aura", "30%", "x 1.2", "", "x 0.9", "x 0.8333", "", "", "27%"
            ])])
        );
        assert_eq!(rows("LifeReserved"), Some(Vec::new()));
    }
}
